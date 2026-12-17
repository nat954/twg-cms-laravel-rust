use laravel::prelude::*;
use serde_json::{Value, json};

use crate::cms::access::{AccessCache, CAPABILITIES};
use crate::cms::settings::General;
use crate::cms::sites;
use crate::models::{Entry, EntryStatus, Media, OptionsPage, PostType, Taxonomy, User};

/// What the admin needs to draw itself for the signed-in user.
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let cache = laravel::resolve::<AccessCache>().await?;
    let mut capabilities: Vec<String> = cache.capabilities(&user.role).await?.iter().cloned().collect();
    capabilities.sort();

    let post_types = PostType::query()
        .order_by(PostType::menu_position)
        .order_by(PostType::id)
        .get()
        .await?;
    let options_pages = OptionsPage::query()
        .order_by(OptionsPage::menu_position)
        .order_by(OptionsPage::id)
        .get()
        .await?;

    Ok(Json(json!({
        "data": {
            "user": user,
            "capabilities": capabilities,
            "all_capabilities": CAPABILITIES.iter().map(|(name, description)| json!({ "name": name, "description": description })).collect::<Vec<_>>(),
            "post_types": post_types,
            "taxonomies": Taxonomy::query().order_by(Taxonomy::menu_position).order_by(Taxonomy::id).get().await?,
            "options_pages": options_pages,
            "general": General::read().await?,
            "site": { "slug": sites::current(), "primary": sites::is_primary() },
        }
    })))
}

pub async fn dashboard() -> laravel::Result<Json<Value>> {
    let mut counts = serde_json::Map::new();

    for post_type in PostType::query().order_by(PostType::menu_position).get().await? {
        let by_type = || Entry::query().filter(Entry::post_type.eq(&post_type.slug));

        counts.insert(
            post_type.slug.clone(),
            json!({
                "name": post_type.name,
                "published": by_type().filter(Entry::status.eq(EntryStatus::Published)).count().await?,
                "draft": by_type().filter(Entry::status.is_in([EntryStatus::Draft, EntryStatus::Pending])).count().await?,
            }),
        );
    }

    let recent = Entry::query()
        .filter(Entry::status.ne(EntryStatus::Trash))
        .latest(Entry::updated_at)
        .limit(8)
        .get()
        .await?;

    Ok(Json(json!({
        "data": {
            "entries": counts,
            "users": User::query().count().await?,
            "media": Media::query().count().await?,
            "recent": recent.iter().map(|entry| json!({
                "id": entry.id,
                "post_type": entry.post_type,
                "title": entry.title,
                "status": entry.status,
                "updated_at": entry.updated_at,
            })).collect::<Vec<_>>(),
        }
    })))
}
