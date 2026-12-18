use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::cms::access::{self, AccessCache};
use crate::models::{ApiToken, TokenKind, User};

const ABILITIES: &[&str] = &["content:read", "content:preview", "admin", "mcp", "*"];

#[laravel::query]
pub struct TokenFilters {
    /// Lists every user's tokens, for those who may manage them.
    #[default]
    all: bool,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<TokenFilters>,
) -> laravel::Result<Json<Value>> {
    let mut query = ApiToken::query();

    if !(filters.all && access::can(&user, "tokens.manage").await?) {
        query = query.filter(ApiToken::user_id.eq(user.id));
    }

    let tokens = query.latest(ApiToken::created_at).limit(500).get().await?;

    Ok(Json(json!({ "data": tokens, "abilities": ABILITIES })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewToken {
    #[validate(required, max_length(255))]
    name: String,
    #[serde(default)]
    abilities: Vec<String>,
    #[validate(min_value(1), max_value(3650))]
    expires_in_days: Option<i64>,
}

/// Creates an API key that acts as the signed-in user, limited to its
/// abilities. The key's plain text is in this response and nowhere else.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewToken>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    if input.abilities.is_empty()
        || input
            .abilities
            .iter()
            .any(|ability| !ABILITIES.contains(&ability.as_str()))
    {
        invalid!(abilities => "Choose at least one of: content:read, content:preview, admin, mcp, *.");
    }

    let expires_at: Option<Timestamp> = input
        .expires_in_days
        .map(|days| (laravel::now() + days.days()).timestamp());
    let issued = access::issue_token(&user, &input.name, TokenKind::Key, input.abilities.clone(), expires_at).await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({ "data": issued.token, "token": issued.plain })),
    ))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<NoContent> {
    let token = ApiToken::find_or_fail(id).await?;

    if token.user_id != user.id {
        access::authorize(&user, "tokens.manage").await?;
    }

    token.delete().await?;

    laravel::resolve::<AccessCache>().await?.forget_tokens();

    Ok(NoContent)
}
