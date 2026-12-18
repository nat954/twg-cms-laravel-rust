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
    /// Where a term's page lives, such as `/topics/{parents}/{term}`.
    pub permalink: Option<String>,
    #[default]
    pub hierarchical: bool,
    #[default]
    pub is_public: bool,
    /// Whether each term has a page of its own on the frontend.
    #[default]
    pub has_pages: bool,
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
    /// The pattern a term's address follows. `{term}` stands for the term's
    /// slug and `{parents}` for the slugs of the terms above it.
    pub fn pattern(&self) -> String {
        match self.permalink.as_deref() {
            Some(pattern) if !pattern.is_empty() => pattern.to_owned(),
            _ => format!("/{}/{{term}}", self.slug),
        }
    }

    /// The fixed start of every term address, such as `/category`. Empty when
    /// terms live at the top level.
    pub fn base_path(&self) -> String {
        let permalink = self.pattern();
        let fixed = permalink.split('{').next().unwrap_or_default();

        fixed.trim_end_matches('/').to_owned()
    }

    /// Whether terms are public and have pages a visitor can open.
    pub fn serves_pages(&self) -> bool {
        self.is_public && self.has_pages
    }

    pub fn nests_parents(&self) -> bool {
        self.pattern().contains("{parents}")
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
