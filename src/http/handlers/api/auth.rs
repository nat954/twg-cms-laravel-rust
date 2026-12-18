//! Signing in from a frontend. A login returns a bearer token for later requests.

use laravel::hash::{self, Password};
use laravel::http::NoContent;
use laravel::model::create;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::Timestamp;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use crate::cms::access::{self, AccessCache};
use crate::cms::content::Presenter;
use crate::cms::settings::General;
use crate::cms::{captcha, security};
use crate::models::{ApiToken, Surface, TokenKind, User};

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[validate(max_length(255))]
    device_name: Option<String>,
    captcha_token: Option<String>,
}

pub async fn login(login: ValidRequest<Login>) -> laravel::Result<Json<Value>> {
    let ip = login.request().ip();
    let key = format!("api-login:{}|{ip}", login.email);

    security::ensure_unlocked(ip, &login.email).await?;
    rate_limit::attempt(&key, Limit::per_minute(20)).await??;
    captcha::verify(
        Surface::Frontend,
        captcha::token(login.request(), login.captcha_token.as_deref()),
        ip,
    )
    .await?;

    let user = User::first_where(User::email.eq(&login.email)).await?;

    let Some(user) = verified(user, &login.password).await else {
        if let Some(lockout) = security::record_failure(ip, &login.email, Surface::Frontend).await? {
            invalid!(email => security::locked_message(&lockout));
        }

        invalid!(email => "These credentials do not match our records.");
    };

    if !user.is_active() {
        invalid!(email => "This account has been suspended.");
    }

    rate_limit::clear(&key).await?;
    security::clear_failures(ip, &login.email).await?;

    respond_with_token(user, login.device_name.as_deref()).await
}

/// Checks the password even when no user matched, so a miss takes as long as a wrong password.
async fn verified(user: Option<User>, password: &Password) -> Option<User> {
    match user {
        Some(user) => hash::check(password, &user.password).await.then_some(user),
        None => {
            let _ = hash::make(password).await;

            None
        }
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct Registration {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
    #[validate(max_length(255))]
    device_name: Option<String>,
    captcha_token: Option<String>,
}

pub async fn register(form: ValidRequest<Registration>) -> laravel::Result<Json<Value>> {
    let general = General::read().await?;

    laravel::abort_unless(general.registration_enabled, 403)?;

    captcha::verify(
        Surface::Frontend,
        captcha::token(form.request(), form.captcha_token.as_deref()),
        form.request().ip(),
    )
    .await?;

    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
        role: &general.default_role,
    })
    .await?;

    respond_with_token(user, form.device_name.as_deref()).await
}

pub async fn me(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "data": profile(&user).await? })))
}

/// Revokes the token this request was made with.
pub async fn logout(request: Request) -> laravel::Result<NoContent> {
    if let Some(token) = request.extension::<ApiToken>().cloned() {
        token.delete().await?;

        laravel::resolve::<AccessCache>().await?.forget_tokens();
    }

    Ok(NoContent)
}

async fn respond_with_token(user: User, device_name: Option<&str>) -> laravel::Result<Json<Value>> {
    let expires_at: Timestamp = (laravel::now() + 30.days()).timestamp();
    let issued = access::issue_token(
        &user,
        device_name.unwrap_or("login"),
        TokenKind::User,
        vec!["*".to_owned()],
        Some(expires_at),
    )
    .await?;

    Ok(Json(json!({
        "token": issued.plain,
        "token_type": "Bearer",
        "expires_at": issued.token.expires_at,
        "user": profile(&user).await?,
    })))
}

async fn profile(user: &User) -> laravel::Result<Value> {
    let cache = laravel::resolve::<AccessCache>().await?;
    let mut capabilities: Vec<String> = cache.capabilities(&user.role).await?.iter().cloned().collect();
    capabilities.sort();

    Ok(json!({
        "id": user.id,
        "name": user.name,
        "email": user.email,
        "role": user.role,
        "capabilities": capabilities,
        "fields": Presenter::load(false).await?.user_fields(user).await?,
    }))
}
