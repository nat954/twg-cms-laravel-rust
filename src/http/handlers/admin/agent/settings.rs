use std::collections::BTreeMap;

use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::cms::agent::settings::{AgentSettings, BROWSER_SPEECH, PROVIDERS, provider};

pub async fn show() -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "data": shown(&AgentSettings::read().await?) })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct SettingsInput {
    settings: Value,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Submitted {
    provider: String,
    model: String,
    confirm_deletions: Option<bool>,
    instructions: String,
    transcription_provider: String,
    transcription_model: String,
    connections: BTreeMap<String, SubmittedConnection>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SubmittedConnection {
    base_url: String,
    /// A new key. Left out, the saved key stays.
    api_key: Option<String>,
    forget_key: bool,
}

pub async fn update(Valid(input): Valid<SettingsInput>) -> laravel::Result<Json<Value>> {
    let Ok(submitted) = super::super::submitted::<Submitted>(&input.settings) else {
        invalid!(settings => "The settings are not in the expected shape.");
    };

    if !submitted.provider.is_empty() && provider(&submitted.provider).is_none() {
        invalid!("settings.provider" => "Choose one of the listed providers.");
    }
    let transcribes = submitted.transcription_provider.is_empty()
        || submitted.transcription_provider == BROWSER_SPEECH
        || provider(&submitted.transcription_provider).is_some_and(|provider| provider.transcription_model.is_some());
    if !transcribes {
        invalid!("settings.transcription_provider" => "This provider cannot transcribe speech.");
    }

    let mut settings = AgentSettings::read().await?;

    for (id, connection) in &submitted.connections {
        if provider(id).is_none() {
            continue;
        }

        let base_url = connection.base_url.trim();
        if !base_url.is_empty() && !base_url.starts_with("http://") && !base_url.starts_with("https://") {
            invalid!(format!("settings.connections.{id}.base_url") => "The address must start with http:// or https://.");
        }
        settings.connections.entry(id.clone()).or_default().base_url = base_url.to_owned();

        match &connection.api_key {
            Some(key) if !key.trim().is_empty() => settings.store_key(id, key.trim())?,
            _ if connection.forget_key => settings.store_key(id, "")?,
            _ => {}
        }
    }

    settings.provider = submitted.provider;
    settings.model = submitted.model.trim().to_owned();
    settings.confirm_deletions = submitted.confirm_deletions.unwrap_or(true);
    settings.instructions = submitted.instructions;
    settings.transcription_provider = Some(submitted.transcription_provider)
        .filter(|provider| !provider.is_empty())
        .unwrap_or_else(|| BROWSER_SPEECH.to_owned());
    settings.transcription_model = submitted.transcription_model.trim().to_owned();

    settings.write().await?;

    Ok(Json(json!({ "data": shown(&settings) })))
}

/// The settings without their keys, and the providers there are to choose from.
fn shown(settings: &AgentSettings) -> Value {
    let providers: Vec<Value> = PROVIDERS
        .iter()
        .map(|provider| {
            json!({
                "id": provider.id,
                "name": provider.name,
                "needs_key": provider.needs_key,
                "default_base_url": provider.base_url,
                "default_model": provider.default_model,
                "transcription_model": provider.transcription_model,
                "has_key": settings.has_key(provider.id),
                "base_url": settings.connections.get(provider.id).map_or("", |stored| stored.base_url.as_str()),
            })
        })
        .collect();

    json!({
        "provider": settings.provider,
        "model": settings.model,
        "confirm_deletions": settings.confirm_deletions,
        "instructions": settings.instructions,
        "transcription_provider": settings.transcription_provider,
        "transcription_model": settings.transcription_model,
        "providers": providers,
        "problem": settings.problem(),
    })
}
