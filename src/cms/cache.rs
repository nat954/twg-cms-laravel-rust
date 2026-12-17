//! The response cache for the content API. Bodies are kept as serialized
//! bytes in this process, so a cached read costs a hash lookup and no
//! database queries. Any write to content empties it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use bytes::Bytes;
use laravel::container::singleton;
use laravel::prelude::*;

use crate::cms::sites;
use serde_json::Value;
use sha2::{Digest, Sha256};

const MAX_ENTRIES: usize = 20_000;

pub struct CachedBody {
    pub body: Bytes,
    pub etag: String,
}

#[derive(Default)]
pub struct ContentCache {
    bodies: RwLock<HashMap<String, Arc<CachedBody>>>,
    hits: AtomicU64,
    misses: AtomicU64,
}

#[singleton]
async fn content_cache() -> laravel::Result<ContentCache> {
    Ok(ContentCache::default())
}

impl ContentCache {
    pub fn get(&self, key: &str) -> Option<Arc<CachedBody>> {
        let cached = self.bodies.read().expect("cache lock").get(key).cloned();

        let counter = if cached.is_some() { &self.hits } else { &self.misses };
        counter.fetch_add(1, Ordering::Relaxed);

        cached
    }

    pub fn put(&self, key: String, body: Vec<u8>) -> Arc<CachedBody> {
        let cached = Arc::new(CachedBody {
            etag: etag_of(&body),
            body: Bytes::from(body),
        });

        let mut bodies = self.bodies.write().expect("cache lock");

        // Query strings make the key space unbounded, so the cache starts over when full.
        if bodies.len() >= MAX_ENTRIES {
            bodies.clear();
        }

        bodies.insert(key, cached.clone());

        cached
    }

    /// Forgets the current site's responses.
    pub fn flush(&self) {
        let ours = site_key("");

        self.bodies
            .write()
            .expect("cache lock")
            .retain(|key, _| !key.starts_with(&ours));
    }

    pub fn stats(&self) -> Value {
        serde_json::json!({
            "entries": self.bodies.read().expect("cache lock").len(),
            "hits": self.hits.load(Ordering::Relaxed),
            "misses": self.misses.load(Ordering::Relaxed),
        })
    }
}

/// Each site's responses are kept under its own prefix.
fn site_key(key: &str) -> String {
    format!("{}\u{1f}{key}", sites::current())
}

fn etag_of(body: &[u8]) -> String {
    format!("\"{}\"", &hex::encode(Sha256::digest(body))[..24])
}

/// Serves `key` from the cache, or builds, stores, and serves it. A request
/// that already holds the current body gets a `304`. Pass `None` as the key
/// for responses that must not be shared, such as previews of drafts.
pub async fn respond(
    request: &Request,
    key: Option<String>,
    build: impl Future<Output = laravel::Result<Value>>,
) -> laravel::Result<Response> {
    let Some(key) = key else {
        return Ok(Json(build.await?).with_header("cache-control", "private, no-store"));
    };

    let cache = laravel::resolve::<ContentCache>().await?;
    let key = site_key(&key);

    let (cached, state) = match cache.get(&key) {
        Some(cached) => (cached, "hit"),
        None => (cache.put(key, serde_json::to_vec(&build.await?)?), "miss"),
    };

    if request
        .header("if-none-match")
        .is_some_and(|sent| sent.split(',').any(|tag| tag.trim() == cached.etag))
    {
        return Ok(StatusCode::NOT_MODIFIED
            .with_header("etag", &cached.etag)
            .with_header("cache-control", "no-cache")
            .with_header("x-cms-cache", state));
    }

    Ok(cached.body.clone().with_headers([
        ("content-type", "application/json"),
        ("etag", cached.etag.as_str()),
        ("cache-control", "no-cache"),
        ("x-cms-cache", state),
    ]))
}
