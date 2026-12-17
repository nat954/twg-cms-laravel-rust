use laravel::prelude::*;
use serde_json::{Value, json};

use super::entries::authorize_change;
use crate::cms::{content, revisions};
use crate::models::{Entry, Revision, User};

/// Puts an entry's content back to how a revision recorded it. The restored
/// state becomes the newest revision, so restoring can itself be undone.
pub async fn store(Authenticated(user): Authenticated<User>, revision: Revision) -> laravel::Result<Json<Value>> {
    let mut entry = Entry::find_or_fail(revision.entry_id).await?;
    authorize_change(&user, &entry, "entries.edit_others").await?;

    entry
        .update()
        .title(&revision.title)
        .content(revision.content.clone())
        .excerpt(revision.excerpt.clone())
        .fields(revision.fields.clone())
        .seo(revision.seo.clone())
        .await?;

    revisions::record(&entry, Some(user.id)).await?;

    content::changed("entry", "restored", entry.id, Some(entry.path.clone())).await?;

    Ok(Json(json!({ "data": entry })))
}
