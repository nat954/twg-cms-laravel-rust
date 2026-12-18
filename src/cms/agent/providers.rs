//! Talking to AI providers. Three APIs cover every vendor: Anthropic's,
//! Ollama's, and the chat completions API that OpenAI defined and the others
//! serve too. A conversation is kept in a neutral shape and translated on the
//! way out and back.

use laravel::http::UploadedFile;
use laravel::http::client::{self, PendingRequest, Response};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::settings::{Connection, Wire};
use super::tools::Tool;
use crate::models::{ToolCall, Turn, said};

const ANTHROPIC_VERSION: &str = "2026-10-21";
const MOST_OUTPUT_TOKENS: u32 = 16_000;

/// A model working through tool calls can take minutes to answer, a local one especially.
const PATIENCE_SECONDS: i64 = 600;

/// A failure worth showing to the person, such as a rejected key.
pub type Answer<T> = Result<T, String>;

pub struct Reply {
    pub text: String,
    pub calls: Vec<ToolCall>,
    pub native: Value,
}

pub async fn chat(
    connection: &Connection,
    model: &str,
    system: &str,
    turns: &[Turn],
    tools: &[&Tool],
) -> Answer<Reply> {
    match connection.provider.wire {
        Wire::Anthropic => anthropic(connection, model, system, turns, tools).await,
        Wire::OpenAi => open_ai(connection, model, system, turns, tools).await,
        Wire::Ollama => ollama(connection, model, system, turns, tools).await,
    }
}

/// The models the provider offers, for the settings screen to suggest.
pub async fn models(connection: &Connection) -> Answer<Vec<String>> {
    let (path, list, name) = match connection.provider.wire {
        Wire::Anthropic => ("/v1/models?limit=1000", "data", "id"),
        Wire::OpenAi => ("/models", "data", "id"),
        Wire::Ollama => ("/api/tags", "models", "name"),
    };

    let listed = sent(
        connection,
        authorized(connection, client::get(address(connection, path))).timeout(30.seconds()),
    )
    .await?;

    let mut models: Vec<String> = listed[list]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|model| model[name].as_str())
        // Gemini lists its models as `models/gemini-...`.
        .map(|id| id.trim_start_matches("models/").to_owned())
        .collect();
    models.sort();

    Ok(models)
}

/// Turns a recording into text with the provider's speech model.
pub async fn transcribe(connection: &Connection, model: &str, recording: &UploadedFile) -> Answer<String> {
    let request = client::post(address(connection, "/audio/transcriptions"))
        .attach("file", recording)
        .form([("model", model)])
        .timeout(120.seconds());

    let transcript = sent(connection, authorized(connection, request)).await?;

    transcript["text"]
        .as_str()
        .map(|text| text.trim().to_owned())
        .ok_or_else(|| format!("{} sent no transcript.", connection.provider.name))
}

