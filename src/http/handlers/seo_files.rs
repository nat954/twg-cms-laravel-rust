//! `robots.txt` and XML sitemaps, served by the CMS itself.

use laravel::prelude::*;

use crate::cms::content::Presenter;
use crate::cms::seo::{self, SeoSettings, xml_escape};
use crate::cms::settings::absolute_url;
use crate::cms::terms;
use crate::models::{Entry, EntryStatus, Setting};

pub async fn robots() -> laravel::Result<Response> {
    let settings: SeoSettings = Setting::read(SeoSettings::KEY).await?;
    let sitemap = format!("{}/sitemap.xml", laravel::config().app.url.trim_end_matches('/'));

    Ok(seo::robots_txt(&settings, &sitemap).with_header("content-type", "text/plain; charset=utf-8"))
}

pub async fn sitemap() -> laravel::Result<Response> {
    let settings: SeoSettings = Setting::read(SeoSettings::KEY).await?;

    laravel::abort_unless(settings.sitemap_enabled, 404)?;

    let presenter = Presenter::load(false).await?;
    let entries = Entry::query()
        .filter(Entry::status.eq(EntryStatus::Published))
        .order_by(Entry::updated_at.desc())
        .limit(50_000)
        .get()
        .await?;

    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );

    for entry in &entries {
        let Some(post_type) = presenter.post_types.get(&entry.post_type) else {
            continue;
        };

        if seo::in_sitemap(entry, post_type, &settings) {
            xml.push_str(&format!(
                "  <url><loc>{}</loc><lastmod>{}</lastmod></url>\n",
                xml_escape(&absolute_url(&presenter.public_path(entry))),
                entry.updated_at,
            ));
        }
    }

    if !settings.noindex_site {
        for (_, path) in terms::archives(&presenter).await? {
            xml.push_str(&format!(
                "  <url><loc>{}</loc></url>\n",
                xml_escape(&absolute_url(&path))
            ));
        }
    }

    xml.push_str("</urlset>\n");

    Ok(xml.with_header("content-type", "application/xml; charset=utf-8"))
}
