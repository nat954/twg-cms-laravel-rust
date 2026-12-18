use laravel::console::{Console, command};
use laravel::model::update;

use crate::cms::captcha::Provider;
use crate::cms::security::Security;
use crate::models::{Lockout, Setting};

/// Release lockouts, for when every administrator is locked out of the admin.
///
/// Without options, releases every active lockout.
#[command("security:unlock")]
pub async fn unlock(
    /// Only release lockouts on this IP address.
    #[arg(long)]
    ip: Option<String>,
    /// Only release lockouts on this login (email address).
    #[arg(long)]
    login: Option<String>,
    /// Also turn the captcha off, in case its keys are wrong.
    #[arg(long)]
    disable_captcha: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let mut query = Lockout::query().filter(Lockout::released_at.is_null());

    if let Some(ip) = &ip {
        query = query.filter(Lockout::ip.eq(ip.trim()));
    }
    if let Some(login) = &login {
        query = query.filter(Lockout::login.eq(login.trim().to_lowercase()));
    }

    let mut released = 0;
    for mut lockout in query.get().await? {
        if lockout.is_active() {
            released += 1;
        }

        update!(lockout {
            released_at: laravel::now().timestamp(),
            released_by: "security:unlock",
        })
        .await?;
    }

    console.info(format!(
        "Released {released} active lockout{}.",
        if released == 1 { "" } else { "s" }
    ));

    if disable_captcha {
        let mut security = Security::read().await?;
        security.captcha.provider = Provider::None;
        Setting::write(Security::KEY, &security).await?;

        console.info("The captcha is off. Turn it back on under Security in the admin.");
    }

    Ok(())
}
