//! Location rules decide which field groups apply to what is being edited or
//! read. Rules are groups of conditions: a group matches when all of its
//! conditions do, and the rules match when any group does.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

pub type LocationRules = Vec<Vec<LocationRule>>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LocationRule {
    pub param: String,
    #[serde(default = "equals")]
    pub operator: String,
    #[serde(deserialize_with = "text")]
    pub value: String,
}

fn equals() -> String {
    "==".to_owned()
}

fn text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(deserializer)? {
        Value::String(text) => text,
        Value::Null => String::new(),
        other => other.to_string(),
    })
}

/// What a set of field groups is being matched against.
#[derive(Clone, Debug, Default)]
pub struct Location<'a> {
    pub target: Target,
    pub post_type: Option<&'a str>,
    pub template: Option<&'a str>,
    pub entry_id: Option<u64>,
    pub parent_id: Option<u64>,
    pub is_front_page: bool,
    pub options_page: Option<&'a str>,
    pub user_role: Option<&'a str>,
    pub menu: Option<&'a str>,
    pub menu_location: Option<&'a str>,
    pub taxonomy: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Target {
    #[default]
    Entry,
    OptionsPage,
    User,
    Menu,
    MenuItem,
    Term,
}

impl Location<'_> {
    pub fn matches(&self, rules: &LocationRules) -> bool {
        rules
            .iter()
            .any(|group| !group.is_empty() && group.iter().all(|rule| self.satisfies(rule)))
    }

    fn satisfies(&self, rule: &LocationRule) -> bool {
        let value = rule.value.as_str();
        let id = |candidate: Option<u64>| candidate.is_some_and(|id| id.to_string() == value);
        let menu = || {
            value == "all"
                || self.menu == Some(value)
                || self
                    .menu_location
                    .is_some_and(|location| value == format!("location/{location}"))
        };

        let matched = match (rule.param.as_str(), self.target) {
            ("post_type", Target::Entry) => value == "all" || self.post_type == Some(value),
            ("page_template" | "post_template", Target::Entry) => match value {
                "default" => self
                    .template
                    .is_none_or(|template| template.is_empty() || template == "default"),
                template => self.template == Some(template),
            },
            ("page" | "post", Target::Entry) => id(self.entry_id),
            ("page_parent", Target::Entry) => id(self.parent_id),
            ("page_type", Target::Entry) => match value {
                "front_page" => self.is_front_page,
                "top_level" => self.parent_id.is_none(),
                "child" => self.parent_id.is_some(),
                _ => false,
            },
            ("options_page", Target::OptionsPage) => self.options_page == Some(value),
            ("user_form", Target::User) => true,
            ("user_role" | "current_user_role", Target::User) => value == "all" || self.user_role == Some(value),
            ("nav_menu", Target::Menu) => menu(),
            ("nav_menu_item", Target::MenuItem) => menu(),
            ("taxonomy", Target::Term) => value == "all" || self.taxonomy == Some(value),
            _ => return false,
        };

        if rule.operator == "!=" { !matched } else { matched }
    }
}
