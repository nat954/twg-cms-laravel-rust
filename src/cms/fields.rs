//! Custom field definitions, and the two passes that every stored value goes
//! through: `sanitize` on the way in, and `format` on the way out to the API.
//!
//! Definitions follow the shape of ACF's JSON export (`key`, `name`, `label`,
//! `type`, `sub_fields`, `layouts`, ...), so exported field groups import as-is.

use std::collections::{HashMap, HashSet};

use serde::de::Deserializer;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::cms::seo::strip_html;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldType {
    #[default]
    Text,
    Textarea,
    Number,
    Range,
    Email,
    Url,
    Password,
    Wysiwyg,
    Oembed,
    Image,
    File,
    Gallery,
    Select,
    Checkbox,
    Radio,
    ButtonGroup,
    TrueFalse,
    Link,
    PostObject,
    PageLink,
    Relationship,
    User,
    GoogleMap,
    DatePicker,
    DateTimePicker,
    TimePicker,
    ColorPicker,
    IconPicker,
    Message,
    Accordion,
    Tab,
    Group,
    Repeater,
    FlexibleContent,
    Clone,
    /// Embeds one of the site's forms.
    Form,
    #[serde(other)]
    Unknown,
}

impl FieldType {
    /// Layout-only fields that never hold a value.
    pub fn is_presentational(self) -> bool {
        matches!(self, Self::Message | Self::Accordion | Self::Tab)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    #[serde(default)]
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub sub_fields: Vec<FieldDefinition>,
    #[serde(default, deserialize_with = "lenient::number")]
    pub min: Option<f64>,
    #[serde(default, deserialize_with = "lenient::number")]
    pub max: Option<f64>,
    /// Everything else a layout carries (thumbnail, category, display, ...).
    #[serde(flatten)]
    pub settings: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FieldDefinition {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub label: String,
    #[serde(rename = "type", default)]
    pub kind: FieldType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    #[serde(default, deserialize_with = "lenient::boolean")]
    pub required: bool,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub default_value: Value,
    #[serde(
        default,
        deserialize_with = "lenient::choices",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub choices: Vec<Choice>,
    #[serde(default, deserialize_with = "lenient::boolean")]
    pub multiple: bool,
    #[serde(
        default,
        deserialize_with = "lenient::number",
        skip_serializing_if = "Option::is_none"
    )]
    pub min: Option<f64>,
    #[serde(
        default,
        deserialize_with = "lenient::number",
        skip_serializing_if = "Option::is_none"
    )]
    pub max: Option<f64>,
    #[serde(
        default,
        deserialize_with = "lenient::number",
        skip_serializing_if = "Option::is_none"
    )]
    pub maxlength: Option<f64>,
    #[serde(
        default,
        deserialize_with = "lenient::strings",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub post_type: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_format: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sub_fields: Vec<FieldDefinition>,
    #[serde(
        default,
        deserialize_with = "lenient::layouts",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub layouts: Vec<Layout>,
    #[serde(
        default,
        deserialize_with = "lenient::strings",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub clone: Vec<String>,
    /// Everything else a definition carries (wrapper, conditional logic, placeholders, ...).
    #[serde(flatten)]
    pub settings: Map<String, Value>,
}

impl FieldDefinition {
    fn setting_is_on(&self, name: &str) -> bool {
        self.settings.get(name).is_some_and(lenient::truthy)
    }

    fn holds_many(&self) -> bool {
        match self.kind {
            FieldType::Checkbox | FieldType::Relationship | FieldType::Gallery => true,
            FieldType::Select | FieldType::PostObject | FieldType::PageLink | FieldType::User => self.multiple,
            _ => false,
        }
    }
}

/// Replaces every `clone` field with the fields it points at, by field key or
/// by the key of a whole group.
pub fn resolve_clones(
    fields: &[FieldDefinition],
    library: &HashMap<String, Vec<FieldDefinition>>,
) -> Vec<FieldDefinition> {
    resolve_clones_within(fields, library, 0)
}

