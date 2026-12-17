//! Content changes, fanned out to every frontend holding an event stream open.

use laravel::container::singleton;
use serde_json::Value;
use tokio::sync::broadcast::{self, Receiver, Sender};

use crate::cms::sites;

/// A change and the site it happened on.
pub type Change = (String, Value);

pub struct LiveUpdates(Sender<Change>);

#[singleton]
async fn live_updates() -> laravel::Result<LiveUpdates> {
    Ok(LiveUpdates(broadcast::channel(256).0))
}

impl LiveUpdates {
    pub fn publish(&self, change: Value) {
        // Sending fails only when nobody is listening.
        let _ = self.0.send((sites::current(), change));
    }

    pub fn subscribe(&self) -> Receiver<Change> {
        self.0.subscribe()
    }
}
