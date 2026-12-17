use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;

#[model(route_key = "slug")]
pub struct Role {
    pub id: u64,
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    #[default]
    pub capabilities: Json<Vec<String>>,
    #[default]
    pub is_system: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
