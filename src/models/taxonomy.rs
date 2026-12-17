use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;
use serde_json::Value;

/// A way of grouping entries, such as categories or tags.
#[model(table = "taxonomies", route_key = "slug")]
pub struct Taxonomy {
    pub id: u64,
    pub slug: String,
    pub name: String,
    pub singular_name: String,
    pub description: Option<String>,
    pub rewrite_slug: Option<String>,
    #[default]
    pub hierarchical: bool,
    #[default]
    pub is_public: bool,
    #[default]
    pub is_system: bool,
    /// The post types whose entries may be filed under this taxonomy.
    #[default]
    pub post_types: Json<Vec<String>>,
    #[default]
    pub menu_position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Taxonomy {
    /// The URL prefix this taxonomy's term archives live under, such as `/category`.
    pub fn base_path(&self) -> String {
        let base = self.rewrite_slug.as_deref().unwrap_or(&self.slug);

        format!("/{}", base.trim_matches('/'))
    }

    pub fn applies_to(&self, post_type: &str) -> bool {
        self.post_types.iter().any(|slug| slug == post_type)
    }
}

#[model]
pub struct Term {
    pub id: u64,
    pub taxonomy: String,
    pub parent_id: Option<u64>,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    #[default]
    pub fields: Value,
    pub language: Option<String>,
    pub translation_group: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Files one entry under one term.
#[model]
pub struct EntryTerm {
    pub id: u64,
    pub entry_id: u64,
    pub term_id: u64,
}
