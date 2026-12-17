//! A history of each entry's content, one revision per save that changed it.

use laravel::model::create;

use crate::models::{Entry, Revision};

const KEPT_PER_ENTRY: u64 = 30;

/// Whether two versions of an entry differ in anything a revision records.
pub fn differs(before: &Entry, after: &Entry) -> bool {
    before.title != after.title
        || before.content != after.content
        || before.excerpt != after.excerpt
        || before.fields != after.fields
        || before.seo != after.seo
}

/// Records the entry as it stands now, and drops the oldest revisions beyond the limit.
pub async fn record(entry: &Entry, author_id: Option<u64>) -> laravel::Result<Revision> {
    let revision = create!(Revision {
        entry_id: entry.id,
        author_id,
        title: &entry.title,
        content: entry.content.clone(),
        excerpt: entry.excerpt.clone(),
        fields: entry.fields.clone(),
        seo: entry.seo.clone(),
    })
    .await?;

    let oldest_kept = Revision::query()
        .filter(Revision::entry_id.eq(entry.id))
        .order_by(Revision::id.desc())
        .offset(KEPT_PER_ENTRY - 1)
        .first()
        .await?;

    if let Some(oldest_kept) = oldest_kept {
        Revision::query()
            .filter(Revision::entry_id.eq(entry.id))
            .filter(Revision::id.lt(oldest_kept.id))
            .delete()
            .await?;
    }

    Ok(revision)
}
