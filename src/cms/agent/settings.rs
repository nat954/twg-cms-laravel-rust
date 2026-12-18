//! Which AI the assistant talks to. Stored per site under the `agent` key,
//! with each provider's API key encrypted.

use std::collections::BTreeMap;

use laravel::crypt;
use serde::{Deserialize, Serialize};

use crate::models::Setting;

/// How a provider's API is spoken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wire {
    Anthropic,
    /// The chat completions API that OpenAI defined and most vendors also serve.
    OpenAi,
    Ollama,
}

pub struct Provider {
    pub id: &'static str,
    pub name: &'static str,
    pub wire: Wire,
    /// Where the API lives. Empty when the administrator has to say.
    pub base_url: &'static str,
    pub needs_key: bool,
    /// Suggested when no model has been chosen. Empty where the list of models moves too fast to name one.
    pub default_model: &'static str,
    /// The model that turns speech into text, for providers that have one.
    pub transcription_model: Option<&'static str>,
}

pub const PROVIDERS: &[Provider] = &[
    Provider {
        id: "anthropic",
        name: "Anthropic (Claude)",
        wire: Wire::Anthropic,
        base_url: "https://api.anthropic.com",
        needs_key: true,
        default_model: "claude-opus-5-5",
        transcription_model: None,
    },
    Provider {
        id: "openai",
        name: "OpenAI",
        wire: Wire::OpenAi,
        base_url: "https://api.openai.com/v1",
        needs_key: true,
        default_model: "",
        transcription_model: Some("whisper-1"),
    },
    Provider {
        id: "google",
        name: "Google (Gemini)",
        wire: Wire::OpenAi,
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        needs_key: true,
        default_model: "",
        transcription_model: None,
    },
    Provider {
        id: "xai",
        name: "xAI (Grok)",
        wire: Wire::OpenAi,
        base_url: "https://api.x.ai/v1",
        needs_key: true,
        default_model: "",
        transcription_model: None,
    },
    Provider {
        id: "mistral",
        name: "Mistral",
        wire: Wire::OpenAi,
        base_url: "https://api.mistral.ai/v1",
        needs_key: true,
        default_model: "",
        transcription_model: Some("voxtral-mini-latest"),
    },
    Provider {
        id: "groq",
        name: "Groq",
        wire: Wire::OpenAi,
        base_url: "https://api.groq.com/openai/v1",
        needs_key: true,
        default_model: "",
        transcription_model: Some("whisper-large-v3-turbo"),
    },
    Provider {
        id: "deepseek",
        name: "DeepSeek",
        wire: Wire::OpenAi,
        base_url: "https://api.deepseek.com/v1",
        needs_key: true,
        default_model: "",
        transcription_model: None,
    },
    Provider {
        id: "openrouter",
        name: "OpenRouter",
        wire: Wire::OpenAi,
        base_url: "https://openrouter.ai/api/v1",
        needs_key: true,
        default_model: "",
        transcription_model: None,
    },
    Provider {
        id: "ollama",
        name: "Ollama (local)",
        wire: Wire::Ollama,
        base_url: "http://localhost:11434",
        needs_key: false,
        default_model: "",
        transcription_model: None,
    },
    Provider {
        id: "ollama_cloud",
        name: "Ollama Cloud",
        wire: Wire::Ollama,
        base_url: "https://ollama.com",
        needs_key: true,
        default_model: "",
        transcription_model: None,
    },
    Provider {
        id: "custom",
        name: "Other (OpenAI-compatible)",
        wire: Wire::OpenAi,
        base_url: "",
        needs_key: false,
        default_model: "",
        transcription_model: Some("whisper-1"),
    },
];

pub fn provider(id: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|provider| provider.id == id)
}

/// Speech is turned into text by the browser itself, with no provider involved.
pub const BROWSER_SPEECH: &str = "browser";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentSettings {
    /// The provider the assistant uses. Empty until an administrator picks one.
    pub provider: String,
    pub model: String,
    pub connections: BTreeMap<String, StoredConnection>,
    /// Whether the assistant asks before it deletes anything.
    pub confirm_deletions: bool,
    /// Standing instructions from the site's administrators.
    pub instructions: String,
    /// `browser`, or the provider that transcribes recordings.
    pub transcription_provider: String,
    pub transcription_model: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StoredConnection {
    pub encrypted_key: String,
    pub base_url: String,
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self {
            provider: String::new(),
            model: String::new(),
            connections: BTreeMap::new(),
            confirm_deletions: true,
            instructions: String::new(),
            transcription_provider: BROWSER_SPEECH.to_owned(),
            transcription_model: String::new(),
        }
    }
}

/// A provider with what is needed to call it.
pub struct Connection {
    pub provider: &'static Provider,
    pub base_url: String,
    pub api_key: String,
}

impl AgentSettings {
    pub const KEY: &'static str = "agent";

    pub async fn read() -> laravel::Result<Self> {
        Setting::read(Self::KEY).await
    }

    pub async fn write(&self) -> laravel::Result<()> {
        Setting::write(Self::KEY, self).await
    }

    pub fn has_key(&self, provider: &str) -> bool {
        self.connections
            .get(provider)
            .is_some_and(|stored| !stored.encrypted_key.is_empty())
    }

    pub fn store_key(&mut self, provider: &str, key: &str) -> laravel::Result<()> {
        self.connections.entry(provider.to_owned()).or_default().encrypted_key = if key.is_empty() {
            String::new()
        } else {
            crypt::encrypt_string(key)?
        };

        Ok(())
    }

    /// The provider `id` as configured, or why it cannot be called yet.
    pub fn connection(&self, id: &str) -> Result<Connection, String> {
        let Some(provider) = provider(id) else {
            return Err("No AI provider has been chosen yet.".to_owned());
        };
        let stored = self.connections.get(id);

        let base_url = stored
            .map(|stored| stored.base_url.trim().trim_end_matches('/'))
            .filter(|url| !url.is_empty())
            .unwrap_or(provider.base_url)
            .to_owned();
        if base_url.is_empty() {
            return Err(format!("{} needs an address.", provider.name));
        }

        let api_key = match stored.map(|stored| stored.encrypted_key.as_str()) {
            Some(encrypted) if !encrypted.is_empty() => crypt::decrypt_string(encrypted).map_err(|_| {
                format!(
                    "The saved API key for {} cannot be read. Enter it again.",
                    provider.name
                )
            })?,
            _ => String::new(),
        };
        if provider.needs_key && api_key.is_empty() {
            return Err(format!("{} needs an API key.", provider.name));
        }

        Ok(Connection {
            provider,
            base_url,
            api_key,
        })
    }

    /// The model to chat with: the chosen one, or the provider's suggestion.
    pub fn chat_model(&self) -> Result<String, String> {
        let suggested = provider(&self.provider).map_or("", |provider| provider.default_model);

        Some(self.model.trim())
            .filter(|model| !model.is_empty())
            .or(Some(suggested).filter(|model| !model.is_empty()))
            .map(str::to_owned)
            .ok_or_else(|| "No model has been chosen yet.".to_owned())
    }

    /// Whether the assistant can answer: a provider, what it needs, and a model.
    pub fn problem(&self) -> Option<String> {
        self.connection(&self.provider)
            .err()
            .or_else(|| self.chat_model().err())
    }
}
