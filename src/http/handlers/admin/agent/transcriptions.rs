use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::cms::agent::providers;
use crate::cms::agent::settings::{AgentSettings, provider};

#[laravel::input]
#[validate(authenticated)]
pub struct Recording {
    #[validate(required, max_kilobytes(25600))]
    audio: UploadedFile,
}

/// Turns a voice recording into text for the person to send.
pub async fn store(Valid(recording): Valid<Recording>) -> laravel::Result<Json<Value>> {
    let settings = AgentSettings::read().await?;
    let id = &settings.transcription_provider;

    let connection = match settings.connection(id) {
        Ok(connection) => connection,
        Err(problem) => invalid!(audio => problem),
    };
    let model = Some(settings.transcription_model.trim())
        .filter(|model| !model.is_empty())
        .or(provider(id).and_then(|provider| provider.transcription_model));
    let Some(model) = model else {
        invalid!(audio => "The chosen provider cannot transcribe speech.");
    };

    match providers::transcribe(&connection, model, &recording.audio).await {
        Ok(text) => Ok(Json(json!({ "data": { "text": text } }))),
        Err(problem) => invalid!(audio => problem),
    }
}
