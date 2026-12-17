use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;

/// Another website served by this install. Its content, users, settings, and
/// API keys live in a database schema of its own.
#[model(route_key = "slug")]
pub struct Site {
    pub id: u64,
    pub slug: String,
    pub name: String,
    /// The hosts that reach this site's admin and API.
    #[default]
    pub domains: Json<Vec<String>>,
    /// Where the site's frontend lives. Defaults to its first domain.
    pub frontend_url: Option<String>,
    #[default]
    pub active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Site {
    pub fn answers(&self, host: &str) -> bool {
        self.domains.iter().any(|domain| domain.eq_ignore_ascii_case(host))
    }
}
