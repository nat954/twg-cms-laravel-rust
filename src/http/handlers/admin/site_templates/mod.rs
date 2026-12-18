//! Ready-made starting points for a site, applied when a site is added or later.

pub mod applications;

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::cms::templates;

pub async fn index() -> Json<Value> {
    let summaries: Vec<Value> = templates::all().iter().map(templates::Template::summary).collect();

    Json(json!({ "data": summaries }))
}
