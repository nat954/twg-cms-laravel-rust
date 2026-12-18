//! Moving an administrator from one site's admin to another's. The sites are
//! on different domains with different users, so the move carries a
//! short-lived pass that the destination trades for a session.

use laravel::crypt;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::cms::{access, sites};
use crate::models::User;

/// Set in the session of someone who arrived through a pass.
pub const NETWORK_SESSION: &str = "network_admin";

const PASS_LIFETIME_SECONDS: i64 = 60;

#[derive(Serialize, Deserialize)]
pub struct Pass {
    /// The destination's slug. Empty for the first site.
    pub site: String,
    pub name: String,
    pub email: String,
    pub expires_at: i64,
}

/// Whether this request may move between sites: it manages them from the
/// first site, or it came from there through a pass.
pub async fn may_switch(user: &User, request: &Request) -> laravel::Result<bool> {
    if !sites::managed().await? {
        return Ok(false);
    }

    if sites::is_primary() {
        return access::can(user, "sites.manage").await;
    }

    Ok(request
        .session()
        .ok()
        .and_then(|session| session.get::<bool>(NETWORK_SESSION))
        .unwrap_or(false))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Visit {
    /// The slug of the site to open. Leave empty for the first site.
    site: Option<String>,
}

/// Answers with a link that signs the caller in to another site's admin.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<Visit>,
) -> laravel::Result<Json<Value>> {
    let (visit, request) = input.into_parts();

    laravel::abort_unless(may_switch(&user, &request).await?, 403)?;

    let slug = visit.site.clone().unwrap_or_default();
    let origin = request.origin();

    let address = if slug.is_empty() {
        laravel::config().app.url.trim_end_matches('/').to_owned()
    } else {
        let registry = sites::registry().await?;
        let Some(site) = registry.iter().find(|site| site.slug == slug && site.active) else {
            invalid!(site => "There is no active site with this slug.");
        };
        let Some(domain) = site.domains.first() else {
            invalid!(site => "This site has no domain yet.");
        };

        // The destination is reached the way this site was: same scheme, same port.
        let (scheme, host) = origin.split_once("://").unwrap_or(("https", origin.as_str()));
        let port = host
            .rsplit_once(':')
            .map(|(_, port)| format!(":{port}"))
            .unwrap_or_default();

        format!("{scheme}://{domain}{port}")
    };

    let pass = crypt::encrypt_string(&serde_json::to_string(&Pass {
        site: slug,
        name: user.name.clone(),
        email: user.email.clone(),
        expires_at: laravel::now().timestamp().as_second() + PASS_LIFETIME_SECONDS,
    })?)?;

    Ok(Json(
        json!({ "url": format!("{address}/admin/switch?pass={}", query_safe(&pass)) }),
    ))
}

/// Percent-encodes everything that could be misread in a query string.
fn query_safe(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => char::from(byte).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}
