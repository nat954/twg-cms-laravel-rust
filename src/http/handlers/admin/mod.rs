//! The management API behind the admin screens. Every route here requires a
//! signed-in user, and each group of routes a capability.

pub mod agent;
pub mod entries;
pub mod field_groups;
pub mod forms;
pub mod media;
pub mod menus;
pub mod options_pages;
pub mod post_types;
pub mod restorations;
pub mod revisions;
pub mod roles;
pub mod seo;
pub mod seo_examples;
pub mod seo_suggestions;
pub mod session;
pub mod settings;
pub mod site_templates;
pub mod site_visits;
pub mod sites;
pub mod taxonomies;
pub mod terms;
pub mod tokens;
pub mod users;

use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::cms::fields::FieldErrors;

#[laravel::query]
pub struct Listing {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
    #[default = 20]
    #[validate(min_value(1), max_value(200))]
    pub per_page: u32,
    pub search: Option<String>,
}

impl Listing {
    pub fn offset(&self) -> u64 {
        u64::from(self.page - 1) * u64::from(self.per_page)
    }

    pub fn meta(&self, total: u64) -> Value {
        json!({
            "total": total,
            "page": self.page,
            "per_page": self.per_page,
            "last_page": total.div_ceil(u64::from(self.per_page)).max(1),
        })
    }
}

/// Reports custom field problems as validation errors under `fields.*`.
pub(crate) fn reject_invalid_fields(errors: FieldErrors) -> laravel::Result<()> {
    if errors.is_empty() {
        return Ok(());
    }

    let mut invalid = InvalidInput::new();

    for (path, message) in errors.0 {
        invalid.add(path, message);
    }

    Err(invalid.into())
}

/// Reads a structure out of submitted JSON. Blank inputs arrive as `null`,
/// so nulls inside objects are dropped and those fields take their defaults.
pub(crate) fn submitted<T: serde::de::DeserializeOwned>(value: &serde_json::Value) -> serde_json::Result<T> {
    fn without_nulls(value: &serde_json::Value) -> serde_json::Value {
        match value {
            serde_json::Value::Object(map) => map
                .iter()
                .filter(|(_, value)| !value.is_null())
                .map(|(key, value)| (key.clone(), without_nulls(value)))
                .collect(),
            serde_json::Value::Array(items) => items.iter().map(without_nulls).collect(),
            other => other.clone(),
        }
    }

    serde_json::from_value(without_nulls(value))
}
