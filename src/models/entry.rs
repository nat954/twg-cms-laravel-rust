use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EntryStatus {
    Draft,
    Pending,
    /// Becomes `Published` once `published_at` arrives.
    Scheduled,
    Published,
    Private,
    Trash,
}

#[model(table = "entries")]
pub struct Entry {
    pub id: u64,
    pub post_type: String,
    pub parent_id: Option<u64>,
    pub author_id: Option<u64>,
    pub title: String,
    pub slug: String,
    pub path: String,
    #[default]
    pub status: EntryStatus,
    pub content: Option<String>,
    pub excerpt: Option<String>,
    pub featured_media_id: Option<u64>,
    pub template: Option<String>,
    #[default]
    pub menu_order: i32,
    #[default]
    pub fields: Value,
    #[default]
    pub seo: Value,
    pub published_at: Option<Timestamp>,
    /// Empty means the site's default language.
    pub language: Option<String>,
    /// Shared by the entries that are translations of one another.
    pub translation_group: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Entry {
    /// Whether anonymous visitors may read the entry right now.
    pub fn is_live(&self) -> bool {
        self.status == EntryStatus::Published
            && self
                .published_at
                .is_none_or(|published_at| published_at <= laravel::now().timestamp())
    }
}
