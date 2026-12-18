use laravel::db::Json;
use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cms::forms::{FormField, FormSettings};

/// A form that frontends render and visitors submit, built field by field in the admin.
#[model]
pub struct Form {
    pub id: u64,
    pub slug: String,
    pub title: String,
    pub description: Option<String>,
    #[default]
    pub fields: Json<Vec<FormField>>,
    #[default]
    pub settings: Json<FormSettings>,
    #[default]
    pub active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum FormEntryStatus {
    #[default]
    Active,
    Spam,
    Trash,
}

/// One submission of a form: the values of its visible fields, by field name.
#[model(table = "form_entries")]
pub struct FormEntry {
    pub id: u64,
    pub form_id: u64,
    #[default]
    pub values: Value,
    #[default]
    pub status: FormEntryStatus,
    #[default]
    pub read: bool,
    #[default]
    pub starred: bool,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    /// The page the form was sent from, as the frontend reported it.
    pub source_url: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
