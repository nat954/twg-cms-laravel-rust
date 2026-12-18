use laravel::http::sse::EventStream;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Decision {
    #[serde(default)]
    allowed: bool,
}

/// Allows or refuses the deletions the assistant asked about, and streams
/// what it does next.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<Decision>,
) -> laravel::Result<EventStream> {
    let (decision, request) = input.into_parts();
    let conversation = super::own(&request, &user).await?;

    if conversation.pending.is_empty() {
        invalid!(allowed => "Nothing is waiting for approval.");
    }

    super::streaming(
        &request,
        user,
        conversation,
        super::Step::Decided {
            allowed: decision.allowed,
        },
    )
}
