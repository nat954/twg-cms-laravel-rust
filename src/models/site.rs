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
    /// Set on an environment: the slug of the site it is a copy of, which is
    /// empty for the first site.
    pub environment_of: Option<String>,
    /// When an environment last took its master's content.
    pub synced_at: Option<Timestamp>,
    pub push_requested_at: Option<Timestamp>,
    pub push_requested_by: Option<String>,
    pub push_note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Site {
    pub fn is_environment(&self) -> bool {
        self.environment_of.is_some()
    }

    pub fn answers(&self, host: &str) -> bool {
        self.domains.iter().any(|domain| domain.eq_ignore_ascii_case(host))
    }
}
