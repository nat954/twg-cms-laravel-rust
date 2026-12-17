use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;

use crate::cms::fields::FieldDefinition;
use crate::cms::location::LocationRules;

#[model]
pub struct FieldGroup {
    pub id: u64,
    pub key: String,
    pub title: String,
    pub description: Option<String>,
    #[default]
    pub fields: Json<Vec<FieldDefinition>>,
    #[default]
    pub location: Json<LocationRules>,
    #[default]
    pub menu_order: i32,
    #[default]
    pub position: String,
    #[default]
    pub active: bool,
    #[default]
    pub show_in_api: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
