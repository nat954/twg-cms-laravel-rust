use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::Value;

use crate::cms::agent::files;
use crate::http::handlers::admin::agent::files::listed;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Upload {
    #[validate(required)]
    file: UploadedFile,
}

/// Takes a file from an AI tool connected over MCP, which cannot put one
/// inside a tool call. The tools then find it among the user's files.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<Upload>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let (upload, request) = input.into_parts();
    super::admit(&request, &user).await?;

    match files::stage(&user, &upload.file).await? {
        Ok(staged) => Ok((StatusCode::CREATED, Json(listed(&staged)))),
        Err(problem) => invalid!(file => problem),
    }
}
