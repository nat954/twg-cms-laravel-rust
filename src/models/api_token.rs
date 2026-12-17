use laravel::db::Json;
use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TokenKind {
    /// Issued by a login and carries the user's own role.
    User,
    /// A long-lived key for a frontend or integration, limited to its abilities.
    Key,
}

#[model]
pub struct ApiToken {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    #[default]
    pub kind: TokenKind,
    #[serde(skip)]
    pub token_hash: String,
    #[default]
    pub abilities: Json<Vec<String>>,
    pub last_used_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ApiToken {
    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires_at| expires_at <= laravel::now().timestamp())
    }

    pub fn allows(&self, ability: &str) -> bool {
        self.abilities
            .iter()
            .any(|granted| granted == "*" || granted == ability)
    }
}
