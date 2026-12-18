pub mod copies;
pub mod entries;
pub mod exports;
pub mod files;

use laravel::http::NoContent;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::{Listing, reject_invalid_fields, submitted};
use crate::cms::content;
use crate::cms::fields::FieldErrors;
use crate::cms::forms::{self, FormField, FormSettings, Notification};
use crate::models::{Form, FormEntry, FormEntryStatus, User};

pub async fn index(Query(listing): Query<Listing>) -> laravel::Result<Json<Value>> {
    let mut query = Form::query();

    if let Some(search) = &listing.search {
        query = query.filter(Form::title.contains(search) | Form::slug.contains(search));
    }

    let total = query.clone().count().await?;
    let forms = query
        .order_by(Form::title)
        .limit(u64::from(listing.per_page))
        .offset(listing.offset())
        .get()
        .await?;

    let mut rows = Vec::with_capacity(forms.len());
    for form in &forms {
        rows.push(summary(form).await?);
    }

    Ok(Json(json!({ "data": rows, "meta": listing.meta(total) })))
}

pub async fn show(form: Form) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "data": summary(&form).await? })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct FormInput {
    #[validate(required, max_length(255))]
    pub(crate) title: String,
    #[validate(max_length(80), alpha_dash, ascii, lowercase)]
    pub(crate) slug: Option<String>,
    pub(crate) description: Option<String>,
    #[serde(default)]
    pub(crate) fields: Value,
    #[serde(default)]
    pub(crate) settings: Value,
    pub(crate) active: Option<bool>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<FormInput>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let slug = input.slug.clone().unwrap_or_else(|| input.title.ascii().slug());

    if slug.is_empty() || Form::query().filter(Form::slug.eq(&slug)).exists().await? {
        invalid!(slug => "Choose a slug no other form uses.");
    }

    let starting = FormSettings {
        notifications: vec![Notification::to(&user.email)],
        ..FormSettings::default()
    };
    let (fields, settings) = definition(&input, Vec::new(), starting)?;

    let form = create!(Form {
        slug,
        title: &input.title,
        description: input.description.clone(),
        fields,
        settings,
        active: input.active.unwrap_or(true),
    })
    .await?;

    content::changed("form", "created", form.id, None).await?;

    Ok((StatusCode::CREATED, Json(json!({ "data": summary(&form).await? }))))
}

pub async fn update(mut form: Form, Valid(input): Valid<FormInput>) -> laravel::Result<Json<Value>> {
    if let Some(slug) = input.slug.clone().filter(|slug| *slug != form.slug) {
        if Form::query().filter(Form::slug.eq(&slug)).exists().await? {
            invalid!(slug => "Choose a slug no other form uses.");
        }
        update!(form { slug }).await?;
    }

    let (fields, settings) = definition(&input, form.fields.0.clone(), form.settings.0.clone())?;
    let active = input.active.unwrap_or(form.active);

    update!(form {
        title: &input.title,
        description: input.description.clone(),
        fields,
        settings,
        active,
    })
    .await?;

    content::changed("form", "updated", form.id, None).await?;

    Ok(Json(json!({ "data": summary(&form).await? })))
}

pub async fn destroy(form: Form) -> laravel::Result<NoContent> {
    let id = form.id;

    for entry in FormEntry::query().filter(FormEntry::form_id.eq(id)).get().await? {
        files::remove(&entry).await?;
    }
    form.delete().await?;

    content::changed("form", "deleted", id, None).await?;

    Ok(NoContent)
}

/// The submitted fields and settings, tidied. Either one left out stays as it was.
fn definition(
    input: &FormInput,
    current_fields: Vec<FormField>,
    current: FormSettings,
) -> laravel::Result<(Vec<FormField>, FormSettings)> {
    let mut fields: Vec<FormField> = match &input.fields {
        Value::Null => current_fields,
        submitted_fields => match submitted(submitted_fields) {
            Ok(fields) => fields,
            Err(error) => invalid!(fields => format!("The fields are not valid: {error}.")),
        },
    };
    let mut settings: FormSettings = match &input.settings {
        Value::Null => current,
        submitted_settings => match submitted(submitted_settings) {
            Ok(settings) => settings,
            Err(error) => invalid!(settings => format!("The settings are not valid: {error}.")),
        },
    };

    let mut errors = FieldErrors::default();
    forms::tidy(&mut fields, &mut settings, &mut errors);
    reject_invalid_fields(errors)?;

    Ok((fields, settings))
}

pub(crate) async fn summary(form: &Form) -> laravel::Result<Value> {
    let entries = FormEntry::query()
        .filter(FormEntry::form_id.eq(form.id))
        .filter(FormEntry::status.eq(FormEntryStatus::Active));
    let total = entries.clone().count().await?;
    let unread = entries.filter(FormEntry::read.eq(false)).count().await?;

    let mut data = serde_json::to_value(form)?;
    data["entries_count"] = json!(total);
    data["unread_count"] = json!(unread);

    Ok(data)
}
