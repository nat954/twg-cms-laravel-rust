//! Forms that frontends render and visitors submit: their fields, the logic
//! that shows and hides them, how a submission is checked, and what happens
//! after one arrives (the entry, the notification emails, the confirmation).

pub mod logic;
pub mod notifications;
pub mod spam;
pub mod submissions;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub use logic::Logic;

use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, invalid};

use crate::cms::content;
use crate::cms::fields::{Choice, FieldErrors, lenient};

use crate::models::{Form, FormEntry, FormEntryStatus};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormFieldType {
    #[default]
    Text,
    Textarea,
    Email,
    Phone,
    Number,
    Url,
    Select,
    Radio,
    Checkbox,
    /// A single box to tick, such as agreeing to terms.
    Consent,
    Date,
    Time,
    /// First and last name.
    Name,
    /// Street, city, region, postcode and country.
    Address,
    File,
    Hidden,
    /// Text or markup shown between fields.
    Html,
    /// A heading that splits a page into sections.
    Section,
    /// Starts the next page of a multi-page form.
    Page,
    #[serde(other)]
    Unknown,
}

impl FormFieldType {
    /// Whether a visitor fills the field in, as opposed to fields that only lay the form out.
    pub fn holds_value(self) -> bool {
        !matches!(self, Self::Html | Self::Section | Self::Page | Self::Unknown)
    }

    pub fn has_choices(self) -> bool {
        matches!(self, Self::Select | Self::Radio | Self::Checkbox)
    }

    /// The parts a composite field's value is made of.
    pub fn parts(self) -> &'static [(&'static str, &'static str, bool)] {
        match self {
            Self::Name => &[("first", "First name", true), ("last", "Last name", true)],
            Self::Address => &[
                ("street", "Street address", true),
                ("street2", "Address line 2", false),
                ("city", "City", true),
                ("region", "Region", false),
                ("postcode", "Postcode", true),
                ("country", "Country", true),
            ],
            _ => &[],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FormField {
    /// Stable across renames, so logic and notifications keep pointing at the field.
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: FormFieldType,
    #[serde(default)]
    pub label: String,
    /// The key the field's value is submitted and stored under.
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    #[serde(default, deserialize_with = "lenient::boolean")]
    pub required: bool,
    /// Shown instead of the standard message when a required field is left empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub default_value: Value,
    #[serde(
        default,
        deserialize_with = "lenient::choices",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub choices: Vec<Choice>,
    /// Lets a select take several choices, or a file field several files.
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
    pub max_length: Option<f64>,
    /// A regular expression the whole value must match.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern_message: Option<String>,
    /// File extensions a file field takes, such as `pdf`. Empty takes the usual documents and images.
    #[serde(
        default,
        deserialize_with = "lenient::strings",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub allowed_extensions: Vec<String>,
    /// The largest file a file field takes, in megabytes.
    #[serde(
        default,
        deserialize_with = "lenient::number",
        skip_serializing_if = "Option::is_none"
    )]
    pub max_file_size: Option<f64>,
    #[serde(
        default,
        deserialize_with = "lenient::number",
        skip_serializing_if = "Option::is_none"
    )]
    pub max_files: Option<f64>,
    /// The body of an HTML field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// `full`, `half` or `third` of the form's width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css_class: Option<String>,
    /// On a page field, the labels of the buttons that move between pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_label: Option<String>,
    /// When the field shows. On a page field, it shows or hides the whole page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conditions: Option<Logic>,
}

