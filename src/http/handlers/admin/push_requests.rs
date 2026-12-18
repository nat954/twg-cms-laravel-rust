//! Asking for an environment's edits to go live. Someone who manages
//! environments on the site it copies approves by pushing, or declines.

use laravel::http::NoContent;
use laravel::prelude::*;

use super::environments::managed;
use crate::cms::{environments, sites};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct PushRequest {
    #[validate(max_length(1000))]
    note: Option<String>,
}

/// Asks for the current environment to be pushed.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(request): Valid<PushRequest>,
) -> laravel::Result<NoContent> {
    environments::request_push(&user, request.note.clone()).await?;

    Ok(NoContent)
}

/// Withdraws the current environment's request.
pub async fn withdraw() -> laravel::Result<NoContent> {
    let environment = environments::find(&sites::current()).await?.or_abort(404)?;

    environments::dismiss_push_request(environment).await?;

    Ok(NoContent)
}

/// Declines an environment's request, from the site it copies.
pub async fn destroy(Params(slug): Params<String>) -> laravel::Result<NoContent> {
    environments::dismiss_push_request(managed(&slug).await?).await?;

    Ok(NoContent)
}
