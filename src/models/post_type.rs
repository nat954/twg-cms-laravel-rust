use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;

#[model(route_key = "slug")]
pub struct PostType {
    pub id: u64,
    pub slug: String,
    pub name: String,
    pub singular_name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub rewrite_slug: Option<String>,
    #[default]
    pub hierarchical: bool,
    #[default]
    pub has_archive: bool,
    #[default]
    pub is_public: bool,
    #[default]
    pub is_system: bool,
    #[default]
    pub supports: Json<Vec<String>>,
    #[default]
    pub menu_position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl PostType {
    /// The URL prefix entries of this type live under, such as `/news`.
    pub fn base_path(&self) -> String {
        match self.rewrite_slug.as_deref().map(|slug| slug.trim_matches('/')) {
            Some("") => String::new(),
            Some(slug) => format!("/{slug}"),
            None if self.slug == "page" => String::new(),
            None => format!("/{}", self.slug),
        }
    }
}
