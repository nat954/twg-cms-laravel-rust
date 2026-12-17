use laravel::prelude::*;
use serde_json::json;

use crate::cms::cache;
use crate::cms::content::Presenter;
use crate::cms::seo::SeoSettings;
use crate::cms::settings::frontend_url;
use crate::models::{Entry, Menu, Setting};

/// What a frontend needs to boot: site identity, post types, and the menus
/// assigned to each location.
pub async fn show(request: Request) -> laravel::Result<Response> {
    cache::respond(&request, Some("site".to_owned()), async {
        let presenter = Presenter::load(false).await?;
        let seo: SeoSettings = Setting::read(SeoSettings::KEY).await?;

        let mut menus = serde_json::Map::new();
        for menu in Menu::query()
            .filter(Menu::location.is_not_null())
            .order_by(Menu::id)
            .get()
            .await?
        {
            if let Some(location) = menu.location.clone() {
                menus.insert(location, presenter.menu(&menu).await?);
            }
        }

        let front_page = match presenter.general.front_page_id {
            Some(id) => Entry::find(id)
                .await?
                .filter(Entry::is_live)
                .map(|entry| presenter.entry_summary(&entry)),
            None => None,
        };

        let mut post_types: Vec<_> = presenter
            .post_types
            .values()
            .filter(|post_type| post_type.is_public)
            .collect();
        post_types.sort_by_key(|post_type| (post_type.menu_position, post_type.id));

        let mut taxonomies: Vec<_> = presenter
            .taxonomies
            .values()
            .filter(|taxonomy| taxonomy.is_public)
            .collect();
        taxonomies.sort_by_key(|taxonomy| (taxonomy.menu_position, taxonomy.id));

        Ok(json!({
            "data": {
                "name": presenter.general.site_name,
                "tagline": presenter.general.tagline,
                "language": presenter.general.language,
                "url": frontend_url(),
                "front_page": front_page,
                "registration_enabled": presenter.general.registration_enabled,
                "taxonomies": taxonomies.iter().map(|taxonomy| json!({
                    "slug": taxonomy.slug,
                    "name": taxonomy.name,
                    "singular_name": taxonomy.singular_name,
                    "base_path": taxonomy.base_path(),
                    "hierarchical": taxonomy.hierarchical,
                    "post_types": taxonomy.post_types,
                })).collect::<Vec<_>>(),
                "post_types": post_types.iter().map(|post_type| json!({
                    "slug": post_type.slug,
                    "name": post_type.name,
                    "singular_name": post_type.singular_name,
                    "base_path": post_type.base_path(),
                    "hierarchical": post_type.hierarchical,
                    "has_archive": post_type.has_archive,
                })).collect::<Vec<_>>(),
                "menus": menus,
                "seo": {
                    "separator": seo.separator,
                    "twitter_site": seo.twitter_site,
                    "verification": seo.verification,
                    "noindex": seo.noindex_site,
                },
            }
        }))
    })
    .await
}
