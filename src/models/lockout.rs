use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// Where a sign-in or form submission came from: the admin, or a headless frontend.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    Admin,
    Frontend,
}

/// One wrong password, kept long enough to count towards a lockout.
#[model]
pub struct LoginFailure {
    pub id: u64,
    pub ip: String,
    pub login: Option<String>,
    pub surface: Surface,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A block on an IP address, a login, or both. Without `expires_at` it lasts until someone releases it.
#[model]
pub struct Lockout {
    pub id: u64,
    pub ip: Option<String>,
    pub login: Option<String>,
    pub reason: String,
    #[default]
    pub failures: i32,
    pub expires_at: Option<Timestamp>,
    pub released_at: Option<Timestamp>,
    pub released_by: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Lockout {
    pub fn is_active(&self) -> bool {
        self.released_at.is_none()
            && self
                .expires_at
                .is_none_or(|expires_at| expires_at > laravel::now().timestamp())
    }
}
