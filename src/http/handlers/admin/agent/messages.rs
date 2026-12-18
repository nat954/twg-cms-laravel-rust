use laravel::http::sse::EventStream;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Message {
    #[validate(required, max_length(20000))]
    text: String,
}

/// Says something to the assistant, and streams what it does about it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<Message>,
) -> laravel::Result<EventStream> {
    let (message, request) = input.into_parts();
    let conversation = super::own(&request, &user).await?;

    super::streaming(&request, user, conversation, super::Step::Said(message.text))
}
