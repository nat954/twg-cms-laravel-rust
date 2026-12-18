use laravel::prelude::*;
use serde_json::{Value, json};

use super::environments::managed;
use crate::cms::environments;

#[laravel::input]
#[validate(authenticated)]
pub struct Push {
    /// Push even though this site changed after the environment last synced.
    /// Those changes are replaced.
    #[serde(default)]
    overwrite: bool,
}

/// Replaces the current site's content with an environment's. This is also
/// how a push an environment asked for is approved.
pub async fn store(Params(slug): Params<String>, Valid(push): Valid<Push>) -> laravel::Result<Json<Value>> {
    let environment = managed(&slug).await?;

    if !push.overwrite && environments::is_behind(&environment).await? {
        return Err(laravel::abort_with(
            409,
            "This site has changed since the environment last synced. Sync the environment again, or push with `overwrite` to replace those changes.",
        ));
    }

    let environment = Box::pin(environments::push(environment)).await?;

    Ok(Json(json!({ "data": environment })))
}
