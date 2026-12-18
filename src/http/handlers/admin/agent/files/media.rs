use laravel::prelude::*;
use serde_json::{Value, json};

use crate::cms::agent::files;
use crate::cms::content::media_json;
use crate::cms::library::{self, Details};
use crate::models::{AgentFile, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Additions {
    /// The ids of the files to add.
    #[validate(max_items(500))]
    files: Option<Vec<u64>>,
    /// Add every file unpacked from this archive instead of naming them.
    archive: Option<String>,
    /// Keep the files afterwards rather than removing them.
    keep: Option<bool>,
}

/// Adds the person's files to the media library. Each file answers for
/// itself, so one that cannot be added does not stop the rest.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(additions): Valid<Additions>,
) -> laravel::Result<Json<Value>> {
    let mut query = AgentFile::query().filter(AgentFile::user_id.eq(user.id));
    query = match (&additions.files, &additions.archive) {
        (Some(ids), _) => query.filter(AgentFile::id.is_in(ids.clone())),
        (None, Some(archive)) => query.filter(AgentFile::archive.eq(archive)),
        (None, None) => laravel::validation::invalid!(files => "Name the files to add, or the archive they came from."),
    };
    let chosen = query.order_by(AgentFile::id.asc()).get().await?;

    let mut added = Vec::new();
    let mut refused = Vec::new();

    for file in chosen {
        let details = Details {
            filename: library::display_name(&file.name),
            alt: None,
            title: None,
            uploaded_by: user.id,
        };

        match library::add(files::contents(&file).await?, details).await? {
            Ok(media) => {
                let shown = media_json(&media).await?;
                added.push(json!({ "file": file.id, "name": file.name, "media_id": media.id, "url": shown["url"] }));

                if additions.keep != Some(true) {
                    files::discard(file).await?;
                }
            }
            Err(reason) => refused.push(json!({ "file": file.id, "name": file.name, "reason": reason })),
        }
    }

    Ok(Json(json!({ "data": { "added": added, "refused": refused } })))
}
