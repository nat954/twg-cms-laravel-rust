//! Keeping bots out of forms without asking people to prove they are human:
//! a trap field people never see, and a token that says when the form was fetched.

use laravel::crypt;
use serde::{Deserialize, Serialize};

use super::FormSettings;

/// The name of the trap field. Frontends render it out of sight and send it back empty.
pub const HONEYPOT: &str = "website_url";

#[derive(Serialize, Deserialize)]
struct Issued {
    form: u64,
    at: i64,
}

/// Says which form was fetched and when, so a submission sent faster than a person types can be spotted.
pub fn token(form: u64) -> laravel::Result<String> {
    let issued = Issued {
        form,
        at: laravel::now().timestamp().as_second(),
    };

    crypt::encrypt_string(&serde_json::to_string(&issued)?)
}

/// Why a submission looks like it came from a bot, if it does.
pub fn suspicion(
    form: u64,
    settings: &FormSettings,
    honeypot: Option<&str>,
    token: Option<&str>,
) -> Option<&'static str> {
    if settings.honeypot && honeypot.is_some_and(|value| !value.trim().is_empty()) {
        return Some("The hidden trap field was filled in.");
    }

    if settings.min_seconds == 0 {
        return None;
    }

    let issued = token
        .and_then(|token| crypt::decrypt_string(token).ok())
        .and_then(|text| serde_json::from_str::<Issued>(&text).ok())
        .filter(|issued| issued.form == form);

    match issued {
        None => Some("The form's token was missing or not valid."),
        Some(issued) if laravel::now().timestamp().as_second() - issued.at < i64::from(settings.min_seconds) => {
            Some("The form was sent too quickly after it was loaded.")
        }
        Some(_) => None,
    }
}
