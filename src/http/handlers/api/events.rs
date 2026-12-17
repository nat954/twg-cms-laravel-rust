use laravel::http::sse::{Event, EventStream};
use laravel::prelude::*;
use tokio::sync::broadcast::error::RecvError;

use crate::cms::live::LiveUpdates;

/// A server-sent event for every content change, so a frontend can revalidate
/// the moment an editor saves.
pub async fn index(updates: Inject<LiveUpdates>) -> EventStream {
    let mut changes = updates.subscribe();

    EventStream::channel(async move |sender| {
        loop {
            match changes.recv().await {
                Ok(change) => sender.send(Event::new("content.changed", Json(change))).await?,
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
