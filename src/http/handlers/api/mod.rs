//! The content API a site's frontend reads from.

pub mod auth;
pub mod entries;
pub mod media;
pub mod menus;
pub mod options;
pub mod paths;
pub mod seo;
pub mod site;

use laravel::auth::Auth;

use crate::cms::access;
use crate::models::User;

/// Whether this request may see drafts: it asked to, and its user is allowed.
pub(crate) async fn previewing(auth: &Auth<User>, asked: bool) -> laravel::Result<bool> {
    if !asked {
        return Ok(false);
    }

    match auth.user().await? {
        Some(user) => access::can(&user, "entries.read_private").await,
        None => Ok(false),
    }
}
