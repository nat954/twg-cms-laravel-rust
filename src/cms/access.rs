//! Who may do what: capabilities, the roles that grant them, and the API
//! tokens that carry a user's identity on stateless requests.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::cms::sites;
use crate::models::{ApiToken, Role, TokenKind, User};

/// Every capability a role can grant. `*` grants them all.
pub const CAPABILITIES: &[(&str, &str)] = &[
    ("admin.access", "Sign in to the admin"),
    ("sites.manage", "Add and remove the other websites on this install"),
    ("entries.view", "List and open entries in the admin"),
    ("entries.create", "Create entries"),
    ("entries.edit", "Edit their own entries"),
    ("entries.edit_others", "Edit entries written by others"),
    ("entries.publish", "Publish entries"),
    ("entries.delete", "Delete their own entries"),
    ("entries.delete_others", "Delete entries written by others"),
    (
        "entries.read_private",
        "Read drafts and private entries through the API",
    ),
    ("terms.manage", "Manage categories, tags, and other terms"),
    ("media.view", "Browse the media library"),
    ("media.upload", "Upload media"),
    ("media.delete", "Delete media"),
    ("menus.manage", "Manage menus"),
    ("post_types.manage", "Manage custom post types"),
    ("fields.manage", "Manage field groups"),
    ("options.manage", "Edit options pages"),
    ("forms.manage", "Build and edit forms"),
    ("forms.entries", "Read, export and delete form entries"),
    ("seo.manage", "Manage SEO settings and redirects"),
    ("users.view", "List users"),
    ("users.manage", "Create, edit, and delete users"),
    ("roles.manage", "Manage roles and their capabilities"),
    ("tokens.manage", "Manage every user's API tokens and keys"),
    ("settings.manage", "Manage site settings and the cache"),
    (
        "agent.use",
        "Use the AI assistant, and connect AI tools to the site over MCP",
    ),
];

pub struct DefaultRole {
    pub slug: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub capabilities: &'static [&'static str],
}

pub const DEFAULT_ROLES: &[DefaultRole] = &[
    DefaultRole {
        slug: "administrator",
        name: "Administrator",
        description: "Full access to everything.",
        capabilities: &["*"],
    },
    DefaultRole {
        slug: "editor",
        name: "Editor",
        description: "Publishes and manages all content, menus, media, and SEO.",
        capabilities: &[
            "admin.access",
            "entries.view",
            "entries.create",
            "entries.edit",
            "entries.edit_others",
            "entries.publish",
            "entries.delete",
            "entries.delete_others",
            "entries.read_private",
            "terms.manage",
            "media.view",
            "media.upload",
            "media.delete",
            "menus.manage",
            "options.manage",
            "forms.manage",
            "forms.entries",
            "seo.manage",
        ],
    },
    DefaultRole {
        slug: "author",
        name: "Author",
        description: "Writes and publishes their own entries.",
        capabilities: &[
            "admin.access",
            "entries.view",
            "entries.create",
            "entries.edit",
            "entries.publish",
            "entries.delete",
            "media.view",
            "media.upload",
        ],
    },
    DefaultRole {
        slug: "contributor",
        name: "Contributor",
        description: "Writes their own entries but cannot publish them.",
        capabilities: &[
            "admin.access",
            "entries.view",
            "entries.create",
            "entries.edit",
            "entries.delete",
            "media.view",
        ],
    },
    DefaultRole {
        slug: "subscriber",
        name: "Subscriber",
        description: "Signs in on the frontend. No admin access.",
        capabilities: &[],
    },
];

pub fn is_known_capability(capability: &str) -> bool {
    capability == "*" || CAPABILITIES.iter().any(|(name, _)| *name == capability)
}

const TOKEN_PREFIX: &str = "twg_";
const TOKEN_CACHE_LIFETIME: Duration = Duration::from_secs(60);

type Capabilities = Arc<HashSet<String>>;

/// Keeps roles and recently used tokens in memory, so a request with a token
/// usually authenticates without touching the database.
#[derive(Default)]
pub struct AccessCache {
    /// Each site's roles, by the site's slug.
    roles: RwLock<HashMap<String, Arc<HashMap<String, Capabilities>>>>,
    tokens: RwLock<HashMap<String, CachedToken>>,
}

struct CachedToken {
    user: User,
    token: ApiToken,
    cached_at: Instant,
}

#[singleton]
async fn access_cache() -> laravel::Result<AccessCache> {
    Ok(AccessCache::default())
}

