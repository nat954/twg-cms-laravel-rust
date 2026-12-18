//! The content API a site's frontend reads from.

pub mod auth;
pub mod entries;
pub mod events;
pub mod forms;
pub mod mcp;
pub mod media;
pub mod menus;
pub mod options;
pub mod paths;
pub mod seo;
pub mod site;
pub mod terms;

use laravel::auth::Auth;
use laravel::prelude::*;

use crate::cms::access;
use crate::models::{ApiToken, User};

/// Whether this request may see drafts: it asked to, its token allows
/// previews, and its user may read private entries.
pub(crate) async fn previewing(auth: &Auth<User>, request: &Request, asked: bool) -> laravel::Result<bool> {
    if !asked
        || !request
            .extension::<ApiToken>()
            .is_some_and(|token| token.allows("content:preview"))
    {
        return Ok(false);
    }

    match auth.user().await? {
        Some(user) => access::can(&user, "entries.read_private").await,
        None => Ok(false),
    }
}
