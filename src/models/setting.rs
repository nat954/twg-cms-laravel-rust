use laravel::model::{create, model, update};
use laravel::time::Timestamp;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// A named JSON document of site-wide configuration, such as `general` or `seo`.
#[model]
pub struct Setting {
    pub id: u64,
    pub key: String,
    #[default]
    pub value: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Setting {
    pub async fn read<T: DeserializeOwned + Default>(key: &str) -> laravel::Result<T> {
        let stored = Self::first_where(Self::key.eq(key)).await?;

        Ok(stored
            .and_then(|setting| serde_json::from_value(setting.value).ok())
            .unwrap_or_default())
    }

    pub async fn write<T: Serialize>(key: &str, value: &T) -> laravel::Result<()> {
        let value = serde_json::to_value(value)?;

        match Self::first_where(Self::key.eq(key)).await? {
            Some(mut setting) => {
                update!(setting { value }).await?;
            }
            None => {
                create!(Setting { key, value }).await?;
            }
        }

        Ok(())
    }
}
