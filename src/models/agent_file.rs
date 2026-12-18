use laravel::model::model;
use laravel::time::Timestamp;

/// A file someone handed to the assistant, waiting on the private disk until
/// it is read, added to the media library, or thrown away.
#[model]
pub struct AgentFile {
    pub id: u64,
    pub user_id: u64,
    /// The file's name, with its folders when it came out of an archive.
    pub name: String,
    pub mime_type: Option<String>,
    #[default]
    pub size: i64,
    pub path: String,
    /// The zip archive the file was unpacked from.
    pub archive: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
