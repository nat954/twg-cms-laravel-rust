use laravel::prelude::*;
use serde_json::{Value, json};

use super::environments::managed;
use crate::cms::environments;

/// Replaces an environment's content with the current site's.
pub async fn store(Params(slug): Params<String>) -> laravel::Result<Json<Value>> {
    let environment = Box::pin(environments::sync(managed(&slug).await?)).await?;

    Ok(Json(json!({ "data": environment })))
}