impl FormField {
    pub fn label(&self) -> &str {
        if self.label.is_empty() { &self.name } else { &self.label }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FormSettings {
    pub submit_label: String,
    /// Shown or followed after a submission: the first whose conditions match.
    pub confirmations: Vec<Confirmation>,
    pub notifications: Vec<Notification>,
    /// Keeps entries in the admin. Off, a submission is only emailed.
    pub store_entries: bool,
    /// Keeps the visitor's IP address and browser with each entry.
    pub save_ip: bool,
    /// Treats submissions that fill in the hidden trap field as spam.
    pub honeypot: bool,
    /// Treats submissions sent sooner than this after the form was fetched as spam.
    pub min_seconds: u32,
    /// Closes the form once it has this many entries.
    pub limit_entries: Option<u32>,
    pub closed_message: String,
}

impl Default for FormSettings {
    fn default() -> Self {
        Self {
            submit_label: "Submit".to_owned(),
            confirmations: vec![Confirmation::default()],
            notifications: Vec::new(),
            store_entries: true,
            save_ip: true,
            honeypot: true,
            min_seconds: 0,
            limit_entries: None,
            closed_message: "This form is no longer taking submissions.".to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfirmationKind {
    #[default]
    Message,
    Redirect,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Confirmation {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: ConfirmationKind,
    /// May hold merge tags such as `{name}` or `{all_fields}`.
    pub message: String,
    pub url: String,
    pub conditions: Option<Logic>,
}

impl Default for Confirmation {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "Default confirmation".to_owned(),
            kind: ConfirmationKind::Message,
            message: "Thanks for getting in touch. We'll get back to you soon.".to_owned(),
            url: String::new(),
            conditions: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notification {
    pub id: String,
    pub name: String,
    pub active: bool,
    /// Comma-separated addresses. Merge tags such as `{email}` send to what a visitor typed.
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub reply_to: String,
    pub from_name: String,
    pub subject: String,
    pub message: String,
    pub conditions: Option<Logic>,
}

impl Default for Notification {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "Admin notification".to_owned(),
            active: true,
            to: String::new(),
            cc: String::new(),
            bcc: String::new(),
            reply_to: String::new(),
            from_name: String::new(),
            subject: "New submission from {form_title}".to_owned(),
            message: "{all_fields}".to_owned(),
            conditions: None,
        }
    }
}

impl Notification {
    pub fn to(address: &str) -> Self {
        Self {
            to: address.to_owned(),
            ..Self::default()
        }
    }
}

/// Fills in what a saved definition leaves out, and lists what is wrong with it.
pub fn tidy(fields: &mut [FormField], settings: &mut FormSettings, errors: &mut FieldErrors) {
    let mut ids = HashSet::new();
    let mut names = HashSet::new();

    for (index, field) in fields.iter_mut().enumerate() {
        let path = format!("fields.{index}");

        if field.id.is_empty() || !ids.insert(field.id.clone()) {
            field.id = fresh_id();
            ids.insert(field.id.clone());
        }

        if !field.kind.holds_value() {
            field.name = String::new();
            continue;
        }

        if field.name.is_empty() {
            field.name = name_from(field.label());
        }
        if field.name.is_empty() {
            field.name = format!("field_{}", index + 1);
        }

        if !field
            .name
            .chars()
            .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_')
        {
            errors.add(
                &format!("{path}.name"),
                "Field names may use lowercase letters, numbers and underscores.",
            );
        } else if !names.insert(field.name.clone()) {
            errors.add(
                &format!("{path}.name"),
                format!("Another field is already named {}.", field.name),
            );
        }

        if field.kind.has_choices() && field.choices.is_empty() {
            errors.add(
                &format!("{path}.choices"),
                format!("The {} field needs choices.", field.label()),
            );
        }

        if let Some(pattern) = field.pattern.as_deref().filter(|pattern| !pattern.is_empty())
            && regex::Regex::new(pattern).is_err()
        {
            errors.add(
                &format!("{path}.pattern"),
                "The pattern is not a valid regular expression.",
            );
        }

        field.allowed_extensions = field
            .allowed_extensions
            .iter()
            .map(|extension| extension.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|extension| !extension.is_empty())
            .collect();
    }

    for (index, field) in fields.iter().enumerate() {
        if let Some(conditions) = &field.conditions {
            check_rules(conditions, &names, &format!("fields.{index}.conditions"), errors);
        }
    }

    for (index, confirmation) in settings.confirmations.iter_mut().enumerate() {
        if confirmation.id.is_empty() {
            confirmation.id = fresh_id();
        }
        if confirmation.kind == ConfirmationKind::Redirect && !is_web_address(&confirmation.url) {
            errors.add(
                &format!("settings.confirmations.{index}.url"),
                "A redirect needs a full address or a path starting with /.",
            );
        }
        if let Some(conditions) = &confirmation.conditions {
            check_rules(
                conditions,
                &names,
                &format!("settings.confirmations.{index}.conditions"),
                errors,
            );
        }
    }

    if settings.confirmations.is_empty() {
        settings.confirmations.push(Confirmation {
            id: fresh_id(),
            ..Confirmation::default()
        });
    }

    for (index, notification) in settings.notifications.iter_mut().enumerate() {
        if notification.id.is_empty() {
            notification.id = fresh_id();
        }
        if notification.active && notification.to.trim().is_empty() {
            errors.add(
                &format!("settings.notifications.{index}.to"),
                "Say who the notification goes to.",
            );
        }
        if let Some(conditions) = &notification.conditions {
            check_rules(
                conditions,
                &names,
                &format!("settings.notifications.{index}.conditions"),
                errors,
            );
        }
    }

    if settings.submit_label.trim().is_empty() {
        settings.submit_label = FormSettings::default().submit_label;
    }
}

fn check_rules(logic: &Logic, names: &HashSet<String>, path: &str, errors: &mut FieldErrors) {
    for (index, rule) in logic.rules.iter().enumerate() {
        if !names.contains(&rule.field) {
            errors.add(
                &format!("{path}.rules.{index}.field"),
                format!("The rule looks at a field this form does not have: {}.", rule.field),
            );
        }
    }
}

fn is_web_address(url: &str) -> bool {
    let url = url.trim();

    !url.contains(char::is_whitespace)
        && (url.starts_with("https://") || url.starts_with("http://") || url.starts_with('/'))
}

fn fresh_id() -> String {
    laravel::str::random(8).to_lowercase()
}

pub fn name_from(label: &str) -> String {
    let mut name = String::new();

    for character in label.to_lowercase().chars() {
        if character.is_ascii_alphanumeric() {
            name.push(character);
        } else if !name.is_empty() && !name.ends_with('_') {
            name.push('_');
        }
    }

    name.trim_end_matches('_').chars().take(60).collect()
}

/// Which page each field is on, counting from 0. A page field starts the page it is on.
pub fn page_numbers(fields: &[FormField]) -> Vec<usize> {
    let mut page = 0;

    fields
        .iter()
        .enumerate()
        .map(|(index, field)| {
            if field.kind == FormFieldType::Page && index > 0 {
                page += 1;
            }
            page
        })
        .collect()
}

/// What a frontend needs to draw the form and send it. Notification and spam
/// settings stay private, apart from what the frontend has to send back.
pub fn definition(form: &Form, entries: u64) -> laravel::Result<Value> {
    let settings = &form.settings;
    let numbers = page_numbers(&form.fields);
    let mut pages: Vec<Value> = Vec::new();

    for (field, page) in form.fields.iter().zip(&numbers) {
        if pages.len() <= *page {
            let starts = (field.kind == FormFieldType::Page).then_some(field);
            pages.push(json!({
                "number": page + 1,
                "title": starts.map(|field| field.label.clone()).filter(|title| !title.is_empty()),
                "next_label": starts.and_then(|field| field.next_label.clone()),
                "previous_label": starts.and_then(|field| field.previous_label.clone()),
                "conditions": starts.and_then(|field| field.conditions.clone()),
            }));
        }
    }

    let open = form.active && settings.limit_entries.is_none_or(|limit| entries < u64::from(limit));
    let fields: Vec<Value> = form
        .fields
        .iter()
        .zip(&numbers)
        .filter(|(field, _)| field.kind != FormFieldType::Page && field.kind != FormFieldType::Unknown)
        .map(|(field, page)| {
            let mut shown = serde_json::to_value(field).unwrap_or_default();
            shown["page"] = json!(page + 1);
            if !field.kind.parts().is_empty() {
                shown["parts"] = field
                    .kind
                    .parts()
                    .iter()
                    .map(|(name, label, required)| json!({ "name": name, "label": label, "required": required }))
                    .collect();
            }
            shown
        })
        .collect();

    Ok(json!({
        "id": form.id,
        "slug": form.slug,
        "title": form.title,
        "description": form.description,
        "open": open,
        "closed_message": (!open).then(|| settings.closed_message.clone()),
        "fields": fields,
        "pages": pages,
        "submit_label": settings.submit_label,
        "spam": {
            "honeypot": settings.honeypot.then_some(spam::HONEYPOT),
            "token": spam::token(form.id)?,
        },
        "submit_url": laravel::url::to(&format!("/api/v1/forms/{}/submissions", form.slug)),
    }))
}

/// How many entries count towards a form's limit. Forms without a limit are not counted.
pub async fn entries_of(form: &Form) -> laravel::Result<u64> {
    if form.settings.limit_entries.is_none() {
        return Ok(0);
    }

    FormEntry::query()
        .filter(FormEntry::form_id.eq(form.id))
        .filter(FormEntry::status.eq(FormEntryStatus::Active))
        .count()
        .await
}

/// A whole form as JSON, the shape the management API takes, such as a site template's forms.
#[derive(Deserialize)]
struct Blueprint {
    title: String,
    #[serde(default)]
    slug: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    fields: Vec<FormField>,
    #[serde(default)]
    settings: FormSettings,
    #[serde(default)]
    active: Option<bool>,
}

/// Creates a form from its JSON definition, failing as the management API would on a bad one.
pub async fn create(definition: &Value) -> laravel::Result<Form> {
    let mut blueprint: Blueprint = match serde_json::from_value(definition.clone()) {
        Ok(blueprint) => blueprint,
        Err(error) => invalid!(form => format!("The form is not valid: {error}.")),
    };
    let slug = blueprint.slug.clone().unwrap_or_else(|| blueprint.title.ascii().slug());

    if slug.is_empty() || Form::query().filter(Form::slug.eq(&slug)).exists().await? {
        invalid!(slug => format!("Another form already uses the slug {slug}."));
    }

    let mut errors = FieldErrors::default();
    tidy(&mut blueprint.fields, &mut blueprint.settings, &mut errors);
    if !errors.is_empty() {
        let mut problems = InvalidInput::new();
        for (path, message) in errors.0 {
            problems.add(path, message);
        }
        return Err(problems.into());
    }

    let form = create!(Form {
        slug,
        title: blueprint.title,
        description: blueprint.description,
        fields: blueprint.fields,
        settings: blueprint.settings,
        active: blueprint.active.unwrap_or(true),
    })
    .await?;

    content::changed("form", "created", form.id, None).await?;

    Ok(form)
}
