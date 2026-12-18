//! Checking what a visitor sent against the form: only the fields they could
//! see count, each value is tidied into the shape it is stored in, and every
//! problem is reported under the field's name.

use std::collections::HashMap;

use laravel::http::UploadedFile;
use serde_json::{Map, Value, json};

use super::{FormField, FormFieldType, logic, page_numbers};
use crate::cms::fields::{is_email, lenient};
use crate::cms::sites;

/// File types a file field takes when it names none.
const USUAL_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "heic", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods",
    "rtf", "txt", "csv", "zip",
];

/// Office documents are zip archives inside, so their contents read as a zip.
const ZIPPED_DOCUMENTS: &[&str] = &["docx", "xlsx", "pptx", "odt", "ods", "zip"];

const DEFAULT_MEGABYTES: f64 = 10.0;

#[derive(Debug, Default)]
pub struct Checked {
    /// The tidied values of the visible fields that were filled in, by field name.
    pub values: Map<String, Value>,
    pub errors: Vec<(String, String)>,
}

impl Checked {
    fn fail(&mut self, path: &str, message: impl Into<String>) {
        self.errors.push((path.to_owned(), message.into()));
    }
}

/// Checks a submission. With `page`, counting from 1, only that page's fields
/// are checked, as a multi-page form does before it moves on.
pub fn check(
    fields: &[FormField],
    input: &Value,
    files: &HashMap<String, Vec<UploadedFile>>,
    page: Option<usize>,
) -> Checked {
    let raw = input.as_object().cloned().unwrap_or_default();
    let shown = logic::visible(fields, &raw);
    let pages = page_numbers(fields);
    let mut checked = Checked::default();

    for (field, on_page) in fields.iter().zip(pages) {
        if !field.kind.holds_value()
            || !shown.get(&field.name).copied().unwrap_or(true)
            || page.is_some_and(|page| page != on_page + 1)
        {
            continue;
        }

        if field.kind == FormFieldType::File {
            check_files(
                field,
                files.get(&field.name).map(Vec::as_slice).unwrap_or_default(),
                &mut checked,
            );
            continue;
        }

        let mut value = raw.get(&field.name).cloned().unwrap_or(Value::Null);
        if field.kind == FormFieldType::Hidden && is_blank(&value) {
            value = field.default_value.clone();
        }

        if let Some(value) = tidy(field, value, &mut checked) {
            checked.values.insert(field.name.clone(), value);
        }
    }

    checked
}

