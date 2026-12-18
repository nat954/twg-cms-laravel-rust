pub mod submissions;
pub mod validations;

use std::collections::HashMap;

use laravel::http::UploadedFile;
use laravel::http::middleware::LimitUploads;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::cms::forms;
use crate::models::Form;

/// The most a submission may upload, across all its files.
pub fn upload_limit() -> LimitUploads {
    LimitUploads::megabytes(50)
}

/// A form's definition, for a frontend to draw it. Forms are found by slug or ID.
pub async fn show(Params(form): Params<String>) -> laravel::Result<Json<Value>> {
    let form = find(&form).await?;
    let entries = forms::entries_of(&form).await?;

    Ok(Json(json!({ "data": forms::definition(&form, entries)? })))
}

/// What a visitor sends. Field values go under `fields`, and uploads under `files[name][]`.
#[laravel::input]
#[validate(anyone)]
pub struct Submission {
    #[serde(default)]
    pub(crate) fields: Value,
    #[serde(default)]
    pub(crate) files: HashMap<String, Vec<UploadedFile>>,
    /// The trap field, named by `forms::spam::HONEYPOT`. People leave it empty.
    pub(crate) website_url: Option<String>,
    /// The token the form's definition came with.
    pub(crate) token: Option<String>,
    pub(crate) captcha_token: Option<String>,
    #[validate(max_length(2048))]
    pub(crate) source_url: Option<String>,
    /// The page to check, counting from 1, when a multi-page form moves on.
    pub(crate) page: Option<usize>,
}

pub(crate) async fn find(key: &str) -> laravel::Result<Form> {
    let by_id = key.parse::<u64>().ok();
    let form = Form::query()
        .filter(Form::slug.eq(key) | Form::id.eq(by_id.unwrap_or_default()))
        .first()
        .await?
        .filter(|form| form.active)
        .or_abort(404)?;

    Ok(form)
}

/// Reports a submission's problems under `fields.{name}`, as the frontend sent them.
pub(crate) fn rejected(errors: Vec<(String, String)>) -> laravel::Result<()> {
    if errors.is_empty() {
        return Ok(());
    }

    let mut invalid = InvalidInput::new();
    for (path, message) in errors {
        invalid.add(format!("fields.{path}"), message);
    }

    Err(invalid.into())
}
