//! Wordfence-style protection for sign-ins: failed passwords are counted per
//! IP address or login, and too many within a window locks the sign-in out.

use std::net::IpAddr;

use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::cms::captcha::CaptchaSettings;
use crate::models::{Lockout, LoginFailure, Setting, Surface};

/// Security settings, stored under the `security` key.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Security {
    pub lockout: LockoutRules,
    pub captcha: CaptchaSettings,
}

impl Security {
    pub const KEY: &'static str = "security";

    pub async fn read() -> laravel::Result<Self> {
        Setting::read(Self::KEY).await
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LockoutRules {
    pub enabled: bool,
    /// How many wrong passwords lock a sign-in out.
    pub max_failures: u32,
    /// How far back wrong passwords count.
    pub window_minutes: u32,
    /// How long a lockout lasts. Zero keeps it until someone releases it.
    pub duration_minutes: u32,
    pub lock_by: LockBy,
    /// Addresses and networks (such as `203.0.113.0/24`) that are never locked out.
    pub allowlist: Vec<String>,
}

impl Default for LockoutRules {
    fn default() -> Self {
        Self {
            enabled: true,
            max_failures: 5,
            window_minutes: 15,
            duration_minutes: 30,
            lock_by: LockBy::Ip,
            allowlist: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LockBy {
    /// Lock the address the wrong passwords came from.
    Ip,
    /// Lock the account being guessed, from every address.
    User,
    /// Count both, and lock whichever reaches the limit.
    Both,
}

impl LockBy {
    fn ip(self) -> bool {
        matches!(self, Self::Ip | Self::Both)
    }

    fn user(self) -> bool {
        matches!(self, Self::User | Self::Both)
    }
}

impl LockoutRules {
    pub fn allows(&self, ip: IpAddr) -> bool {
        self.allowlist.iter().any(|entry| within(ip, entry.trim()))
    }
}

/// Whether `ip` is the address, or inside the network, an allowlist entry names.
fn within(ip: IpAddr, entry: &str) -> bool {
    let (address, prefix) = entry.split_once('/').unwrap_or((entry, ""));
    let Ok(network) = address.trim().parse::<IpAddr>() else {
        return false;
    };

    let (ip, network, width) = match (ip.to_canonical(), network.to_canonical()) {
        (IpAddr::V4(ip), IpAddr::V4(network)) => (u128::from(ip.to_bits()), u128::from(network.to_bits()), 32),
        (IpAddr::V6(ip), IpAddr::V6(network)) => (ip.to_bits(), network.to_bits(), 128),
        _ => return false,
    };

    let prefix = match prefix.trim() {
        "" => width,
        bits => match bits.parse::<u32>() {
            Ok(bits) if bits <= width => bits,
            _ => return false,
        },
    };

    if prefix == 0 {
        return true;
    }

    let shift = width - prefix;

    (ip >> shift) == (network >> shift)
}

/// Rejects a sign-in from a locked-out address or for a locked-out login,
/// before its password is checked.
pub async fn ensure_unlocked(ip: IpAddr, login: &str) -> laravel::Result<()> {
    if let Some(lockout) = active_lockout(ip, login).await? {
        invalid!(email => locked_message(&lockout));
    }

    Ok(())
}

pub async fn active_lockout(ip: IpAddr, login: &str) -> laravel::Result<Option<Lockout>> {
    let rules = Security::read().await?.lockout;

    if rules.allows(ip) {
        return Ok(None);
    }

    let lockouts = Lockout::query()
        .filter(Lockout::released_at.is_null())
        .filter(Lockout::ip.eq(ip.to_string()) | Lockout::login.eq(normalize(login)))
        .order_by(Lockout::id.desc())
        .get()
        .await?;

    Ok(lockouts.into_iter().find(Lockout::is_active))
}

/// Counts a wrong password, and locks the sign-in out when it reaches the limit.
/// Returns the lockout this failure caused, if any.
pub async fn record_failure(ip: IpAddr, login: &str, surface: Surface) -> laravel::Result<Option<Lockout>> {
    let rules = Security::read().await?.lockout;

    if !rules.enabled || rules.allows(ip) {
        return Ok(None);
    }

    let address = ip.to_string();
    let login = normalize(login);

    LoginFailure::query()
        .filter(LoginFailure::created_at.lt((laravel::now() - 1.days()).timestamp()))
        .delete()
        .await?;

    create!(LoginFailure {
        ip: &address,
        login: (!login.is_empty()).then_some(login.as_str()),
        surface,
    })
    .await?;

    let since = (laravel::now() - i64::from(rules.window_minutes.max(1)).minutes()).timestamp();
    let limit = u64::from(rules.max_failures.max(1));

    if rules.lock_by.ip() {
        let recent = LoginFailure::query()
            .filter(LoginFailure::ip.eq(&address))
            .filter(LoginFailure::created_at.ge(since));

        if recent.clone().count().await? >= limit {
            recent.delete().await?;

            return Ok(Some(lock(&rules, Some(&address), None).await?));
        }
    }

    if rules.lock_by.user() && !login.is_empty() {
        let recent = LoginFailure::query()
            .filter(LoginFailure::login.eq(&login))
            .filter(LoginFailure::created_at.ge(since));

        if recent.clone().count().await? >= limit {
            recent.delete().await?;

            return Ok(Some(lock(&rules, None, Some(&login)).await?));
        }
    }

    Ok(None)
}

async fn lock(rules: &LockoutRules, ip: Option<&str>, login: Option<&str>) -> laravel::Result<Lockout> {
    let expires_at = (rules.duration_minutes > 0)
        .then(|| (laravel::now() + i64::from(rules.duration_minutes).minutes()).timestamp());

    create!(Lockout {
        ip,
        login,
        reason: format!(
            "{} failed sign-ins within {} minutes",
            rules.max_failures, rules.window_minutes
        ),
        failures: i32::try_from(rules.max_failures).unwrap_or(i32::MAX),
        expires_at,
    })
    .await
}

/// Forgets the wrong passwords that came before a successful sign-in.
pub async fn clear_failures(ip: IpAddr, login: &str) -> laravel::Result<()> {
    LoginFailure::query()
        .filter(LoginFailure::ip.eq(ip.to_string()))
        .filter(LoginFailure::login.eq(normalize(login)))
        .delete()
        .await?;

    Ok(())
}

pub fn locked_message(lockout: &Lockout) -> String {
    let Some(expires_at) = lockout.expires_at else {
        return "Signing in from here has been blocked. Contact the site administrator.".to_owned();
    };

    let seconds = expires_at.as_second() - laravel::now().timestamp().as_second();
    let minutes = (seconds + 59).div_euclid(60).max(1);

    format!(
        "Too many failed sign-in attempts. Try again in {minutes} minute{}.",
        if minutes == 1 { "" } else { "s" }
    )
}

fn normalize(login: &str) -> String {
    login.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::within;

    #[test]
    fn allowlist_entries_match_addresses_and_networks() {
        let ip = "203.0.113.42".parse().unwrap();

        assert!(within(ip, "203.0.113.42"));
        assert!(within(ip, "203.0.113.0/24"));
        assert!(!within(ip, "203.0.114.0/24"));
        assert!(!within(ip, "not an address"));
        assert!(within("::ffff:203.0.113.42".parse().unwrap(), "203.0.113.0/24"));
        assert!(within("2001:db8::1".parse().unwrap(), "2001:db8::/32"));
    }
}
