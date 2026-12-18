mod handle_inertia_requests;
mod management_api;

use laravel::auth::Auth;
use laravel::config::Section;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;
pub use management_api::{ManagementApi, ProvideManagementApi};

use crate::cms::access;
use crate::cms::sites::{self, Sites};
use crate::config::cms::Cms;
use crate::models::{ApiToken, User};

/// Points the whole request at the site its domain belongs to. A domain no
/// site claims reaches the first site.
#[middleware]
pub async fn serve_site(request: Request, next: Next) -> laravel::Result<Response> {
    let host = request.host().to_lowercase();
    let host = host.split(':').next().unwrap_or_default();

    let Some(site) = laravel::resolve::<Sites>().await?.for_host(host).await? else {
        return Ok(next.run(request).await);
    };

    if !site.active {
        return Err(laravel::abort_with(503, "This site is switched off."));
    }

    sites::within(site, next.run(request)).await
}

/// Lets a request through when its user's role grants the capability. A
/// request authenticated by an API key also needs the key's `admin` ability.
#[middleware]
pub async fn can(
    auth: Auth<User>,
    request: Request,
    next: Next,
    capability: &'static str,
) -> laravel::Result<Response> {
    let user = auth.user().await?.or_abort(401)?;

    if let Some(token) = request.extension::<ApiToken>() {
        laravel::abort_unless(token.allows("admin"), 403)?;
    }

    access::authorize(&user, capability).await?;

    Ok(next.run(request).await)
}

/// Guards the content API. Unless `CMS_PUBLIC_API` is on, a request needs a
/// token that may read content: a signed-in user's, or a key with `content:read`.
#[middleware]
pub async fn content_access(config: Section<Cms>, request: Request, next: Next) -> laravel::Result<Response> {
    match request.extension::<ApiToken>() {
        Some(token) => laravel::abort_unless(token.allows("content:read"), 403)?,
        None if config.public_api => {}
        None => {
            return Err(laravel::abort_with(401, "An API key is required to read content.")
                .with_header("www-authenticate", "Bearer"));
        }
    }

    Ok(next.run(request).await)
}
