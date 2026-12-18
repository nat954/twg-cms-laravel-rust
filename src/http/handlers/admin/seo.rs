use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use regex::Regex;
use serde_json::{Value, json};

use super::Listing;
use crate::cms::content::{self, Presenter, media_json, normalize_path, path_for};
use crate::cms::seo::{self, EntrySeo, SeoSettings};
use crate::models::{Entry, Media, Redirect as UrlRedirect, Setting};

pub async fn settings() -> laravel::Result<Json<Value>> {
    let settings: SeoSettings = Setting::read(SeoSettings::KEY).await?;

    Ok(Json(json!({ "data": settings })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct SeoSettingsInput {
    settings: Value,
}

pub async fn update_settings(Valid(input): Valid<SeoSettingsInput>) -> laravel::Result<Json<Value>> {
    let Ok(settings) = super::submitted::<SeoSettings>(&input.settings) else {
        invalid!(settings => "The SEO settings are not in the expected shape.");
    };

    Setting::write(SeoSettings::KEY, &settings).await?;

    content::changed("seo", "updated", 0, None).await?;

    Ok(Json(json!({ "data": settings })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Analysis {
    /// The entry being edited. Left out for one that is not saved yet.
    id: Option<u64>,
    post_type: Option<String>,
    parent_id: Option<u64>,
    language: Option<String>,
    title: Option<String>,
    slug: Option<String>,
    content: Option<String>,
    excerpt: Option<String>,
    featured_media_id: Option<u64>,
    #[serde(default)]
    seo: Value,
}

/// Scores unsaved content and works out how it would look in search results
/// and when shared, so an editor sees both while typing.
pub async fn analyze(Valid(input): Valid<Analysis>) -> laravel::Result<Json<Value>> {
    let seo = super::submitted::<EntrySeo>(&input.seo).unwrap_or_default().cleaned();
    let title = input.title.as_deref().unwrap_or_default();
    let slug = input.slug.as_deref().unwrap_or_default();
    let content = input.content.as_deref().unwrap_or_default();

    Ok(Json(json!({
        "data": seo::analyze(title, slug, content, &seo),
        "preview": preview(&input, &seo).await?,
    })))
}

async fn preview(input: &Analysis, seo: &EntrySeo) -> laravel::Result<Value> {
    let presenter = Presenter::load(true).await?;
    let settings: SeoSettings = Setting::read(SeoSettings::KEY).await?;
    let entry = match input.id {
        Some(id) => Entry::find(id).await?,
        None => None,
    };
    let title = input.title.as_deref().unwrap_or_default();
    let slug = match input.slug.as_deref().unwrap_or_default().ascii().slug() {
        slug if slug.is_empty() => title.ascii().slug(),
        slug => slug,
    };

    let path = match &entry {
        Some(entry) => {
            let path = presenter.public_path(entry);

            match path.rsplit_once('/') {
                Some((parent, last)) if last == entry.slug && slug != entry.slug => format!("{parent}/{slug}"),
                _ => path,
            }
        }
        None => {
            let post_type = input
                .post_type
                .as_deref()
                .and_then(|slug| presenter.post_types.get(slug));
            let parent = match input.parent_id {
                Some(id) => Entry::find(id).await?,
                None => None,
            };

            match post_type {
                Some(post_type) => path_for(
                    post_type,
                    &slug,
                    parent.as_ref(),
                    &presenter.languages.prefix(input.language.as_deref()),
                ),
                None => format!("/{slug}"),
            }
        }
    };

    let post_type = entry
        .as_ref()
        .map(|entry| entry.post_type.as_str())
        .or(input.post_type.as_deref())
        .unwrap_or_default();
    let meta = seo::meta(
        &seo::Page {
            title,
            excerpt: input.excerpt.as_deref(),
            content: input.content.as_deref().unwrap_or_default(),
            post_type,
            path,
            is_front_page: input.id.is_some() && presenter.general.front_page_id == input.id,
            featured_media_id: input.featured_media_id,
            seo,
        },
        &presenter.general,
        &settings,
    );

    let mut images = Vec::new();
    for id in [meta.image_id, meta.twitter_image_id] {
        images.push(match id {
            Some(id) => match Media::find(id).await? {
                Some(media) => Some(media_json(&media).await?),
                None => None,
            },
            None => None,
        });
    }
    let twitter_image = images.pop().flatten();
    let image = images.pop().flatten();

    Ok(json!({
        "title": meta.title,
        "description": meta.description,
        "url": meta.url,
        "canonical": meta.canonical,
        "automatic_canonical": meta.url,
        "site_name": presenter.general.site_name,
        "og": { "title": meta.og_title, "description": meta.og_description, "image": image },
        "twitter": {
            "card": settings.twitter_card,
            "title": meta.twitter_title,
            "description": meta.twitter_description,
            "image": twitter_image,
        },
    }))
}

pub async fn redirects(Query(listing): Query<Listing>) -> laravel::Result<Json<Value>> {
    let mut query = UrlRedirect::query();

    if let Some(search) = &listing.search {
        query = query.filter(UrlRedirect::source.contains(search) | UrlRedirect::destination.contains(search));
    }

    let total = query.clone().count().await?;
    let redirects = query
        .order_by(UrlRedirect::id.desc())
        .limit(u64::from(listing.per_page))
        .offset(listing.offset())
        .get()
        .await?;

    Ok(Json(json!({ "data": redirects, "meta": listing.meta(total) })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct RedirectInput {
    #[validate(required, max_length(2048))]
    source: String,
    #[validate(required, max_length(2048))]
    destination: String,
    status_code: Option<i32>,
    #[serde(default)]
    is_regex: bool,
    active: Option<bool>,
}

impl RedirectInput {
    /// Plain sources are stored as normalized paths. Patterns must compile.
    fn source(&self) -> laravel::Result<String> {
        if self
            .status_code
            .is_some_and(|code| ![301, 302, 307, 308, 410, 451].contains(&code))
        {
            invalid!(status_code => "Choose 301, 302, 307, 308, 410, or 451.");
        }

        if !self.is_regex {
            return Ok(normalize_path(&self.source));
        }

        if Regex::new(&self.source).is_err() {
            invalid!(source => "This is not a valid regular expression.");
        }

        Ok(self.source.clone())
    }
}

pub async fn store_redirect(Valid(input): Valid<RedirectInput>) -> laravel::Result<Created<UrlRedirect>> {
    let source = input.source()?;

    if UrlRedirect::query()
        .filter(UrlRedirect::source.eq(&source))
        .exists()
        .await?
    {
        invalid!(source => "A redirect from this source already exists.");
    }

    let redirect = create!(UrlRedirect {
        source,
        destination: &input.destination,
        status_code: input.status_code.unwrap_or(301),
        is_regex: input.is_regex,
        active: input.active.unwrap_or(true),
    })
    .await?;

    content::changed("redirect", "created", redirect.id, None).await?;

    Ok(Created(redirect))
}

pub async fn update_redirect(
    Params(id): Params<u64>,
    Valid(input): Valid<RedirectInput>,
) -> laravel::Result<Json<Value>> {
    let mut redirect = UrlRedirect::find_or_fail(id).await?;
    let source = input.source()?;

    if UrlRedirect::query()
        .filter(UrlRedirect::source.eq(&source))
        .filter(UrlRedirect::id.ne(id))
        .exists()
        .await?
    {
        invalid!(source => "A redirect from this source already exists.");
    }

    update!(redirect {
        source,
        destination: &input.destination,
        status_code: input.status_code.unwrap_or(301),
        is_regex: input.is_regex,
        active: input.active.unwrap_or(true),
    })
    .await?;

    content::changed("redirect", "updated", redirect.id, None).await?;

    Ok(Json(json!({ "data": redirect })))
}

pub async fn destroy_redirect(Params(id): Params<u64>) -> laravel::Result<NoContent> {
    UrlRedirect::find_or_fail(id).await?.delete().await?;

    content::changed("redirect", "deleted", id, None).await?;

    Ok(NoContent)
}
