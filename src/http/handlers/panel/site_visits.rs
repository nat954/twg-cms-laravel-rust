use laravel::auth::Auth;
use laravel::crypt;
use laravel::model::create;
use laravel::prelude::*;

use crate::cms::sites;
use crate::http::handlers::admin::site_visits::{NETWORK_SESSION, Pass};
use crate::models::User;

#[laravel::query]
pub struct Arrival {
    pass: String,
}

/// Trades a pass from another site's admin for a session here. The visitor
/// signs in as the user with their email, who is created as an administrator
/// on a first visit.
pub async fn show(auth: Auth<User>, session: Session, Query(arrival): Query<Arrival>) -> laravel::Result<Redirect> {
    let pass = crypt::decrypt_string(&arrival.pass)
        .ok()
        .and_then(|pass| serde_json::from_str::<Pass>(&pass).ok())
        .filter(|pass| pass.site == sites::current() && pass.expires_at >= laravel::now().timestamp().as_second());

    let Some(pass) = pass else {
        return Err(laravel::abort_with(403, "This link has expired. Switch sites again."));
    };

    let user = match User::first_where(User::email.eq(&pass.email)).await? {
        Some(user) => user,
        None => {
            create!(User {
                name: &pass.name,
                email: &pass.email,
                password: laravel::str::random(48).as_str(),
                role: "administrator",
                email_verified_at: laravel::now(),
            })
            .await?
        }
    };

    laravel::abort_unless(user.is_active(), 403)?;

    auth.login(&user).await?;
    session.put(NETWORK_SESSION, true);

    Ok(Redirect::to("/admin"))
}
