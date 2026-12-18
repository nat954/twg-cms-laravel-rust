use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::Limit;
use laravel::validation::{ValidRequest, invalid};

use crate::cms::security::{self, Security};
use crate::cms::{access, captcha};
use crate::models::{Surface, User};

#[laravel::auth::page(login)]
pub async fn create() -> laravel::Result<Page> {
    let security = Security::read().await?;

    Ok(inertia::render(
        "Admin/Login",
        props! { captcha => security.captcha.widget(Surface::Admin) },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct Credentials {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
    captcha_token: Option<String>,
}

pub async fn store(auth: Auth<User>, form: ValidRequest<Credentials>) -> laravel::Result<Redirect> {
    let ip = form.request().ip();

    security::ensure_unlocked(ip, &form.email).await?;
    captcha::verify(Surface::Admin, form.captcha_token.as_deref(), ip).await?;

    let attempt = auth
        .attempt(&form.email, &form.password)
        .remember(form.remember)
        .throttle(Limit::per_minute(20))
        .await;

    let user = match attempt {
        Ok(user) => user,
        Err(error) => {
            if let Some(lockout) = security::record_failure(ip, &form.email, Surface::Admin).await? {
                invalid!(email => security::locked_message(&lockout));
            }

            return Err(error);
        }
    };

    security::clear_failures(ip, &form.email).await?;

    if !access::can(&user, "admin.access").await? {
        auth.logout().await?;

        invalid!(email => "This account cannot sign in to the admin.");
    }

    Ok(Redirect::intended(super::show, ()))
}

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;

    inertia.clear_history();

    Ok(Redirect::route(create, ()))
}
