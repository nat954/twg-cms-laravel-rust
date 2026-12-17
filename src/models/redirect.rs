use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Redirect {
    pub id: u64,
    pub source: String,
    pub destination: String,
    #[default]
    pub status_code: i32,
    #[default]
    pub is_regex: bool,
    #[default]
    pub active: bool,
    #[default]
    pub hits: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
