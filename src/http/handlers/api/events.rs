use laravel::http::sse::{Event, EventStream};
use laravel::prelude::*;
use tokio::sync::broadcast::error::RecvError;

use crate::cms::live::LiveUpdates;
use crate::cms::sites;

/// A server-sent event for every content change, so a frontend can revalidate
/// the moment an editor saves.
pub async fn index(updates: Inject<LiveUpdates>) -> EventStream {
    let mut changes = updates.subscribe();
    let site = sites::current();

    EventStream::channel(async move |sender| {
        loop {
            match changes.recv().await {
                Ok((changed_on, change)) if changed_on == site => {
                    sender.send(Event::new("content.changed", Json(change))).await?
                }
                Ok(_) => {}
                // A listener that fell behind missed changes, so it should refetch everything.
                Err(RecvError::Lagged(_)) => {
                    sender
                        .send(Event::new(
                            "content.changed",
                            Json(serde_json::json!({ "kind": "all" })),
                        ))
                        .await?
                }
                Err(RecvError::Closed) => break,
            }
        }

        Ok(())
    })
}
