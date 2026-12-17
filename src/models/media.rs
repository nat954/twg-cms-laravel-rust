use laravel::model::model;
use laravel::time::Timestamp;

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
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
