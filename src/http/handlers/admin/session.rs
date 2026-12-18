use laravel::prelude::*;
use serde_json::{Value, json};

use super::site_visits;
use crate::cms::access::{AccessCache, CAPABILITIES};
use crate::cms::seo::SeoSettings;
use crate::cms::settings::General;
use crate::cms::{environments, sites};
use crate::models::{
    ApiToken, Entry, EntryStatus, FieldGroup, Media, Menu, OptionsPage, PostType, Setting, Taxonomy, TokenKind, User,
};

/// What the admin needs to draw itself for the signed-in user.
pub async fn show(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Json<Value>> {
    let other_sites: Vec<Value> = if site_visits::may_switch(&user, &request).await? {
        sites::registry()
            .await?
            .iter()
            .filter(|site| site.active && !site.is_environment())
            .map(|site| json!({ "slug": site.slug, "name": site.name }))
            .collect()
    } else {
        Vec::new()
    };

    let environments = environments::all().await?;
    let reachable: Vec<Value> = if site_visits::may_change_environment(&user, &request).await? {
        environments
            .iter()
            .filter(|environment| environment.active)
            .map(|environment| json!({ "slug": environment.slug, "name": environment.name }))
            .collect()
    } else {
        Vec::new()
    };
    let environment = environments
        .iter()
        .find(|environment| environment.slug == sites::current())
        .map(|environment| environment.name.clone());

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
            "site": {
                "slug": sites::current(),
                "primary": sites::is_primary(),
                "manages_sites": sites::is_primary() && sites::managed().await?,
                // The slug of the site whose environments these are, and the name of the one this is.
                "master": environments::master(),
                "environment": environment,
            },
            // The environments this user may switch to, besides the site they copy.
            "environments": reachable,
            // The sites this user may switch to, besides the first.
            "sites": other_sites,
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
            "setup": setup().await?,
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

/// Which steps of setting up a site are done, for the dashboard's guide.
async fn setup() -> laravel::Result<Value> {
    let saved = |key| Setting::query().filter(Setting::key.eq(key)).exists();
    let custom_types = PostType::query().filter(PostType::is_system.eq(false)).exists().await?
        || Taxonomy::query().filter(Taxonomy::is_system.eq(false)).exists().await?;

    Ok(json!({
        "named": saved(General::KEY).await?,
        "field_groups": FieldGroup::query().exists().await?,
        "content_types": custom_types,
        "pages": Entry::query()
            .filter(Entry::post_type.eq("page"))
            .filter(Entry::status.ne(EntryStatus::Trash))
            .exists()
            .await?,
        "front_page": General::read().await?.front_page_id.is_some(),
        "menus": Menu::query().exists().await?,
        "seo": saved(SeoSettings::KEY).await?,
        "api_keys": ApiToken::query().filter(ApiToken::kind.eq(TokenKind::Key)).exists().await?,
        "team": User::query().count().await? > 1,
        "environments": !environments::all().await?.is_empty(),
    }))
}