async fn anthropic(
    connection: &Connection,
    model: &str,
    system: &str,
    turns: &[Turn],
    tools: &[&Tool],
) -> Answer<Reply> {
    let messages: Vec<Value> = turns
        .iter()
        .map(|turn| match turn {
            Turn::User { text, files } => json!({ "role": "user", "content": said(text, files) }),
            Turn::Assistant {
                provider, native, ..
            } if provider == connection.provider.id && native.is_array() => {
                json!({ "role": "assistant", "content": native })
            }
            Turn::Assistant { text, calls, .. } => {
                let mut blocks = Vec::new();

                if !text.is_empty() || calls.is_empty() {
                    blocks.push(json!({ "type": "text", "text": spoken(text) }));
                }
                blocks.extend(calls.iter().map(
                    |call| json!({ "type": "tool_use", "id": call.id, "name": call.name, "input": arguments(&call.input) }),
                ));

                json!({ "role": "assistant", "content": blocks })
            }
            Turn::Tool { results } => json!({
                "role": "user",
                "content": results.iter().map(|result| json!({
                    "type": "tool_result",
                    "tool_use_id": result.call_id,
                    "content": result.content,
                    "is_error": result.failed,
                })).collect::<Vec<_>>(),
            }),
        })
        .collect();

    let mut body = json!({
        "model": model,
        "max_tokens": MOST_OUTPUT_TOKENS,
        "cache_control": { "type": "ephemeral" },
        "system": system,
        "messages": messages,
    });
    if !tools.is_empty() {
        body["tools"] = tools
            .iter()
            .map(|tool| json!({ "name": tool.name, "description": tool.description, "input_schema": tool.input_schema() }))
            .collect();
    }

    let request = client::post(address(connection, "/v1/messages")).json(body);
    let answered = sent(
        connection,
        authorized(connection, request).timeout(PATIENCE_SECONDS.seconds()),
    )
    .await?;

    let blocks = answered["content"].as_array().cloned().unwrap_or_default();
    let mut text: String = blocks
        .iter()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    let mut calls: Vec<ToolCall> = blocks
        .iter()
        .filter(|block| block["type"] == "tool_use")
        .map(|block| ToolCall {
            id: block["id"].as_str().unwrap_or_default().to_owned(),
            name: block["name"].as_str().unwrap_or_default().to_owned(),
            input: block["input"].clone(),
        })
        .collect();

    match answered["stop_reason"].as_str() {
        Some("refusal") => {
            return Err(match answered["stop_details"]["explanation"].as_str() {
                Some(explanation) => format!("Claude declined this request. {explanation}"),
                None => "Claude declined this request.".to_owned(),
            });
        }
        // A reply cut off mid-thought may hold half a tool call, which must not run.
        Some("max_tokens") => {
            calls.clear();
            text.push_str("\n\n(The reply was cut short because it grew too long. Ask for the work in smaller steps.)");

            return Ok(Reply {
                text: text.trim().to_owned(),
                calls,
                native: Value::Null,
            });
        }
        _ => {}
    }

    Ok(Reply {
        text,
        calls,
        native: Value::Array(blocks),
    })
}

async fn open_ai(connection: &Connection, model: &str, system: &str, turns: &[Turn], tools: &[&Tool]) -> Answer<Reply> {
    let mut messages = vec![json!({ "role": "system", "content": system })];

    for turn in turns {
        match turn {
            Turn::User { text, files } => messages.push(json!({ "role": "user", "content": said(text, files) })),
            Turn::Assistant { provider, native, .. } if provider == connection.provider.id && native.is_object() => {
                messages.push(native.clone())
            }
            Turn::Assistant { text, calls, .. } => {
                let mut message = json!({ "role": "assistant", "content": text });

                if !calls.is_empty() {
                    message["tool_calls"] = calls
                        .iter()
                        .map(|call| {
                            json!({
                                "id": call.id,
                                "type": "function",
                                "function": { "name": call.name, "arguments": arguments(&call.input).to_string() },
                            })
                        })
                        .collect();
                }

                messages.push(message);
            }
            Turn::Tool { results } => messages.extend(
                results
                    .iter()
                    .map(|result| json!({ "role": "tool", "tool_call_id": result.call_id, "content": result.content })),
            ),
        }
    }

    let mut body = json!({ "model": model, "messages": messages });
    if !tools.is_empty() {
        body["tools"] = functions(tools).into();
    }

    let request = client::post(address(connection, "/chat/completions")).json(body);
    let answered = sent(
        connection,
        authorized(connection, request).timeout(PATIENCE_SECONDS.seconds()),
    )
    .await?;

    let message = &answered["choices"][0]["message"];
    let native_calls = message["tool_calls"].as_array().cloned().unwrap_or_default();

    let calls: Vec<ToolCall> = native_calls
        .iter()
        .map(|call| ToolCall {
            id: call["id"]
                .as_str()
                .filter(|id| !id.is_empty())
                .map_or_else(call_id, str::to_owned),
            name: call["function"]["name"].as_str().unwrap_or_default().to_owned(),
            input: call["function"]["arguments"]
                .as_str()
                .and_then(|text| serde_json::from_str(text).ok())
                .unwrap_or_else(|| json!({})),
        })
        .collect();

    // Sent back as it came, because some vendors hang what they need to carry on from their tool calls.
    let mut native = json!({ "role": "assistant", "content": message["content"] });
    if !native_calls.is_empty() {
        native["tool_calls"] = native_calls
            .iter()
            .zip(&calls)
            .map(|(native, call)| {
                let mut native = native.clone();
                native["id"] = json!(call.id);
                native
            })
            .collect();
    }

    Ok(Reply {
        text: message["content"].as_str().unwrap_or_default().trim().to_owned(),
        calls,
        native,
    })
}

