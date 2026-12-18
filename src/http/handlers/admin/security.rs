//! The security settings: login lockout rules and the captcha provider.

use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::cms::captcha::Provider;
use crate::cms::content;
use crate::cms::security::Security;
use crate::models::Setting;

pub async fn show() -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "data": presented(Security::read().await?) })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct SecurityInput {
    settings: Value,
}

pub async fn update(Valid(input): Valid<SecurityInput>) -> laravel::Result<Json<Value>> {
    let Ok(mut security) = super::submitted::<Security>(&input.settings) else {
        invalid!(settings => "The settings are not in the expected shape.");
    };
    let stored = Security::read().await?;

    let lockout = &mut security.lockout;
    if !(1..=100).contains(&lockout.max_failures) {
        invalid!("settings.lockout.max_failures" => "Allow between 1 and 100 failed sign-ins.");
    }
    if !(1..=10_080).contains(&lockout.window_minutes) {
        invalid!("settings.lockout.window_minutes" => "Count failures over 1 minute to 7 days.");
    }
    if lockout.duration_minutes > 525_600 {
        invalid!("settings.lockout.duration_minutes" => "A lockout can last at most a year. Use 0 to keep it until released.");
    }
    lockout.allowlist = lockout
        .allowlist
        .iter()
        .map(|entry| entry.trim().to_owned())
        .filter(|entry| !entry.is_empty())
        .collect();
    if let Some(entry) = lockout.allowlist.iter().find(|entry| !is_address(entry)) {
        invalid!("settings.lockout.allowlist" => format!("`{entry}` is not an IP address or network."));
    }

    let captcha = &mut security.captcha;
    captcha.site_key = captcha.site_key.trim().to_owned();
    captcha.secret_key = match captcha.secret_key.trim() {
        "" => stored.captcha.secret_key,
        secret => secret.to_owned(),
    };
    if captcha.provider != Provider::None {
        if captcha.site_key.is_empty() {
            invalid!("settings.captcha.site_key" => "Add the site key from your captcha provider.");
        }
        if captcha.secret_key.is_empty() {
            invalid!("settings.captcha.secret_key" => "Add the secret key from your captcha provider.");
        }
    }
    if !(0.0..=1.0).contains(&captcha.min_score) {
        invalid!("settings.captcha.min_score" => "The score is between 0.0 and 1.0.");
    }

    Setting::write(Security::KEY, &security).await?;

    content::changed("settings", "updated", 0, None).await?;

    Ok(Json(json!({ "data": presented(security) })))
}

/// The secret key never leaves the server. The admin only learns whether one is saved.
fn presented(security: Security) -> Value {
    let mut value = json!(security);
    value["captcha"]["secret_key"] = json!("");
    value["captcha"]["has_secret_key"] = json!(!security.captcha.secret_key.is_empty());

    value
}

fn is_address(entry: &str) -> bool {
    let (address, prefix) = entry.split_once('/').unwrap_or((entry, "0"));

    address.parse::<std::net::IpAddr>().is_ok() && prefix.parse::<u8>().is_ok_and(|bits| bits <= 128)
}
