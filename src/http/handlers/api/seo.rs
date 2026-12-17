use laravel::prelude::*;
use serde_json::json;

use crate::cms::content::Presenter;
use crate::cms::seo::{self, SeoSettings};
use crate::cms::settings::absolute_url;
use crate::cms::{cache, terms};
use crate::models::{Entry, EntryStatus, Redirect, Setting};

/// Every indexable URL, for a frontend that renders its own sitemap.
pub async fn sitemap(request: Request) -> laravel::Result<Response> {
    cache::respond(&request, Some("seo:sitemap".to_owned()), async {
        let presenter = Presenter::load(false).await?;
        let settings: SeoSettings = Setting::read(SeoSettings::KEY).await?;

        let entries = Entry::query()
            .filter(Entry::status.eq(EntryStatus::Published))
            .order_by(Entry::post_type)
            .order_by(Entry::updated_at.desc())
            .get()
            .await?;

        let mut urls: Vec<_> = entries
            .iter()
            .filter(|entry| {
                presenter.post_types.get(&entry.post_type).is_some_and(|post_type| seo::in_sitemap(entry, post_type, &settings))
            })
            .map(|entry| {
                let path = presenter.public_path(entry);

                json!({ "type": entry.post_type, "url": absolute_url(&path), "path": path, "updated_at": entry.updated_at })
            })
            .collect();

        if !settings.noindex_site {
            for (taxonomy, path) in terms::archives(&presenter).await? {
                urls.push(json!({ "type": taxonomy, "url": absolute_url(&path), "path": path, "updated_at": null }));
            }
        }

        Ok(json!({ "data": urls }))
    })
    .await
}

/// Every active redirect, for a frontend that applies them at its edge.
pub async fn redirects(request: Request) -> laravel::Result<Response> {
    cache::respond(&request, Some("seo:redirects".to_owned()), async {
        let redirects = Redirect::query()
            .filter(Redirect::active.eq(true))
            .order_by(Redirect::id)
            .get()
            .await?;

        Ok(json!({
            "data": redirects.iter().map(|redirect| json!({
                "source": redirect.source,
                "destination": redirect.destination,
                "status_code": redirect.status_code,
                "is_regex": redirect.is_regex,
            })).collect::<Vec<_>>(),
        }))
    })
    .await
}