async fn ollama(connection: &Connection, model: &str, system: &str, turns: &[Turn], tools: &[&Tool]) -> Answer<Reply> {
    let mut messages = vec![json!({ "role": "system", "content": system })];

    for turn in turns {
        match turn {
            Turn::User { text, files } => messages.push(json!({ "role": "user", "content": said(text, files) })),
            Turn::Assistant { text, calls, .. } => {
                let mut message = json!({ "role": "assistant", "content": text });

                if !calls.is_empty() {
                    message["tool_calls"] = calls
                        .iter()
                        .map(|call| json!({ "function": { "name": call.name, "arguments": arguments(&call.input) } }))
                        .collect();
                }

                messages.push(message);
            }
            Turn::Tool { results } => messages.extend(
                results
                    .iter()
                    .map(|result| json!({ "role": "tool", "tool_name": result.name, "content": result.content })),
            ),
        }
    }

    let mut body = json!({ "model": model, "messages": messages, "stream": false });
    if !tools.is_empty() {
        body["tools"] = functions(tools).into();
    }

    let request = client::post(address(connection, "/api/chat")).json(body);
    let answered = sent(
        connection,
        authorized(connection, request).timeout(PATIENCE_SECONDS.seconds()),
    )
    .await?;

    let message = &answered["message"];
    let calls = message["tool_calls"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|call| ToolCall {
            id: call_id(),
            name: call["function"]["name"].as_str().unwrap_or_default().to_owned(),
            input: match &call["function"]["arguments"] {
                Value::String(text) => serde_json::from_str(text).unwrap_or_else(|_| json!({})),
                other => other.clone(),
            },
        })
        .collect();

    Ok(Reply {
        text: message["content"].as_str().unwrap_or_default().trim().to_owned(),
        calls,
        native: Value::Null,
    })
}

fn functions(tools: &[&Tool]) -> Vec<Value> {
    tools
        .iter()
        .map(|tool| {
            json!({
                "type": "function",
                "function": {
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": tool.input_schema(),
                },
            })
        })
        .collect()
}

fn address(connection: &Connection, path: &str) -> String {
    format!("{}{path}", connection.base_url)
}

fn authorized(connection: &Connection, request: PendingRequest) -> PendingRequest {
    match connection.provider.wire {
        Wire::Anthropic => request
            .header("x-api-key", &connection.api_key)
            .header("anthropic-version", ANTHROPIC_VERSION),
        _ if connection.api_key.is_empty() => request,
        _ => request.token(&connection.api_key),
    }
}

async fn sent(connection: &Connection, request: PendingRequest) -> Answer<Value> {
    let name = connection.provider.name;

    let response: Response = request.accept_json().await.map_err(|error| {
        tracing::warn!(provider = connection.provider.id, %error, "an AI provider could not be reached");

        format!(
            "{name} could not be reached at {}. Check the address and that the service is running.",
            connection.base_url
        )
    })?;

    let body: Value = response.json().unwrap_or(Value::Null);

    if response.failed() {
        let reason = [&body["error"]["message"], &body["error"], &body["message"]]
            .into_iter()
            .find_map(Value::as_str)
            .map_or_else(|| response.text().chars().take(300).collect(), str::to_owned);

        return Err(format!("{name} answered {}: {reason}", response.status().as_u16()));
    }

    Ok(body)
}

/// Models sometimes send no arguments at all where an empty object is meant.
fn arguments(input: &Value) -> Value {
    if input.is_object() { input.clone() } else { json!({}) }
}

/// Anthropic refuses an empty text block.
fn spoken(text: &str) -> &str {
    if text.is_empty() { "(no reply)" } else { text }
}

fn call_id() -> String {
    format!("call_{}", laravel::str::random(16))
}
