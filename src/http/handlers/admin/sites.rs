//! The other websites this install serves. Only the first site manages them.

use laravel::http::NoContent;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::cms::sites::{self, NewSite, Sites};
use crate::models::Site;

pub async fn index() -> laravel::Result<Json<Value>> {
    laravel::abort_unless(sites::is_primary() && sites::managed().await?, 404)?;

    Ok(Json(
        json!({ "data": Site::query().filter(Site::environment_of.is_null()).order_by(Site::name).get().await? }),
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewSiteInput {
    #[validate(required, max_length(120))]
    name: String,
    #[validate(max_length(40))]
    slug: Option<String>,
    #[serde(default)]
    domains: Vec<String>,
    #[validate(max_length(255), url)]
    frontend_url: Option<String>,
    #[validate(required, max_length(120))]
    admin_name: String,
    #[validate(required, email, max_length(255))]
    admin_email: String,
    #[validate(required, min_length(12), max_length(200))]
    admin_password: String,
}

pub async fn store(Valid(input): Valid<NewSiteInput>) -> laravel::Result<(StatusCode, Json<Value>)> {
    laravel::abort_unless(sites::is_primary() && sites::managed().await?, 404)?;

    if input.domains.iter().all(|domain| domain.trim().is_empty()) {
        invalid!(domains => "Give the site at least one domain.");
    }

    let site = sites::create(NewSite {
        slug: input
            .slug
            .clone()
            .unwrap_or_else(|| input.name.ascii().slug().replace('-', "_")),
        name: input.name.clone(),
        domains: input.domains.clone(),
        frontend_url: input.frontend_url.clone(),
        admin_name: input.admin_name.clone(),
        admin_email: input.admin_email.clone(),
        admin_password: input.admin_password.clone(),
    })
    .await?;

    Ok((StatusCode::CREATED, Json(json!({ "data": site }))))
}

#[laravel::input]
#[validate(authenticated)]
pub struct SiteInput {
    #[validate(required, max_length(120))]
    name: String,
    #[serde(default)]
    domains: Vec<String>,
    #[validate(max_length(255), url)]
    frontend_url: Option<String>,
    active: Option<bool>,
}

pub async fn update(mut site: Site, Valid(input): Valid<SiteInput>) -> laravel::Result<Json<Value>> {
    laravel::abort_unless(sites::is_primary() && sites::managed().await?, 404)?;
    laravel::abort_if(site.is_environment(), 404)?;

    let domains = sites::claim_domains(&input.domains, Some(site.id)).await?;
    if domains.is_empty() {
        invalid!(domains => "Give the site at least one domain.");
    }

    update!(site {
        name: &input.name,
        domains,
        frontend_url: input.frontend_url.clone(),
        active: input.active.unwrap_or(site.active),
    })
    .await?;

    laravel::resolve::<Sites>().await?.forget();

    Ok(Json(json!({ "data": site })))
}

#[laravel::query]
pub struct Removal {
    /// The site's slug again, to show the caller means it.
    confirm: Option<String>,
}

/// Deletes a site with all of its content, users, and settings.
pub async fn destroy(site: Site, Query(removal): Query<Removal>) -> laravel::Result<NoContent> {
    laravel::abort_unless(sites::is_primary() && sites::managed().await?, 404)?;
    laravel::abort_if(site.is_environment(), 404)?;

    if removal.confirm.as_deref() != Some(site.slug.as_str()) {
        invalid!(confirm => "Repeat the site's slug to delete it.");
    }

    sites::destroy(site).await?;

    Ok(NoContent)
}
