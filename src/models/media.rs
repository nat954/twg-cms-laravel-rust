use std::collections::BTreeMap;

use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[model(table = "media")]
pub struct Media {
    pub id: u64,
    #[default]
    pub disk: String,
    pub path: String,
    pub filename: String,
    pub mime_type: Option<String>,
    #[default]
    pub size: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub alt: Option<String>,
    pub title: Option<String>,
    pub caption: Option<String>,
    pub uploaded_by: Option<u64>,
    /// Smaller copies of an image, keyed by size name.
    #[default]
    pub sizes: Json<BTreeMap<String, MediaSize>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MediaSize {
    pub path: String,
    pub width: u32,
    pub height: u32,
}
