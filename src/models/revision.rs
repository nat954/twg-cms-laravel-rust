use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

/// An entry's content as it stood after one save.
#[model]
pub struct Revision {
    pub id: u64,
    pub entry_id: u64,
    pub author_id: Option<u64>,
    pub title: String,
    pub content: Option<String>,
    pub excerpt: Option<String>,
    #[default]
    pub fields: Value,
    #[default]
    pub seo: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