fn tidy(field: &FormField, value: Value, checked: &mut Checked) -> Option<Value> {
    let label = field.label();
    let path = field.name.as_str();

    if field.kind == FormFieldType::Name || field.kind == FormFieldType::Address {
        return tidy_parts(field, &value, checked);
    }

    if is_blank(&value) {
        if field.required {
            checked.fail(path, required_message(field));
        }
        return None;
    }

    match field.kind {
        FormFieldType::Text | FormFieldType::Textarea | FormFieldType::Hidden => {
            let text = text_of(&value)?;

            if field.max_length.is_some_and(|max| text.chars().count() as f64 > max) {
                checked.fail(path, format!("The {label} field is too long."));
            }
            if let Some(pattern) = field.pattern.as_deref().filter(|pattern| !pattern.is_empty())
                && let Ok(pattern) = regex::Regex::new(&format!("^(?:{pattern})$"))
                && !pattern.is_match(&text)
            {
                checked.fail(
                    path,
                    field
                        .pattern_message
                        .clone()
                        .unwrap_or_else(|| format!("The {label} field is not in the right format.")),
                );
            }

            Some(Value::String(text))
        }
        FormFieldType::Email => {
            let text = text_of(&value)?;

            if !is_email(&text) {
                checked.fail(path, format!("The {label} field must be a valid email address."));
            }

            Some(Value::String(text))
        }
        FormFieldType::Phone => {
            let text = text_of(&value)?;
            let digits = text.chars().filter(char::is_ascii_digit).count();

            if !text
                .chars()
                .all(|character| character.is_ascii_digit() || " +-().".contains(character))
                || !(6..=20).contains(&digits)
            {
                checked.fail(path, format!("The {label} field must be a valid phone number."));
            }

            Some(Value::String(text))
        }
        FormFieldType::Number => {
            let Some(number) = lenient::as_number(&value) else {
                checked.fail(path, format!("The {label} field must be a number."));
                return None;
            };

            if let Some(min) = field.min.filter(|min| number < *min) {
                checked.fail(path, format!("The {label} field must be at least {min}."));
            }
            if let Some(max) = field.max.filter(|max| number > *max) {
                checked.fail(path, format!("The {label} field must be at most {max}."));
            }

            Some(json!(number))
        }
        FormFieldType::Url => {
            let text = text_of(&value)?;

            if !(text.starts_with("https://") || text.starts_with("http://")) || text.contains(char::is_whitespace) {
                checked.fail(
                    path,
                    format!("The {label} field must be a web address starting with http."),
                );
            }

            Some(Value::String(text))
        }
        FormFieldType::Select if field.multiple => chosen_many(field, &value, checked),
        FormFieldType::Checkbox => chosen_many(field, &value, checked),
        FormFieldType::Select | FormFieldType::Radio => {
            let text = text_of(&value)?;

            if !field.choices.iter().any(|choice| choice.value == text) {
                checked.fail(path, format!("Choose one of the options for {label}."));
            }

            Some(Value::String(text))
        }
        FormFieldType::Consent => {
            if !lenient::truthy(&value) {
                if field.required {
                    checked.fail(path, required_message(field));
                }
                return None;
            }

            Some(Value::Bool(true))
        }
        FormFieldType::Date => {
            let text = text_of(&value)?;

            if !is_date(&text) {
                checked.fail(path, format!("The {label} field must be a date like 2026-12-31."));
            }

            Some(Value::String(text))
        }
        FormFieldType::Time => {
            let text = text_of(&value)?;
            let valid = text.split_once(':').is_some_and(|(hours, minutes)| {
                hours.parse::<u8>().is_ok_and(|hours| hours < 24)
                    && minutes.len() == 2
                    && minutes.parse::<u8>().is_ok_and(|minutes| minutes < 60)
            });

            if !valid {
                checked.fail(path, format!("The {label} field must be a time like 14:30."));
            }

            Some(Value::String(text))
        }
        _ => None,
    }
}

fn tidy_parts(field: &FormField, value: &Value, checked: &mut Checked) -> Option<Value> {
    let mut parts = Map::new();

    for (name, label, needed) in field.kind.parts() {
        match value.get(name).and_then(text_of).filter(|text| !text.is_empty()) {
            Some(text) => {
                parts.insert((*name).to_owned(), Value::String(text));
            }
            None if field.required && *needed => {
                checked.fail(&format!("{}.{name}", field.name), format!("{label} is required."));
            }
            None => {}
        }
    }

    (!parts.is_empty()).then_some(Value::Object(parts))
}

fn chosen_many(field: &FormField, value: &Value, checked: &mut Checked) -> Option<Value> {
    let label = field.label();
    let chosen: Vec<String> = match value {
        Value::Array(items) => items
            .iter()
            .filter_map(text_of)
            .filter(|text| !text.is_empty())
            .collect(),
        other => text_of(other).into_iter().collect(),
    };

    if chosen
        .iter()
        .any(|text| !field.choices.iter().any(|choice| &choice.value == text))
    {
        checked.fail(&field.name, format!("Choose from the options for {label}."));
    }
    if field.required && chosen.is_empty() {
        checked.fail(&field.name, required_message(field));
    }
    if let Some(min) = field
        .min
        .filter(|min| (chosen.len() as f64) < *min && !chosen.is_empty())
    {
        checked.fail(&field.name, format!("Choose at least {min} options for {label}."));
    }
    if let Some(max) = field.max.filter(|max| *max > 0.0 && chosen.len() as f64 > *max) {
        checked.fail(&field.name, format!("Choose at most {max} options for {label}."));
    }

    (!chosen.is_empty()).then(|| json!(chosen))
}