impl AccessCache {
    pub async fn capabilities(&self, role: &str) -> laravel::Result<Capabilities> {
        let site = sites::current();
        let cached = self.roles.read().expect("roles lock").get(&site).cloned();

        let roles = match cached {
            Some(roles) => roles,
            None => {
                let roles: HashMap<String, Capabilities> = Role::all()
                    .await?
                    .into_iter()
                    .map(|role| (role.slug, Arc::new(role.capabilities.iter().cloned().collect())))
                    .collect();
                let roles = Arc::new(roles);

                self.roles.write().expect("roles lock").insert(site, roles.clone());

                roles
            }
        };

        Ok(roles.get(role).cloned().unwrap_or_default())
    }

    pub fn forget_roles(&self) {
        self.roles.write().expect("roles lock").remove(&sites::current());
    }

    pub fn forget_tokens(&self) {
        self.tokens.write().expect("tokens lock").clear();
    }

    async fn authenticate(&self, plain: &str) -> laravel::Result<Option<(User, ApiToken)>> {
        if !plain.starts_with(TOKEN_PREFIX) {
            return Ok(None);
        }

        // A token only opens the site it was issued on.
        let hash = format!("{}:{}", sites::current(), hash_token(plain));
        let stored_hash = hash_token(plain);

        if let Some(cached) = self.tokens.read().expect("tokens lock").get(&hash)
            && cached.cached_at.elapsed() < TOKEN_CACHE_LIFETIME
        {
            if cached.token.is_expired() {
                return Ok(None);
            }

            return Ok(Some((cached.user.clone(), cached.token.clone())));
        }

        let Some(mut token) = ApiToken::first_where(ApiToken::token_hash.eq(&stored_hash)).await? else {
            return Ok(None);
        };

        if token.is_expired() {
            return Ok(None);
        }

        let Some(user) = User::find(token.user_id).await?.filter(User::is_active) else {
            return Ok(None);
        };

        update!(token {
            last_used_at: laravel::now()
        })
        .await?;

        self.tokens.write().expect("tokens lock").insert(
            hash,
            CachedToken {
                user: user.clone(),
                token: token.clone(),
                cached_at: Instant::now(),
            },
        );

        Ok(Some((user, token)))
    }
}

/// Marks a request the application makes to its own management API on a
/// user's behalf, as the assistant's tools do. Only code inside the
/// application can attach one, so it stands in for a token.
#[derive(Clone)]
pub struct ActingAs(pub User);

/// Authenticates `Authorization: Bearer twg_...` requests. The matched token
/// is left in the request's extensions for the middleware that checks abilities.
#[singleton]
pub struct ApiTokens;

impl RequestGuard for ApiTokens {
    type User = User;

    async fn user(&self, request: &mut Request) -> laravel::Result<Option<User>> {
        if let Some(ActingAs(user)) = request.extension::<ActingAs>() {
            return Ok(Some(user.clone()).filter(User::is_active));
        }

        let Some(plain) = request.bearer_token().map(str::to_owned) else {
            return Ok(None);
        };

        let cache = laravel::resolve::<AccessCache>().await?;

        let Some((user, token)) = cache.authenticate(&plain).await? else {
            return Err(laravel::abort_with(401, "The API token is invalid or has expired.")
                .with_header("www-authenticate", "Bearer"));
        };

        request.extensions_mut().insert(token);

        Ok(Some(user))
    }
}

pub async fn can(user: &User, capability: &str) -> laravel::Result<bool> {
    if !user.is_active() {
        return Ok(false);
    }

    let granted = laravel::resolve::<AccessCache>()
        .await?
        .capabilities(&user.role)
        .await?;

    Ok(granted.contains("*") || granted.contains(capability))
}

pub async fn authorize(user: &User, capability: &str) -> laravel::Result<()> {
    laravel::abort_unless(can(user, capability).await?, 403)
}

/// A new token's plain text, shown to its owner once, and its stored record.
pub struct IssuedToken {
    pub plain: String,
    pub token: ApiToken,
}

pub async fn issue_token(
    user: &User,
    name: &str,
    kind: TokenKind,
    abilities: Vec<String>,
    expires_at: Option<Timestamp>,
) -> laravel::Result<IssuedToken> {
    let plain = format!("{TOKEN_PREFIX}{}", laravel::str::random(48));

    let token = create!(ApiToken {
        user_id: user.id,
        name,
        kind,
        token_hash: hash_token(&plain),
        abilities,
        expires_at,
    })
    .await?;

    Ok(IssuedToken { plain, token })
}

fn hash_token(plain: &str) -> String {
    hex::encode(Sha256::digest(plain.as_bytes()))
}
