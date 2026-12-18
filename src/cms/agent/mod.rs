//! AI on the site: the assistant on the dashboard, and the tools it shares
//! with AI clients that connect over MCP.

pub mod assistant;
pub mod files;
pub mod providers;
pub mod settings;
pub mod tools;

use serde_json::Value;

use crate::models::Turn;
use settings::AgentSettings;

/// Asks the site's configured model one question and returns its answer, for
/// features that want a piece of writing rather than a conversation. The
/// inner error is a reason fit to show the person, such as a rejected key.
pub async fn complete(system: &str, prompt: &str) -> laravel::Result<Result<String, String>> {
    let settings = AgentSettings::read().await?;

    let ready = settings
        .connection(&settings.provider)
        .and_then(|connection| Ok((connection, settings.chat_model()?)));
    let (connection, model) = match ready {
        Ok(ready) => ready,
        Err(problem) => return Ok(Err(problem)),
    };

    let turns = [Turn::User {
        text: prompt.to_owned(),
        files: Vec::new(),
    }];

    Ok(providers::chat(&connection, &model, system, &turns, &[])
        .await
        .map(|reply| reply.text))
}

/// Like [`complete`], for a prompt that asks for JSON. Models often wrap JSON
/// in a code fence or a sentence, so the outermost object or list is read.
pub async fn complete_json(system: &str, prompt: &str) -> laravel::Result<Result<Value, String>> {
    Ok(complete(system, prompt).await?.and_then(|text| {
        let start = text.find(['{', '[']);
        let end = text.rfind(['}', ']']);

        start
            .zip(end)
            .filter(|(start, end)| start < end)
            .and_then(|(start, end)| serde_json::from_str(&text[start..=end]).ok())
            .ok_or_else(|| "The model did not answer in the expected format. Try again.".to_owned())
    }))
}
