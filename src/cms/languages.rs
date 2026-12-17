//! Optional multi-language content. Entries, terms, and menus each carry a
//! language, and translations of one another share a translation group.
//! Content in the default language keeps its URLs. Other languages live under
//! a `/{code}` prefix.

use serde::{Deserialize, Serialize};

use crate::cms::settings::General;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Language {
    pub code: String,
    #[serde(default)]
    pub name: String,
    /// What `hreflang` and `og:locale` say, such as `fr-FR`. Defaults to the code.
    #[serde(default)]
    pub locale: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Languages {
    enabled: bool,
    default: String,
    all: Vec<Language>,
}

impl Languages {
    pub fn of(general: &General) -> Self {
        let mut all = if general.multilingual {
            general.languages.clone()
        } else {
            Vec::new()
        };

        if general.multilingual && !all.iter().any(|language| language.code == general.language) {
            all.insert(
                0,
                Language {
                    code: general.language.clone(),
                    name: general.language.to_uppercase(),
                    locale: None,
                },
            );
        }

        Self {
            enabled: general.multilingual,
            default: general.language.clone(),
            all,
        }
    }

    pub async fn load() -> laravel::Result<Self> {
        Ok(Self::of(&General::read().await?))
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn default_code(&self) -> &str {
        &self.default
    }

    pub fn all(&self) -> &[Language] {
        &self.all
    }

    pub fn knows(&self, code: &str) -> bool {
        self.all.iter().any(|language| language.code == code)
    }

    /// The language a record is in. Records without one are in the default language.
    pub fn code_of<'a>(&'a self, language: Option<&'a str>) -> &'a str {
        language.filter(|code| self.knows(code)).unwrap_or(&self.default)
    }

    pub fn is_default(&self, language: Option<&str>) -> bool {
        self.code_of(language) == self.default
    }

    /// What goes in front of a path in this language: nothing, or `/{code}`.
    pub fn prefix(&self, language: Option<&str>) -> String {
        if self.is_default(language) {
            String::new()
        } else {
            format!("/{}", self.code_of(language))
        }
    }

    /// The language a public path is in, and the path without its prefix.
    pub fn split<'a>(&'a self, path: &'a str) -> (&'a str, &'a str) {
        let mut segments = path.trim_start_matches('/').splitn(2, '/');
        let first = segments.next().unwrap_or_default();

        if first != self.default && self.knows(first) {
            let rest = &path[first.len() + 1..];

            (first, if rest.is_empty() { "/" } else { rest })
        } else {
            (&self.default, path)
        }
    }

    /// The language a request wants: the one it names, the default when it
    /// names none, or `None` for every language (`lang=all`, or one language only).
    pub fn wanted<'a>(&'a self, asked: Option<&'a str>) -> Option<&'a str> {
        if !self.enabled {
            return None;
        }

        match asked {
            Some("all") => None,
            Some(code) if self.knows(code) => Some(code),
            _ => Some(&self.default),
        }
    }

    /// The language to store on a new record: the one submitted, or the default.
    pub fn stored(&self, submitted: Option<&str>) -> Option<String> {
        self.enabled
            .then(|| self.code_of(submitted.filter(|code| !code.is_empty())).to_owned())
    }

    pub fn hreflang(&self, code: &str) -> String {
        self.all
            .iter()
            .find(|language| language.code == code)
            .and_then(|language| language.locale.clone())
            .filter(|locale| !locale.is_empty())
            .unwrap_or_else(|| code.to_owned())
    }
}
