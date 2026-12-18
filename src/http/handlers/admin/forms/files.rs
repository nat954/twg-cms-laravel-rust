use laravel::http::Download;
use laravel::prelude::*;
use laravel::storage;
use serde::Deserialize;
use serde_json::Value;

use crate::models::FormEntry;

#[derive(Deserialize)]
pub struct Upload {
    field: String,
    index: usize,
}

/// Downloads a file a visitor uploaded with an entry.
pub async fn show(entry: FormEntry, Params(upload): Params<Upload>) -> laravel::Result<Download> {
    let file = entry
        .values
        .get(&upload.field)
        .and_then(Value::as_array)
        .and_then(|files| files.get(upload.index))
        .or_abort(404)?;
    let path = file.get("path").and_then(Value::as_str).or_abort(404)?;
    let name = file.get("name").and_then(Value::as_str).unwrap_or("upload");

    let contents = storage::disk("local")?.get(path).await?;

    Ok(Download::new(name.to_owned(), contents))
}

/// Deletes the files an entry holds.
pub async fn remove(entry: &FormEntry) -> laravel::Result<()> {
    let disk = storage::disk("local")?;

    for value in entry.values.as_object().into_iter().flat_map(|values| values.values()) {
        for file in value.as_array().into_iter().flatten() {
            if let Some(path) = file.get("path").and_then(Value::as_str) {
                disk.delete(path).await?;
            }
        }
    }

    Ok(())
}
