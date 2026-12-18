//! Captcha checks for the admin sign-in and for forms submitted from headless
//! frontends: reCAPTCHA v2 and v3, Cloudflare Turnstile, and hCaptcha.

use std::net::IpAddr;

use laravel::http::client;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::cms::security::Security;
pub use crate::models::Surface;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    #[default]
    None,
    RecaptchaV2,
    RecaptchaV3,
    Turnstile,
    Hcaptcha,
}

impl Provider {
    fn verify_url(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::RecaptchaV2 | Self::RecaptchaV3 => Some("https://www.google.com/recaptcha/api/siteverify"),
            Self::Turnstile => Some("https://challenges.cloudflare.com/turnstile/v0/siteverify"),
            Self::Hcaptcha => Some("https://api.hcaptcha.com/siteverify"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CaptchaSettings {
    pub provider: Provider,
    pub site_key: String,
    pub secret_key: String,
    /// The lowest reCAPTCHA v3 score that passes, from 0.0 (a bot) to 1.0 (a person).
    pub min_score: f64,
    /// Ask for a captcha on the admin sign-in.
    pub admin: bool,
    /// Require a captcha on sign-ins, sign-ups, and form submissions from frontends.
    pub frontend: bool,
}

impl Default for CaptchaSettings {
    fn default() -> Self {
        Self {
            provider: Provider::None,
            site_key: String::new(),
            secret_key: String::new(),
            min_score: 0.5,
            admin: true,
            frontend: true,
        }
    }
}

impl CaptchaSettings {
    pub fn is_configured(&self) -> bool {
        self.provider != Provider::None && !self.site_key.trim().is_empty() && !self.secret_key.trim().is_empty()
    }

    pub fn protects(&self, surface: Surface) -> bool {
        self.is_configured()
            && match surface {
                Surface::Admin => self.admin,
                Surface::Frontend => self.frontend,
            }
    }

    /// What a page needs to render the widget. Never includes the secret.
    pub fn widget(&self, surface: Surface) -> Value {
        if !self.protects(surface) {
            return json!({ "provider": "none", "site_key": null });
        }

        json!({ "provider": self.provider, "site_key": self.site_key })
    }
}

const MISSING: &str = "Please confirm you are not a robot.";
const FAILED: &str = "The captcha check failed. Please try again.";

/// Checks a captcha token when captchas protect `surface`, and fails validation
/// on `captcha_token` when it does not pass. Does nothing when they don't.
pub async fn verify(surface: Surface, token: Option<&str>, ip: IpAddr) -> laravel::Result<()> {
    let settings = Security::read().await?.captcha;

    if !settings.protects(surface) {
        return Ok(());
    }

    let Some(token) = token.map(str::trim).filter(|token| !token.is_empty()) else {
        invalid!(captcha_token => MISSING);
    };

    if !passes(&settings, token, ip).await {
        invalid!(captcha_token => FAILED);
    }

    Ok(())
}

/// The token a frontend sent, from the submitted body or the `X-Captcha-Token` header.
pub fn token<'a>(request: &'a Request, submitted: Option<&'a str>) -> Option<&'a str> {
    submitted
        .filter(|token| !token.trim().is_empty())
        .or_else(|| request.header("x-captcha-token"))
}

#[derive(Deserialize)]
struct Verdict {
    #[serde(default)]
    success: bool,
    score: Option<f64>,
}

/// A provider that cannot be reached fails the check, so an outage can't switch protection off.
async fn passes(settings: &CaptchaSettings, token: &str, ip: IpAddr) -> bool {
    let Some(url) = settings.provider.verify_url() else {
        return false;
    };
    let remote_ip = ip.to_string();

    let response = client::post(url)
        .form([
            ("secret", settings.secret_key.trim()),
            ("response", token),
            ("remoteip", remote_ip.as_str()),
        ])
        .timeout(10.seconds())
        .await;

    let verdict = match response {
        Ok(response) if response.successful() => response.json::<Verdict>(),
        Ok(response) => {
            tracing::warn!(status = %response.status(), "the captcha provider refused the check");

            return false;
        }
        Err(error) => {
            tracing::warn!(%error, "the captcha provider could not be reached");

            return false;
        }
    };

    match verdict {
        Ok(verdict) if settings.provider == Provider::RecaptchaV3 => {
            verdict.success && verdict.score.unwrap_or(0.0) >= settings.min_score
        }
        Ok(verdict) => verdict.success,
        Err(_) => false,
    }
}
