use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use super::{Submission, find, rejected};
use crate::cms::forms::submissions;

/// Checks one page of a multi-page form, or the whole form, without keeping anything.
pub async fn store(Params(form): Params<String>, submission: ValidRequest<Submission>) -> laravel::Result<Json<Value>> {
    let form = find(&form).await?;
    let checked = submissions::check(&form.fields, &submission.fields, &submission.files, submission.page);

    rejected(checked.errors)?;

    Ok(Json(json!({ "data": { "valid": true } })))
}
