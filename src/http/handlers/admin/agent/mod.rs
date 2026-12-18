//! The assistant: what the dashboard's panel needs, and the sub-resources
//! behind it.

pub mod approvals;
pub mod conversations;
pub mod files;
pub mod messages;
pub mod models;
pub mod settings;
pub mod transcriptions;

use laravel::http::sse::EventStream;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::cms::access;
use crate::cms::agent::assistant::Assistant;
use crate::cms::agent::settings::{AgentSettings, BROWSER_SPEECH, provider};
use crate::cms::sites;
use crate::http::middleware::ManagementApi;
use crate::models::{AgentConversation, User};

/// What the assistant's panel needs to draw itself.
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let settings = AgentSettings::read().await?;

    Ok(Json(json!({
        "data": {
            "ready": settings.problem().is_none(),
            "problem": settings.problem(),
            "provider": provider(&settings.provider).map(|provider| provider.name),
            "model": settings.chat_model().ok(),
            "transcribes": settings.transcription_provider != BROWSER_SPEECH,
            "confirms_deletions": settings.confirm_deletions,
            "can_configure": access::can(&user, "settings.manage").await?,
        }
    })))
}

/// The conversation in the route, when it is the signed-in user's own.
async fn own(request: &Request, user: &User) -> laravel::Result<AgentConversation> {
    let conversation: AgentConversation = request.model("conversation").await?;
    laravel::abort_unless(conversation.user_id == user.id, 404)?;

    Ok(conversation)
}

/// What the person just did in a conversation.
enum Step {
    Said { text: String, files: Vec<String> },
    Decided { allowed: bool },
}

/// Streams the assistant's progress as it works. The work runs as the
/// response is written, after the request's own site scope has ended.
fn streaming(
    request: &Request,
    user: User,
    mut conversation: AgentConversation,
    step: Step,
) -> laravel::Result<EventStream> {
    let api = request.extension::<ManagementApi>().or_abort(500)?.clone();
    let site = sites::here();

    Ok(EventStream::channel(async move |events| {
        sites::resuming(site, async {
            let assistant = Assistant {
                user: &user,
                api: &api,
                events: &events,
            };

            match step {
                Step::Said { text, files } => assistant.hear(&mut conversation, text, files).await,
                Step::Decided { allowed } => assistant.resume(&mut conversation, allowed).await,
            }
        })
        .await?
    })
    .without_end_event())
}
