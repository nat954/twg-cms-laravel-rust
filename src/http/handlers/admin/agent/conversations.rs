use laravel::http::NoContent;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{AgentConversation, Turn, User};

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let conversations = AgentConversation::query()
        .filter(AgentConversation::user_id.eq(user.id))
        .latest(AgentConversation::updated_at)
        .limit(50)
        .get()
        .await?;

    Ok(Json(json!({
        "data": conversations.iter().map(|conversation| json!({
            "id": conversation.id,
            "title": conversation.title,
            "updated_at": conversation.updated_at,
        })).collect::<Vec<_>>(),
    })))
}

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<(StatusCode, Json<Value>)> {
    let conversation = create!(AgentConversation {
        user_id: user.id,
        title: "New conversation",
    })
    .await?;

    Ok((StatusCode::CREATED, Json(json!({ "data": shown(&conversation) }))))
}

pub async fn show(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Json<Value>> {
    let conversation = super::own(&request, &user).await?;

    Ok(Json(json!({ "data": shown(&conversation) })))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<NoContent> {
    super::own(&request, &user).await?.delete().await?;

    Ok(NoContent)
}

/// A conversation without what only its provider reads back.
fn shown(conversation: &AgentConversation) -> Value {
    let messages: Vec<Value> = conversation
        .messages
        .iter()
        .map(|turn| match turn {
            Turn::User { text, files } => json!({ "role": "user", "text": text, "files": files }),
            Turn::Assistant { text, calls, .. } => json!({ "role": "assistant", "text": text, "calls": calls }),
            Turn::Tool { results } => json!({
                "role": "tool",
                "results": results.iter().map(|result| json!({
                    "call_id": result.call_id,
                    "name": result.name,
                    "failed": result.failed,
                })).collect::<Vec<_>>(),
            }),
        })
        .collect();

    json!({
        "id": conversation.id,
        "title": conversation.title,
        "messages": messages,
        "pending": *conversation.pending,
        "updated_at": conversation.updated_at,
    })
}
