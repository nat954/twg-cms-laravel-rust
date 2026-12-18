use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::cms::agent::providers;
use crate::cms::agent::settings::AgentSettings;

#[laravel::query]
pub struct Chosen {
    provider: String,
}

/// The models a provider offers, asked of the provider with its saved key.
pub async fn index(Query(chosen): Query<Chosen>) -> laravel::Result<Json<Value>> {
    let settings = AgentSettings::read().await?;

    let connection = match settings.connection(&chosen.provider) {
        Ok(connection) => connection,
        Err(problem) => invalid!(provider => problem),
    };

    match providers::models(&connection).await {
        Ok(models) => Ok(Json(json!({ "data": models }))),
        Err(problem) => invalid!(provider => problem),
    }
}
