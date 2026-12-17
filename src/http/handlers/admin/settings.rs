use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::cms::cache::ContentCache;
use crate::cms::content;
use crate::cms::settings::General;
use crate::models::{Entry, Role, Setting};

pub async fn show() -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "data": General::read().await? })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct GeneralInput {
    settings: Value,
}

pub async fn update(Valid(input): Valid<GeneralInput>) -> laravel::Result<Json<Value>> {
    let Ok(general) = serde_json::from_value::<General>(input.settings.clone()) else {
        invalid!(settings => "The settings are not in the expected shape.");
    };

    if general.site_name.trim().is_empty() {
        invalid!("settings.site_name" => "The site needs a name.");
    }
    if let Some(id) = general.front_page_id
        && Entry::find(id).await?.is_none()
    {
        invalid!("settings.front_page_id" => "The front page must be an existing entry.");
    }
    if !Role::query()
        .filter(Role::slug.eq(&general.default_role))
        .exists()
        .await?
    {
        invalid!("settings.default_role" => "The default role must be an existing role.");
    }

    Setting::write(General::KEY, &general).await?;

    content::changed("settings", "updated", 0, None).await?;

    Ok(Json(json!({ "data": general })))
}

pub async fn cache(cache: Inject<ContentCache>) -> Json<Value> {
    Json(json!({ "data": cache.stats() }))
}

pub async fn flush_cache() -> laravel::Result<NoContent> {
    content::changed("cache", "flushed", 0, None).await?;

    Ok(NoContent)
}