fn resolve_clones_within(
    fields: &[FieldDefinition],
    library: &HashMap<String, Vec<FieldDefinition>>,
    depth: usize,
) -> Vec<FieldDefinition> {
    let mut resolved = Vec::with_capacity(fields.len());

    for field in fields {
        if field.kind == FieldType::Clone {
            // A clone of a clone of itself would never end...
            if depth >= 5 {
                continue;
            }

            let cloned: Vec<FieldDefinition> = field
                .clone
                .iter()
                .filter_map(|key| library.get(key))
                .flatten()
                .cloned()
                .collect();
            let cloned = resolve_clones_within(&cloned, library, depth + 1);

            if field.settings.get("display").and_then(Value::as_str) == Some("group") && !field.name.is_empty() {
                resolved.push(FieldDefinition {
                    kind: FieldType::Group,
                    sub_fields: cloned,
                    clone: Vec::new(),
                    ..field.clone()
                });
            } else {
                resolved.extend(cloned);
            }

            continue;
        }

        let mut field = field.clone();
        field.sub_fields = resolve_clones_within(&field.sub_fields, library, depth);
        for layout in &mut field.layouts {
            layout.sub_fields = resolve_clones_within(&layout.sub_fields, library, depth);
        }
        resolved.push(field);
    }

    resolved
}

/// Indexes definitions by their own key and by their group's key, for `resolve_clones`.
pub fn clone_library<'a>(
    groups: impl IntoIterator<Item = (&'a str, &'a [FieldDefinition])>,
) -> HashMap<String, Vec<FieldDefinition>> {
    fn index(fields: &[FieldDefinition], library: &mut HashMap<String, Vec<FieldDefinition>>) {
        for field in fields {
            if !field.key.is_empty() {
                library.insert(field.key.clone(), vec![field.clone()]);
            }
            index(&field.sub_fields, library);
            for layout in &field.layouts {
                index(&layout.sub_fields, library);
            }
        }
    }

    let mut library = HashMap::new();

    for (group_key, fields) in groups {
        library.insert(group_key.to_owned(), fields.to_vec());
        index(fields, &mut library);
    }

    library
}

/// The problems found while sanitizing, keyed by the value's dotted path.
#[derive(Debug, Default)]
pub struct FieldErrors(pub Vec<(String, String)>);

