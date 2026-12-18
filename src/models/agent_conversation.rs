use laravel::db::Json;
use laravel::model::model;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One person's conversation with the assistant.
#[model]
pub struct AgentConversation {
    pub id: u64,
    pub user_id: u64,
    pub title: String,
    #[default]
    pub messages: Json<Vec<Turn>>,
    /// Tool calls waiting for the person to allow or refuse them.
    #[default]
    pub pending: Json<Vec<ToolCall>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "snake_case")]
pub enum Turn {
    User {
        text: String,
        /// The files handed over with the message, each described in a line.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<String>,
    },
    Assistant {
        #[serde(default)]
        text: String,
        #[serde(default)]
        calls: Vec<ToolCall>,
        /// The provider that answered, and its message exactly as it sent it.
        /// Replaying that keeps what only the provider understands, such as reasoning.
        #[serde(default)]
        provider: String,
        #[serde(default, skip_serializing_if = "Value::is_null")]
        native: Value,
    },
    Tool {
        results: Vec<ToolResult>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub input: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolResult {
    pub call_id: String,
    pub name: String,
    pub content: String,
    #[serde(default)]
    pub failed: bool,
}

/// What the model reads for a person's message: their words, then the files
/// they handed over with it.
pub fn said(text: &str, files: &[String]) -> String {
    if files.is_empty() {
        return text.to_owned();
    }

    format!(
        "{text}\n\nFiles handed over with this message (see list_files, read_file, add_files_to_media):\n- {}",
        files.join("\n- ")
    )
}
