use laravel::prelude::*;
use serde_json::json;

use super::menus::{Lang, in_language};
use crate::cms::cache;
use crate::cms::content::Presenter;
use crate::cms::security::Security;
use crate::cms::seo::SeoSettings;
use crate::cms::settings::frontend_url;
use crate::models::{Entry, Menu, Setting, Surface};

/// What a frontend needs to boot: site identity, post types, and the menus
/// assigned to each location.
pub async fn show(Query(lang): Query<Lang>, request: Request) -> laravel::Result<Response> {
    cache::respond(&request, Some(format!("site:{:?}", lang.lang)), async {
        let presenter = Presenter::load(false).await?;
        let languages = &presenter.languages;
        let language = languages
            .wanted(lang.lang.as_deref())
            .unwrap_or(languages.default_code())
            .to_owned();
        let seo: SeoSettings = Setting::read(SeoSettings::KEY).await?;
        let security = Security::read().await?;

        let placed = Menu::query()
            .filter(Menu::location.is_not_null())
            .order_by(Menu::id)
            .get()
            .await?;

        let mut menus = serde_json::Map::new();
        for location in placed.iter().filter_map(|menu| menu.location.clone()) {
            if menus.contains_key(&location) {
                continue;
            }

            let here: Vec<Menu> = placed
                .iter()
                .filter(|menu| menu.location.as_deref() == Some(&location))
                .cloned()
                .collect();

            if let Some(menu) = in_language(&here, languages, Some(&language), |_| false) {
                menus.insert(location, presenter.menu(menu).await?);
            }
        }

        let front_page = match presenter.general.front_page_id {
            Some(_) if !languages.is_default(Some(&language)) => presenter.front_page_in(&language).await?,
            Some(id) => Entry::find(id).await?,
            None => None,
        }
        .filter(Entry::is_live)
        .map(|entry| presenter.entry_summary(&entry));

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
                "language": language,
                "default_language": presenter.general.language,
                "languages": languages.all().iter().map(|language| json!({
                    "code": language.code,
                    "name": language.name,
                    "locale": languages.hreflang(&language.code),
                    "path": match languages.prefix(Some(&language.code)) {
                        prefix if prefix.is_empty() => "/".to_owned(),
                        prefix => prefix,
                    },
                })).collect::<Vec<_>>(),
                "url": frontend_url(),
                "front_page": front_page,
                "registration_enabled": presenter.general.registration_enabled,
                "captcha": security.captcha.widget(Surface::Frontend),
                "taxonomies": taxonomies.iter().map(|taxonomy| json!({
                    "slug": taxonomy.slug,
                    "name": taxonomy.name,
                    "singular_name": taxonomy.singular_name,
                    "has_pages": taxonomy.has_pages,
                    "permalink": taxonomy.has_pages.then(|| taxonomy.pattern()),
                    "base_path": taxonomy.has_pages.then(|| taxonomy.base_path()),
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
