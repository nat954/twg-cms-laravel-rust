//! The lockout log, manual blocks, and unblocking.

use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::Listing;
use crate::models::{Lockout, User};

#[laravel::query]
pub struct Filter {
    /// Only lockouts that still block someone.
    #[serde(default)]
    pub active: bool,
}

pub async fn index(Query(listing): Query<Listing>, Query(filter): Query<Filter>) -> laravel::Result<Json<Value>> {
    let mut query = Lockout::query();

    if filter.active {
        query = query
            .filter(Lockout::released_at.is_null())
            .filter(Lockout::expires_at.is_null() | Lockout::expires_at.gt(laravel::now().timestamp()));
    }
    if let Some(search) = &listing.search {
        query = query.filter(Lockout::ip.contains(search) | Lockout::login.contains(search));
    }

    let total = query.clone().count().await?;
    let lockouts = query
        .order_by(Lockout::id.desc())
        .limit(u64::from(listing.per_page))
        .offset(listing.offset())
        .get()
        .await?;

    Ok(Json(json!({
        "data": lockouts.iter().map(presented).collect::<Vec<_>>(),
        "meta": listing.meta(total),
    })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Block {
    #[validate(ip)]
    ip: Option<String>,
    #[transform(lowercase)]
    #[validate(max_length(255))]
    login: Option<String>,
    #[validate(max_length(255))]
    reason: Option<String>,
    /// How long the block lasts. Without it, it lasts until someone releases it.
    #[validate(min_value(1), max_value(525_600))]
    minutes: Option<u32>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(block): Valid<Block>,
) -> laravel::Result<Created<Value>> {
    let ip = block.ip.as_deref().map(str::trim).filter(|ip| !ip.is_empty());
    let login = block.login.as_deref().map(str::trim).filter(|login| !login.is_empty());

    if ip.is_none() && login.is_none() {
        invalid!(ip => "Block an IP address, a login, or both.");
    }

    let lockout = create!(Lockout {
        ip,
        login,
        reason: block
            .reason
            .as_deref()
            .filter(|reason| !reason.trim().is_empty())
            .map_or_else(|| format!("Blocked by {}", user.email), str::to_owned),
        expires_at: block
            .minutes
            .map(|minutes| (laravel::now() + i64::from(minutes).minutes()).timestamp()),
    })
    .await?;

    Ok(Created(presented(&lockout)))
}

/// Unblocks. The lockout stays in the log, marked as released.
pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<NoContent> {
    let mut lockout = Lockout::find_or_fail(id).await?;

    if lockout.released_at.is_none() {
        update!(lockout {
            released_at: laravel::now().timestamp(),
            released_by: &user.email,
        })
        .await?;
    }

    Ok(NoContent)
}

fn presented(lockout: &Lockout) -> Value {
    let mut value = json!(lockout);
    value["active"] = json!(lockout.is_active());

    value
}
