use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

#[model(route_key = "slug")]
pub struct OptionsPage {
    pub id: u64,
    pub slug: String,
    pub title: String,
    pub menu_title: Option<String>,
    pub parent_slug: Option<String>,
    pub icon: Option<String>,
    #[default]
    pub capability: String,
    #[default]
    pub menu_position: i32,
    #[default]
    pub show_in_api: bool,
    #[default]
    pub fields: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
