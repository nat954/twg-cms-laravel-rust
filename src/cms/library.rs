//! The media library: which files it takes, and how one gets into it.

use laravel::model::create;
use laravel::storage;

use crate::cms::{images, sites};
use crate::models::Media;

pub const ALLOWED_TYPES: &[&str] = &[
    "image/jpeg",
    "image/png",
    "image/gif",
    "image/webp",
    "image/avif",
    "application/pdf",
    "video/mp4",
    "video/webm",
    "audio/mpeg",
];

pub const LARGEST_MEGABYTES: usize = 64;

/// What the library records about a file beside the file itself.
pub struct Details {
    pub filename: String,
    pub alt: Option<String>,
    pub title: Option<String>,
    pub uploaded_by: u64,
}

/// The directory of the public disk this month's files go in.
pub fn directory() -> String {
    let now = laravel::now();

    match sites::current() {
        site if site.is_empty() => format!("media/{}/{:02}", now.year(), now.month()),
        site => format!("{}/media/{}/{:02}", sites::media_root(&site), now.year(), now.month()),
    }
}

/// Adds a file held in memory to the library, or says why it cannot be added.
pub async fn add(contents: Vec<u8>, details: Details) -> laravel::Result<Result<Media, String>> {
    // The type comes from the file's contents, never from its name...
    let Some(kind) = infer::get(&contents).filter(|kind| ALLOWED_TYPES.contains(&kind.mime_type())) else {
        return Ok(Err("This type of file cannot be added to the media library.".to_owned()));
    };
    if contents.len() > LARGEST_MEGABYTES * 1024 * 1024 {
        return Ok(Err(format!(
            "Files in the media library can be up to {LARGEST_MEGABYTES} MB."
        )));
    }

    let path = format!("{}/{}.{}", directory(), laravel::str::random(40), kind.extension());
    storage::disk("public")?.put(&path, contents.clone()).await?;

    record(path, kind.mime_type(), contents, details).await.map(Ok)
}

/// Records a file already on the public disk, and makes an image's smaller sizes.
/// `contents` may be left empty for a file that is not an image.
pub async fn record(path: String, mime_type: &str, contents: Vec<u8>, details: Details) -> laravel::Result<Media> {
    let size = storage::disk("public")?.size(&path).await?;
    let dimensions = imagesize::blob_size(&contents)
        .ok()
        .filter(|_| mime_type.starts_with("image/"));
    let original = if images::resizable(mime_type) {
        contents
    } else {
        Vec::new()
    };
    let sizes = images::generate("public", &path, mime_type, original).await?;

    create!(Media {
        disk: "public",
        path,
        filename: details.filename,
        mime_type: mime_type.to_owned(),
        size: i64::try_from(size).unwrap_or(i64::MAX),
        width: dimensions.and_then(|size| i32::try_from(size.width).ok()),
        height: dimensions.and_then(|size| i32::try_from(size.height).ok()),
        alt: details.alt,
        title: details.title,
        uploaded_by: details.uploaded_by,
        sizes,
    })
    .await
}

/// A file's name, kept only as a label: no directories, no control characters.
pub fn display_name(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let name: String = name
        .chars()
        .filter(|character| !character.is_control())
        .take(200)
        .collect();

    if name.trim().is_empty() {
        "file".to_owned()
    } else {
        name.trim().to_owned()
    }
}
