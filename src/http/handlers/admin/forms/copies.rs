use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::summary;
use crate::cms::content;
use crate::models::Form;

/// Duplicates a form with its fields and settings, but none of its entries.
pub async fn store(form: Form) -> laravel::Result<(StatusCode, Json<Value>)> {
    let mut slug = format!("{}-copy", form.slug);
    let mut number = 2;
    while Form::query().filter(Form::slug.eq(&slug)).exists().await? {
        slug = format!("{}-copy-{number}", form.slug);
        number += 1;
    }

    let copy = create!(Form {
        slug,
        title: format!("{} (copy)", form.title),
        description: form.description.clone(),
        fields: form.fields.0.clone(),
        settings: form.settings.0.clone(),
        active: false,
    })
    .await?;

    content::changed("form", "created", copy.id, None).await?;

    Ok((StatusCode::CREATED, Json(json!({ "data": summary(&copy).await? }))))
}
