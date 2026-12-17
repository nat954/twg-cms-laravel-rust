use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[model(route_key = "slug")]
pub struct Menu {
    pub id: u64,
    pub slug: String,
    pub name: String,
    pub location: Option<String>,
    #[default]
    pub items: Json<Vec<MenuItem>>,
    #[default]
    pub fields: Value,
    pub language: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// One link in a menu. An item points at an entry, whose title and URL are
/// resolved when the menu is read, or carries its own URL.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MenuItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub entry_id: Option<u64>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub rel: Option<String>,
    #[serde(default)]
    pub css_class: Option<String>,
    #[serde(default)]
    pub fields: Value,
    #[serde(default)]
    pub children: Vec<MenuItem>,
}