impl FieldErrors {
    pub fn add(&mut self, path: &str, message: impl Into<String>) {
        self.0.push((path.to_owned(), message.into()));
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Checks submitted values against their definitions and returns what to store.
/// Values without a definition are dropped.
pub fn sanitize(fields: &[FieldDefinition], input: &Value, path: &str, errors: &mut FieldErrors) -> Map<String, Value> {
    let empty = Map::new();
    let input = input.as_object().unwrap_or(&empty);
    let mut stored = Map::new();

    for field in fields {
        if field.kind.is_presentational() || field.name.is_empty() {
            continue;
        }

        let path = format!("{path}.{}", field.name);
        let value = input.get(&field.name).cloned().unwrap_or(Value::Null);

        if is_blank(&value) {
            if field.required {
                errors.add(&path, format!("The {} field is required.", label_of(field)));
            }

            if field.kind == FieldType::TrueFalse {
                stored.insert(field.name.clone(), Value::Bool(false));
            }

            continue;
        }

        if let Some(value) = sanitize_value(field, value, &path, errors) {
            stored.insert(field.name.clone(), value);
        }
    }

    stored
}

fn sanitize_value(field: &FieldDefinition, value: Value, path: &str, errors: &mut FieldErrors) -> Option<Value> {
    let label = label_of(field);

    match field.kind {
        FieldType::Text
        | FieldType::Textarea
        | FieldType::Wysiwyg
        | FieldType::Password
        | FieldType::Oembed
        | FieldType::ColorPicker
        | FieldType::TimePicker => {
            let text = as_text(&value).or_else(|| reject(errors, path, format!("The {label} field must be text.")))?;

            if field.maxlength.is_some_and(|max| text.chars().count() as f64 > max) {
                errors.add(path, format!("The {label} field is too long."));
            }

            Some(Value::String(text))
        }
        FieldType::Email => {
            let text = as_text(&value).unwrap_or_default();

            if !is_email(&text) {
                return reject(
                    errors,
                    path,
                    format!("The {label} field must be a valid email address."),
                );
            }

            Some(Value::String(text))
        }
        FieldType::Url => {
            let text = as_text(&value).unwrap_or_default();

            if !is_link_target(&text) {
                return reject(errors, path, format!("The {label} field must be a valid URL."));
            }

            Some(Value::String(text))
        }
        FieldType::Number | FieldType::Range => {
            let number = lenient::as_number(&value)
                .or_else(|| reject(errors, path, format!("The {label} field must be a number.")))?;

            if field.min.is_some_and(|min| number < min) || field.max.is_some_and(|max| number > max) {
                errors.add(path, format!("The {label} field is out of range."));
            }

            Some(number_value(number))
        }
        FieldType::TrueFalse => Some(Value::Bool(lenient::truthy(&value))),
        FieldType::Select | FieldType::Checkbox | FieldType::Radio | FieldType::ButtonGroup => {
            let chosen: Vec<String> = match &value {
                Value::Array(values) => values.iter().filter_map(as_text).collect(),
                other => as_text(other).into_iter().collect(),
            };
            let open = field.setting_is_on("allow_custom") || field.setting_is_on("other_choice");

            if !open
                && chosen
                    .iter()
                    .any(|value| !field.choices.iter().any(|choice| &choice.value == value))
            {
                return reject(errors, path, format!("The selected {label} is invalid."));
            }

            if field.holds_many() {
                Some(Value::Array(chosen.into_iter().map(Value::String).collect()))
            } else {
                chosen.into_iter().next().map(Value::String)
            }
        }
        FieldType::Image | FieldType::File => match as_id(&value) {
            Some(id) => Some(json!(id)),
            None => reject(errors, path, format!("The {label} field must reference a media item.")),
        },
        FieldType::Form => match as_id(&value) {
            Some(id) => Some(json!(id)),
            None => reject(errors, path, format!("The {label} field must reference a form.")),
        },
        FieldType::Gallery
        | FieldType::Relationship
        | FieldType::PostObject
        | FieldType::PageLink
        | FieldType::User => {
            let ids: Vec<u64> = match &value {
                Value::Array(values) => values.iter().filter_map(as_id).collect(),
                other => as_id(other).into_iter().collect(),
            };

            if ids.is_empty() {
                return reject(errors, path, format!("The {label} field has no valid items."));
            }

            if !field.holds_many() {
                return Some(json!(ids[0]));
            }

            check_count(field, ids.len(), path, errors);

            Some(json!(ids))
        }
        FieldType::Link => {
            let link = match value {
                Value::String(url) => json!({ "url": url, "title": "", "target": "" }),
                Value::Object(link) => json!({
                    "url": link.get("url").and_then(as_text).unwrap_or_default(),
                    "title": link.get("title").and_then(as_text).unwrap_or_default(),
                    "target": link.get("target").and_then(as_text).unwrap_or_default(),
                }),
                _ => return reject(errors, path, format!("The {label} field must be a link.")),
            };

            if !is_link_target(link["url"].as_str().unwrap_or_default()) {
                return reject(errors, path, format!("The {label} field must have a valid URL."));
            }

            Some(link)
        }
        FieldType::DatePicker => match normalize_date(&as_text(&value).unwrap_or_default()) {
            Some(date) => Some(Value::String(date)),
            None => reject(errors, path, format!("The {label} field must be a date (YYYY-MM-DD).")),
        },
        FieldType::DateTimePicker => {
            let text = as_text(&value).unwrap_or_default();
            let (date, time) = text.split_once([' ', 'T']).unwrap_or((&text, "00:00:00"));

            match normalize_date(date) {
                Some(date) if is_time(time) => Some(Value::String(format!("{date} {time}"))),
                _ => reject(
                    errors,
                    path,
                    format!("The {label} field must be a date and time (YYYY-MM-DD HH:MM:SS)."),
                ),
            }
        }
        FieldType::Group => Some(Value::Object(sanitize(&field.sub_fields, &value, path, errors))),
        FieldType::Repeater => {
            let Value::Array(rows) = value else {
                return reject(errors, path, format!("The {label} field must be a list of rows."));
            };

            check_count(field, rows.len(), path, errors);

            let rows = rows
                .iter()
                .enumerate()
                .map(|(index, row)| Value::Object(sanitize(&field.sub_fields, row, &format!("{path}.{index}"), errors)))
                .collect();

            Some(Value::Array(rows))
        }
        FieldType::FlexibleContent => {
            let Value::Array(rows) = value else {
                return reject(errors, path, format!("The {label} field must be a list of layouts."));
            };

            check_count(field, rows.len(), path, errors);

            let mut stored = Vec::with_capacity(rows.len());

            for (index, row) in rows.iter().enumerate() {
                let row_path = format!("{path}.{index}");
                let name = row.get("acf_fc_layout").and_then(Value::as_str).unwrap_or_default();

                let Some(layout) = field.layouts.iter().find(|layout| layout.name == name) else {
                    errors.add(&row_path, format!("`{name}` is not a layout of the {label} field."));
                    continue;
                };

                let mut row = sanitize(&layout.sub_fields, row, &row_path, errors);
                row.insert("acf_fc_layout".to_owned(), Value::String(layout.name.clone()));
                stored.push(Value::Object(row));
            }

            Some(Value::Array(stored))
        }
        FieldType::GoogleMap | FieldType::IconPicker | FieldType::Unknown => Some(value),
        FieldType::Message | FieldType::Accordion | FieldType::Tab | FieldType::Clone => None,
    }
}

/// The IDs of other records that stored values point at.
#[derive(Debug, Default)]
pub struct References {
    pub media: HashSet<u64>,
    pub entries: HashSet<u64>,
    pub users: HashSet<u64>,
    pub forms: HashSet<u64>,
}

pub fn collect_references(fields: &[FieldDefinition], values: &Value, references: &mut References) {
    for field in fields {
        let Some(value) = values.get(&field.name) else {
            continue;
        };

        let ids = || -> Vec<u64> {
            match value {
                Value::Array(values) => values.iter().filter_map(as_id).collect(),
                other => as_id(other).into_iter().collect(),
            }
        };

        match field.kind {
            FieldType::Image | FieldType::File | FieldType::Gallery => references.media.extend(ids()),
            FieldType::PostObject | FieldType::PageLink | FieldType::Relationship => references.entries.extend(ids()),
            FieldType::User => references.users.extend(ids()),
            FieldType::Form => references.forms.extend(ids()),
            FieldType::Group => collect_references(&field.sub_fields, value, references),
            FieldType::Repeater => {
                for row in value.as_array().into_iter().flatten() {
                    collect_references(&field.sub_fields, row, references);
                }
            }
            FieldType::FlexibleContent => {
                for row in value.as_array().into_iter().flatten() {
                    if let Some(layout) = layout_of(field, row) {
                        collect_references(&layout.sub_fields, row, references);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The records `collect_references` asked for, already shaped for the API.
#[derive(Debug, Default)]
pub struct Resolved {
    pub media: HashMap<u64, Value>,
    pub entries: HashMap<u64, Value>,
    pub users: HashMap<u64, Value>,
    pub forms: HashMap<u64, Value>,
}

/// The writing inside custom field values, by field name, however deeply
/// repeaters and layouts nest it. Entries keep all their words in fields, so
/// this is what SEO scores and summarizes. A value of one word is skipped,
/// because it is far more often a choice, a colour or an address than prose.
pub fn writing(values: &Value) -> Vec<(&str, &str)> {
    fn walk<'a>(name: &'a str, value: &'a Value, found: &mut Vec<(&'a str, &'a str)>) {
        match value {
            Value::String(text) if strip_html(text).split_whitespace().nth(1).is_some() => found.push((name, text)),
            Value::Array(items) => items.iter().for_each(|item| walk(name, item, found)),
            Value::Object(map) => map
                .iter()
                .filter(|(key, _)| key.as_str() != "acf_fc_layout")
                .for_each(|(key, value)| walk(key, value, found)),
            _ => {}
        }
    }

    let mut found = Vec::new();
    walk("", values, &mut found);

    found
}

/// The writing in custom field values as one body of HTML.
pub fn body(values: &Value) -> String {
    writing(values)
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Shapes stored values for the API. Every defined field appears in the
/// output, so a frontend can rely on the keys.
pub fn format(fields: &[FieldDefinition], values: &Value, resolved: &Resolved) -> Map<String, Value> {
    let mut output = Map::new();

    for field in fields {
        if field.kind.is_presentational() || field.name.is_empty() {
            continue;
        }

        let value = values.get(&field.name).filter(|value| !value.is_null());

        output.insert(field.name.clone(), format_value(field, value, resolved));
    }

    output
}

fn format_value(field: &FieldDefinition, value: Option<&Value>, resolved: &Resolved) -> Value {
    let return_format = field.return_format.as_deref().unwrap_or_default();

    let lookup = |records: &HashMap<u64, Value>, plain: bool| -> Value {
        let ids: Vec<u64> = match value {
            Some(Value::Array(values)) => values.iter().filter_map(as_id).collect(),
            Some(other) => as_id(other).into_iter().collect(),
            None => Vec::new(),
        };

        let mut found = ids.into_iter().filter_map(|id| match records.get(&id) {
            Some(_) if plain && return_format == "id" => Some(json!(id)),
            Some(record) if plain && return_format == "url" => record.get("url").cloned(),
            Some(record) => Some(record.clone()),
            None => None,
        });

        if field.holds_many() {
            Value::Array(found.collect())
        } else {
            found.next().unwrap_or(Value::Null)
        }
    };

    match field.kind {
        FieldType::Image | FieldType::File | FieldType::Gallery => lookup(&resolved.media, true),
        FieldType::PostObject | FieldType::Relationship => lookup(&resolved.entries, true),
        FieldType::PageLink => match lookup(&resolved.entries, false) {
            Value::Array(entries) => entries.iter().map(|entry| entry["path"].clone()).collect(),
            entry => entry.get("path").cloned().unwrap_or(Value::Null),
        },
        FieldType::User => lookup(&resolved.users, true),
        FieldType::Form => lookup(&resolved.forms, true),
        FieldType::TrueFalse => Value::Bool(value.is_some_and(lenient::truthy)),
        FieldType::Group => Value::Object(format(&field.sub_fields, value.unwrap_or(&Value::Null), resolved)),
        FieldType::Repeater => value
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .map(|row| Value::Object(format(&field.sub_fields, row, resolved)))
                    .collect()
            })
            .unwrap_or_else(|| json!([])),
        FieldType::FlexibleContent => value
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(|row| {
                        let layout = layout_of(field, row)?;
                        let mut formatted = format(&layout.sub_fields, row, resolved);
                        formatted.insert("acf_fc_layout".to_owned(), Value::String(layout.name.clone()));
                        Some(Value::Object(formatted))
                    })
                    .collect()
            })
            .unwrap_or_else(|| json!([])),
        FieldType::Select | FieldType::Checkbox if field.holds_many() => value.cloned().unwrap_or_else(|| json!([])),
        _ => value.cloned().unwrap_or_else(|| match &field.default_value {
            Value::String(default) if default.is_empty() => Value::Null,
            default => default.clone(),
        }),
    }
}

fn layout_of<'a>(field: &'a FieldDefinition, row: &Value) -> Option<&'a Layout> {
    let name = row.get("acf_fc_layout")?.as_str()?;

    field.layouts.iter().find(|layout| layout.name == name)
}

fn check_count(field: &FieldDefinition, count: usize, path: &str, errors: &mut FieldErrors) {
    let label = label_of(field);

    if field.min.is_some_and(|min| (count as f64) < min) {
        errors.add(
            path,
            format!(
                "The {label} field needs at least {} items.",
                field.min.unwrap_or_default()
            ),
        );
    }

    if field.max.is_some_and(|max| max > 0.0 && count as f64 > max) {
        errors.add(
            path,
            format!(
                "The {label} field allows at most {} items.",
                field.max.unwrap_or_default()
            ),
        );
    }
}

fn reject<T>(errors: &mut FieldErrors, path: &str, message: String) -> Option<T> {
    errors.add(path, message);

    None
}

fn label_of(field: &FieldDefinition) -> &str {
    if field.label.is_empty() {
        &field.name
    } else {
        &field.label
    }
}

fn is_blank(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        Value::Array(values) => values.is_empty(),
        _ => false,
    }
}

fn as_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

/// Reads a record ID from a number, a numeric string, or an object with an `id`.
fn as_id(value: &Value) -> Option<u64> {
    match value {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => text.trim().parse().ok(),
        Value::Object(record) => record.get("id").or_else(|| record.get("ID")).and_then(as_id),
        _ => None,
    }
    .filter(|id| *id > 0)
}

fn number_value(number: f64) -> Value {
    if number.fract() == 0.0 && number.abs() < 9e15 {
        json!(number as i64)
    } else {
        json!(number)
    }
}

pub fn is_email(text: &str) -> bool {
    text.split_once('@').is_some_and(|(user, host)| {
        !user.is_empty() && host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && !text.contains(' ')
    })
}

fn is_link_target(url: &str) -> bool {
    let url = url.trim();
    let lowered = url.to_ascii_lowercase();

    if url.is_empty() || url.contains(char::is_whitespace) || lowered.starts_with("javascript:") {
        return false;
    }

    ["http://", "https://", "mailto:", "tel:", "/", "#"]
        .iter()
        .any(|prefix| lowered.starts_with(prefix))
}

/// Accepts `YYYY-MM-DD` and ACF's stored `YYYYMMDD`.
fn normalize_date(text: &str) -> Option<String> {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();

    if digits.len() != 8 || !(text.len() == 8 || (text.len() == 10 && text.matches('-').count() == 2)) {
        return None;
    }

    let (year, month, day) = (&digits[..4], &digits[4..6], &digits[6..]);
    let (month_number, day_number): (u32, u32) = (month.parse().ok()?, day.parse().ok()?);

    ((1..=12).contains(&month_number) && (1..=31).contains(&day_number)).then(|| format!("{year}-{month}-{day}"))
}

fn is_time(text: &str) -> bool {
    let parts: Vec<&str> = text.split(':').collect();

    (2..=3).contains(&parts.len())
        && parts
            .iter()
            .all(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_digit()))
        && parts[0].parse::<u8>().is_ok_and(|hour| hour < 24)
        && parts[1..]
            .iter()
            .all(|part| part.parse::<u8>().is_ok_and(|value| value < 60))
}

