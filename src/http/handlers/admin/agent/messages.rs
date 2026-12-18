use laravel::http::sse::EventStream;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::cms::agent::files;
use crate::models::{AgentFile, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Message {
    #[validate(required, max_length(20000))]
    text: String,
    /// The ids of files handed over with the message.
    #[validate(max_items(50))]
    files: Option<Vec<u64>>,
    /// The names of zip archives handed over with it, already unpacked.
    #[validate(max_items(10))]
    archives: Option<Vec<String>>,
}

/// Says something to the assistant, and streams what it does about it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<Message>,
) -> laravel::Result<EventStream> {
    let (message, request) = input.into_parts();
    let conversation = super::own(&request, &user).await?;
    let files = handed_over(&user, &message).await?;

    super::streaming(
        &request,
        user,
        conversation,
        super::Step::Said {
            text: message.text,
            files,
        },
    )
}

/// A line for each file and archive that came with the message, telling the
/// model what it is and how to reach it.
async fn handed_over(user: &User, message: &Message) -> laravel::Result<Vec<String>> {
    let mut lines = Vec::new();

    if let Some(ids) = message.files.clone().filter(|ids| !ids.is_empty()) {
        let found = AgentFile::query()
            .filter(AgentFile::user_id.eq(user.id))
            .filter(AgentFile::id.is_in(ids))
            .order_by(AgentFile::id.asc())
            .get()
            .await?;

        for file in &found {
            lines.push(format!(
                "{} (file {}, {}, {})",
                file.name,
                file.id,
                file.mime_type.as_deref().unwrap_or("unknown type"),
                files::readable_size(file.size),
            ));
        }
    }

    for archive in message.archives.iter().flatten() {
        let count = AgentFile::query()
            .filter(AgentFile::user_id.eq(user.id))
            .filter(AgentFile::archive.eq(archive))
            .count()
            .await?;

        if count > 0 {
            lines.push(format!("{archive} (zip archive, unpacked into {count} files)"));
        }
    }

    Ok(lines)
}
