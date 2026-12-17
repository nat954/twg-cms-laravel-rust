//! Publishing entries at a time set in advance.

use laravel::time::Timestamp;

use crate::cms::{content, sites};
use crate::models::{Entry, EntryStatus};

/// Settles what an entry's status and publication time should be stored as.
/// Publishing with a future time schedules the entry instead, and scheduling
/// without a future time publishes it now.
pub fn settle(status: EntryStatus, published_at: Option<Timestamp>) -> (EntryStatus, Option<Timestamp>) {
    let now = laravel::now().timestamp();
    let in_future = published_at.is_some_and(|at| at > now);

    match status {
        EntryStatus::Published | EntryStatus::Scheduled if in_future => (EntryStatus::Scheduled, published_at),
        EntryStatus::Published => (EntryStatus::Published, published_at.or(Some(now))),
        EntryStatus::Scheduled => (EntryStatus::Published, Some(now)),
        other => (other, published_at),
    }
}

pub async fn publish_due_everywhere() -> laravel::Result<()> {
    sites::each(publish_due).await
}

/// Publishes the current site's scheduled entries whose time has come.
pub async fn publish_due() -> laravel::Result<()> {
    let due = Entry::query()
        .filter(Entry::status.eq(EntryStatus::Scheduled))
        .filter(Entry::published_at.le(laravel::now()))
        .get()
        .await?;

    for mut entry in due {
        entry.update().status(EntryStatus::Published).await?;

        content::changed("entry", "published", entry.id, Some(entry.path.clone())).await?;
    }

    Ok(())
}