/// Deserializers for the loose types ACF exports: `1` and `"1"` for `true`,
/// `""` for a missing number, and maps where lists are expected.
pub mod lenient {
    use super::*;

    pub fn truthy(value: &Value) -> bool {
        match value {
            Value::Bool(flag) => *flag,
            Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
            Value::String(text) => !matches!(
                text.trim().to_ascii_lowercase().as_str(),
                "" | "0" | "false" | "no" | "off"
            ),
            Value::Array(values) => !values.is_empty(),
            Value::Object(_) => true,
            Value::Null => false,
        }
    }

    pub fn as_number(value: &Value) -> Option<f64> {
        match value {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => text.trim().parse().ok(),
            _ => None,
        }
    }

    pub fn boolean<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
        Ok(truthy(&Value::deserialize(deserializer)?))
    }

    pub fn number<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f64>, D::Error> {
        Ok(as_number(&Value::deserialize(deserializer)?))
    }

    pub fn strings<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
        Ok(match Value::deserialize(deserializer)? {
            Value::String(text) if !text.is_empty() => vec![text],
            Value::Array(values) => values.iter().filter_map(as_text).collect(),
            _ => Vec::new(),
        })
    }

    pub fn choices<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Choice>, D::Error> {
        Ok(match Value::deserialize(deserializer)? {
            Value::Object(choices) => choices
                .into_iter()
                .map(|(value, label)| Choice {
                    label: as_text(&label).unwrap_or_else(|| value.clone()),
                    value,
                })
                .collect(),
            Value::Array(choices) => choices
                .iter()
                .filter_map(|choice| match choice {
                    Value::Object(choice) => {
                        let value = choice.get("value").and_then(as_text)?;
                        let label = choice.get("label").and_then(as_text).unwrap_or_else(|| value.clone());

                        Some(Choice { value, label })
                    }
                    other => as_text(other).map(|value| Choice {
                        label: value.clone(),
                        value,
                    }),
                })
                .collect(),
            _ => Vec::new(),
        })
    }

    pub fn layouts<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Layout>, D::Error> {
        let layouts = match Value::deserialize(deserializer)? {
            Value::Object(layouts) => layouts.into_iter().map(|(_, layout)| layout).collect(),
            Value::Array(layouts) => layouts,
            _ => Vec::new(),
        };

        layouts
            .into_iter()
            .map(|layout| serde_json::from_value(layout).map_err(serde::de::Error::custom))
            .collect()
    }
}
