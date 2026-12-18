use laravel::db;
use laravel::http::NoContent;
use laravel::model::update;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::files;
use crate::cms::forms::notifications::display;
use crate::http::handlers::admin::Listing;
use crate::models::{Form, FormEntry, FormEntryStatus};

#[laravel::query]
pub struct EntryFilters {
    status: Option<FormEntryStatus>,
    #[serde(default)]
    unread: bool,
    #[serde(default)]
    starred: bool,
}

pub async fn index(
    form: Form,
    Query(listing): Query<Listing>,
    Query(filters): Query<EntryFilters>,
) -> laravel::Result<Json<Value>> {
    let mut query = FormEntry::query()
        .filter(FormEntry::form_id.eq(form.id))
        .filter(FormEntry::status.eq(filters.status.unwrap_or(FormEntryStatus::Active)));

    if filters.unread {
        query = query.filter(FormEntry::read.eq(false));
    }
    if filters.starred {
        query = query.filter(FormEntry::starred.eq(true));
    }
    if let Some(search) = listing.search.as_deref().filter(|search| !search.trim().is_empty()) {
        let pattern = format!("%{}%", search.trim());
        query = query.filter(db::raw!("\"values\"::text ilike {pattern}"));
    }

    let total = query.clone().count().await?;
    let entries = query
        .order_by(FormEntry::id.desc())
        .limit(u64::from(listing.per_page))
        .offset(listing.offset())
        .get()
        .await?;

    let rows: Vec<Value> = entries.iter().map(|entry| presented(&form, entry)).collect();

    Ok(Json(json!({
        "data": rows,
        "meta": listing.meta(total),
        "form": { "id": form.id, "title": form.title, "slug": form.slug, "fields": form.fields },
    })))
}

/// Opening an entry marks it read.
pub async fn show(mut entry: FormEntry) -> laravel::Result<Json<Value>> {
    let form = Form::find_or_fail(entry.form_id).await?;

    if !entry.read {
        update!(entry { read: true }).await?;
    }

    Ok(Json(json!({
        "data": presented(&form, &entry),
        "form": { "id": form.id, "title": form.title, "slug": form.slug, "fields": form.fields },
    })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct EntryChanges {
    read: Option<bool>,
    starred: Option<bool>,
    status: Option<FormEntryStatus>,
}

pub async fn update(mut entry: FormEntry, Valid(changes): Valid<EntryChanges>) -> laravel::Result<Json<Value>> {
    let read = changes.read.unwrap_or(entry.read);
    let starred = changes.starred.unwrap_or(entry.starred);
    let status = changes.status.unwrap_or(entry.status);

    update!(entry { read, starred, status }).await?;

    let form = Form::find_or_fail(entry.form_id).await?;

    Ok(Json(json!({ "data": presented(&form, &entry) })))
}

pub async fn destroy(entry: FormEntry) -> laravel::Result<NoContent> {
    files::remove(&entry).await?;
    entry.delete().await?;

    Ok(NoContent)
}

/// An entry with each answer as a person reads it beside the stored value.
fn presented(form: &Form, entry: &FormEntry) -> Value {
    let mut data = serde_json::to_value(entry).unwrap_or_default();

    let answers: Vec<Value> = form
        .fields
        .iter()
        .filter(|field| field.kind.holds_value())
        .filter_map(|field| {
            let value = entry.values.get(&field.name)?;
            Some(json!({
                "name": field.name,
                "label": field.label(),
                "type": field.kind,
                "value": value,
                "display": display(field, Some(value)),
            }))
        })
        .collect();

    data["answers"] = json!(answers);
    data
}
