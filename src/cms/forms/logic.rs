//! Conditional logic: rules about other fields' values that show or hide a
//! field or page, pick a confirmation, or decide whether a notification goes.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{FormField, FormFieldType};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    #[default]
    Show,
    Hide,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Matching {
    #[default]
    All,
    Any,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operator {
    #[default]
    Is,
    IsNot,
    Contains,
    NotContains,
    StartsWith,
    EndsWith,
    GreaterThan,
    LessThan,
    IsEmpty,
    IsNotEmpty,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    /// The name of the field the rule looks at.
    pub field: String,
    #[serde(default)]
    pub operator: Operator,
    #[serde(default)]
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Logic {
    #[serde(default)]
    pub action: Action,
    #[serde(default, rename = "match")]
    pub matching: Matching,
    #[serde(default)]
    pub rules: Vec<Rule>,
}

impl Logic {
    /// Whether the thing the logic belongs to is on: shown, picked or sent.
    pub fn allows(&self, values: &Map<String, Value>) -> bool {
        if self.rules.is_empty() {
            return true;
        }

        let matched = match self.matching {
            Matching::All => self.rules.iter().all(|rule| rule.matches(values.get(&rule.field))),
            Matching::Any => self.rules.iter().any(|rule| rule.matches(values.get(&rule.field))),
        };

        match self.action {
            Action::Show => matched,
            Action::Hide => !matched,
        }
    }
}

impl Rule {
    fn matches(&self, value: Option<&Value>) -> bool {
        let texts = texts_of(value);
        let wanted = self.value.trim();
        let any = |test: &dyn Fn(&str) -> bool| texts.iter().any(|text| test(text));

        match self.operator {
            Operator::Is => any(&|text| text.eq_ignore_ascii_case(wanted)),
            Operator::IsNot => !any(&|text| text.eq_ignore_ascii_case(wanted)),
            Operator::Contains => any(&|text| text.to_lowercase().contains(&wanted.to_lowercase())),
            Operator::NotContains => !any(&|text| text.to_lowercase().contains(&wanted.to_lowercase())),
            Operator::StartsWith => any(&|text| text.to_lowercase().starts_with(&wanted.to_lowercase())),
            Operator::EndsWith => any(&|text| text.to_lowercase().ends_with(&wanted.to_lowercase())),
            Operator::GreaterThan => compare(&texts, wanted).is_some_and(|(value, wanted)| value > wanted),
            Operator::LessThan => compare(&texts, wanted).is_some_and(|(value, wanted)| value < wanted),
            Operator::IsEmpty => texts.is_empty(),
            Operator::IsNotEmpty => !texts.is_empty(),
        }
    }
}

/// A value as the texts a rule compares: one for most fields, one per choice for checkboxes.
fn texts_of(value: Option<&Value>) -> Vec<String> {
    match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::String(text)) if text.trim().is_empty() => Vec::new(),
        Some(Value::String(text)) => vec![text.trim().to_owned()],
        Some(Value::Bool(true)) => vec!["1".to_owned()],
        Some(Value::Bool(false)) => Vec::new(),
        Some(Value::Number(number)) => vec![number.to_string()],
        Some(Value::Array(items)) => items.iter().flat_map(|item| texts_of(Some(item))).collect(),
        Some(Value::Object(parts)) => {
            let joined = parts
                .values()
                .flat_map(|part| texts_of(Some(part)))
                .collect::<Vec<_>>()
                .join(" ");

            if joined.is_empty() { Vec::new() } else { vec![joined] }
        }
    }
}

fn compare(texts: &[String], wanted: &str) -> Option<(f64, f64)> {
    Some((texts.first()?.parse().ok()?, wanted.parse().ok()?))
}

/// Which fields a visitor sees, given what they submitted. A hidden field
/// counts as empty to the rules of the fields after it, and hiding a page
/// field hides every field on that page.
pub fn visible(fields: &[FormField], values: &Map<String, Value>) -> HashMap<String, bool> {
    let mut known = values.clone();
    let mut shown: HashMap<String, bool> = HashMap::new();
    let mut page_shown = true;

    for field in fields {
        let own = field.conditions.as_ref().is_none_or(|logic| logic.allows(&known));

        if field.kind == FormFieldType::Page {
            page_shown = own;
            continue;
        }
        let is_shown = own && page_shown;

        if !field.name.is_empty() {
            if !is_shown {
                known.remove(&field.name);
            }
            shown.insert(field.name.clone(), is_shown);
        }
    }

    shown
}
