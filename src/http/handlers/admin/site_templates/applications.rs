//! Applying a template to the current site.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::cms::templates;
use crate::models::User;

/// Adds everything the template holds that the site does not have yet.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(template): Params<String>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let template = templates::find(&template).or_abort(404)?;
    let applied = templates::apply(template, user.id).await?;

    Ok((StatusCode::CREATED, Json(json!({ "data": applied }))))
}
