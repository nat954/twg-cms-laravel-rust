//! Content changes, fanned out to every frontend holding an event stream open.

use laravel::container::singleton;
use serde_json::Value;
use tokio::sync::broadcast::{self, Receiver, Sender};

pub struct LiveUpdates(Sender<Value>);

#[singleton]
async fn live_updates() -> laravel::Result<LiveUpdates> {
    Ok(LiveUpdates(broadcast::channel(256).0))
}

impl LiveUpdates {
    pub fn publish(&self, change: Value) {
        // Sending fails only when nobody is listening.
        let _ = self.0.send(change);
    }

    pub fn subscribe(&self) -> Receiver<Value> {
        self.0.subscribe()
    }
}
