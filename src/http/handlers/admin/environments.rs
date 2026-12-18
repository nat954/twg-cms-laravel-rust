//! A site's environments: copies of it to test in, such as a staging. They
//! are managed from the site they copy.

use laravel::http::NoContent;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::cms::environments::{self, NewEnvironment};
use crate::cms::sites::{self, Sites};
use crate::models::Site;

/// Finds one of the current site's environments. Environments do not manage
/// each other, so from inside one there is nothing to find.
pub(super) async fn managed(slug: &str) -> laravel::Result<Site> {
    laravel::abort_if(sites::environment_of().is_some(), 404)?;

    environments::find(slug).await?.or_abort(404)
}

pub async fn index() -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "data": environments::overview().await? })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewEnvironmentInput {
    #[validate(required, max_length(30))]
    name: String,
    #[serde(default)]
    domains: Vec<String>,
    #[validate(max_length(255), url)]
    frontend_url: Option<String>,
}

pub async fn store(Valid(input): Valid<NewEnvironmentInput>) -> laravel::Result<(StatusCode, Json<Value>)> {
    laravel::abort_if(sites::environment_of().is_some(), 404)?;

    if input.domains.iter().all(|domain| domain.trim().is_empty()) {
        invalid!(domains => "Give the environment at least one domain.");
    }

    let environment = Box::pin(environments::create(NewEnvironment {
        name: input.name.trim().to_owned(),
        domains: input.domains.clone(),
        frontend_url: input.frontend_url.clone(),
    }))
    .await?;

    Ok((StatusCode::CREATED, Json(json!({ "data": environment }))))
}

#[laravel::input]
#[validate(authenticated)]
pub struct EnvironmentInput {
    #[validate(required, max_length(30))]
    name: String,
    #[serde(default)]
    domains: Vec<String>,
    #[validate(max_length(255), url)]
    frontend_url: Option<String>,
    active: Option<bool>,
}

pub async fn update(
    Params(slug): Params<String>,
    Valid(input): Valid<EnvironmentInput>,
) -> laravel::Result<Json<Value>> {
    let mut environment = managed(&slug).await?;

    let environment = sites::on_registry(async {
        let domains = sites::claim_domains(&input.domains, Some(environment.id)).await?;
        if domains.is_empty() {
            invalid!(domains => "Give the environment at least one domain.");
        }

        update!(environment {
            name: input.name.trim(),
            domains,
            frontend_url: input.frontend_url.clone(),
            active: input.active.unwrap_or(environment.active),
        })
        .await?;

        Ok(environment)
    })
    .await?;

    laravel::resolve::<Sites>().await?.forget();

    Ok(Json(json!({ "data": environment })))
}

/// Deletes an environment with its content and users. The site it copies is untouched.
pub async fn destroy(Params(slug): Params<String>) -> laravel::Result<NoContent> {
    Box::pin(environments::destroy(managed(&slug).await?)).await?;

    Ok(NoContent)
}
