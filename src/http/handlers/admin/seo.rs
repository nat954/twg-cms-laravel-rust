use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use regex::Regex;
use serde_json::{Value, json};

use super::Listing;
use crate::cms::content::{self, normalize_path};
use crate::cms::seo::{self, EntrySeo, SeoSettings};
use crate::models::{Redirect as UrlRedirect, Setting};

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
    title: Option<String>,
    slug: Option<String>,
    content: Option<String>,
    #[serde(default)]
    seo: Value,
}

/// Scores unsaved content, so an editor sees advice while typing.
pub async fn analyze(Valid(input): Valid<Analysis>) -> Json<Value> {
    let seo: EntrySeo = super::submitted(&input.seo).unwrap_or_default();

    Json(json!({ "data": seo::analyze(
        input.title.as_deref().unwrap_or_default(),
        input.slug.as_deref().unwrap_or_default(),
        input.content.as_deref().unwrap_or_default(),
        &seo,
    ) }))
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
