use std::collections::HashMap;

use laravel::prelude::*;
use serde_json::{Value, json};

use super::entries::authorize_change;
use crate::models::{Entry, Revision, User};

/// An entry's saved versions, newest first.
pub async fn index(Authenticated(user): Authenticated<User>, entry: Entry) -> laravel::Result<Json<Value>> {
    authorize_change(&user, &entry, "entries.edit_others").await?;

    let revisions = Revision::query()
        .filter(Revision::entry_id.eq(entry.id))
        .order_by(Revision::id.desc())
        .get()
        .await?;

    let authors: HashMap<u64, String> = User::find_many(
        revisions
            .iter()
            .filter_map(|revision| revision.author_id)
            .collect::<Vec<_>>(),
    )
    .await?
    .into_iter()
    .map(|author| (author.id, author.name))
    .collect();

    let rows: Vec<Value> = revisions
        .iter()
        .map(|revision| {
            json!({
                "id": revision.id,
                "title": revision.title,
                "author": revision.author_id.and_then(|id| authors.get(&id)),
                "created_at": revision.created_at,
            })
        })
        .collect();

    Ok(Json(json!({ "data": rows })))
}

pub async fn show(Authenticated(user): Authenticated<User>, revision: Revision) -> laravel::Result<Json<Value>> {
    let entry = Entry::find_or_fail(revision.entry_id).await?;
    authorize_change(&user, &entry, "entries.edit_others").await?;

    Ok(Json(json!({ "data": revision })))
}