fn check_files(field: &FormField, uploads: &[UploadedFile], checked: &mut Checked) {
    let label = field.label();
    let allowed: Vec<&str> = if field.allowed_extensions.is_empty() {
        USUAL_EXTENSIONS.to_vec()
    } else {
        field.allowed_extensions.iter().map(String::as_str).collect()
    };
    let largest = field
        .max_file_size
        .filter(|size| *size > 0.0)
        .unwrap_or(DEFAULT_MEGABYTES);
    let most = if field.multiple {
        field.max_files.filter(|most| *most > 0.0).unwrap_or(10.0) as usize
    } else {
        1
    };

    if uploads.is_empty() {
        if field.required {
            checked.fail(&field.name, required_message(field));
        }
        return;
    }

    if uploads.len() > most {
        checked.fail(&field.name, format!("{label} takes at most {most} files."));
    }

    for upload in uploads {
        let claimed = upload.client_extension().unwrap_or_default().to_ascii_lowercase();
        // A file's contents decide what it is, so a renamed program is still turned away...
        let sniffed = upload.extension().map(str::to_ascii_lowercase);
        let fits = allowed.contains(&claimed.as_str())
            && sniffed.as_deref().is_none_or(|sniffed| {
                allowed.contains(&sniffed)
                    || (sniffed == "zip" && ZIPPED_DOCUMENTS.contains(&claimed.as_str()))
                    || (sniffed == "jpg" && claimed == "jpeg")
            });

        if !fits {
            checked.fail(
                &field.name,
                format!(
                    "{} is not a type of file {label} takes ({}).",
                    upload.client_name(),
                    allowed.join(", ")
                ),
            );
        }
        if upload.size() as f64 > largest * 1024.0 * 1024.0 {
            checked.fail(
                &field.name,
                format!(
                    "{} is larger than the {largest} MB {label} takes.",
                    upload.client_name()
                ),
            );
        }
    }
}

/// Keeps a submission's files on the private disk and records them under their fields.
pub async fn keep_files(
    form: u64,
    fields: &[FormField],
    files: &HashMap<String, Vec<UploadedFile>>,
    values: &mut Map<String, Value>,
) -> laravel::Result<()> {
    let directory = match sites::current() {
        site if site.is_empty() => format!("forms/{form}"),
        site => format!("{}/forms/{form}", sites::media_root(&site)),
    };

    for field in fields.iter().filter(|field| field.kind == FormFieldType::File) {
        let Some(uploads) = files.get(&field.name).filter(|uploads| !uploads.is_empty()) else {
            continue;
        };

        let mut kept = Vec::new();
        for upload in uploads {
            let path = upload.store(directory.clone()).disk("local").await?;
            kept.push(json!({
                "name": upload.client_name(),
                "size": upload.size(),
                "mime_type": upload.content_type().or(upload.client_content_type()),
                "path": path,
            }));
        }

        values.insert(field.name.clone(), Value::Array(kept));
    }

    Ok(())
}

fn required_message(field: &FormField) -> String {
    field
        .error_message
        .clone()
        .filter(|message| !message.is_empty())
        .unwrap_or_else(|| format!("The {} field is required.", field.label()))
}

fn is_blank(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        Value::Array(items) => items.iter().all(is_blank),
        _ => false,
    }
}

fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.trim().to_owned()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

fn is_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();

    parts.len() == 3
        && parts[0].len() == 4
        && parts
            .iter()
            .all(|part| part.chars().all(|character| character.is_ascii_digit()))
        && parts[1].parse::<u8>().is_ok_and(|month| (1..=12).contains(&month))
        && parts[2].parse::<u8>().is_ok_and(|day| (1..=31).contains(&day))
}
