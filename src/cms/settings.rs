use serde::{Deserialize, Serialize};

use crate::cms::languages::Language;
use crate::cms::sites;
use crate::config::cms::Cms;
use crate::models::Setting;

/// Site-wide settings, stored under the `general` key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub site_name: String,
    pub tagline: String,
    /// The site's language. With several languages, the default one.
    pub language: String,
    /// Whether content can be translated. Off unless a site needs it.
    pub multilingual: bool,
    pub languages: Vec<Language>,
    /// Whether the first site manages other websites. Off unless an install needs it.
    /// Sites that already exist keep working either way.
    pub multisite: bool,
    pub front_page_id: Option<u64>,
    pub registration_enabled: bool,
    pub default_role: String,
    pub menu_locations: Vec<MenuLocation>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MenuLocation {
    pub slug: String,
    pub name: String,
}

impl Default for General {
    fn default() -> Self {
        Self {
            site_name: laravel::config().app.name.clone(),
            tagline: String::new(),
            language: "en".to_owned(),
            multilingual: false,
            languages: Vec::new(),
            multisite: false,
            front_page_id: None,
            registration_enabled: false,
            default_role: "subscriber".to_owned(),
            menu_locations: vec![
                MenuLocation {
                    slug: "primary".to_owned(),
                    name: "Primary navigation".to_owned(),
                },
                MenuLocation {
                    slug: "footer".to_owned(),
                    name: "Footer".to_owned(),
                },
            ],
        }
    }
}

impl General {
    pub const KEY: &'static str = "general";

    pub async fn read() -> laravel::Result<Self> {
        Setting::read(Self::KEY).await
    }
}

/// The public address of the site's frontend, without a trailing slash.
pub fn frontend_url() -> String {
    if let Some(url) = sites::frontend_url() {
        return url.trim_end_matches('/').to_owned();
    }

    let config = laravel::config();
    let url = config
        .section::<Cms>()
        .frontend_url
        .clone()
        .unwrap_or_else(|| config.app.url.clone());

    url.trim_end_matches('/').to_owned()
}

pub fn absolute_url(path: &str) -> String {
    if path.starts_with("http://") || path.starts_with("https://") {
        return path.to_owned();
    }

    format!("{}{}", frontend_url(), if path == "/" { "" } else { path })
}
