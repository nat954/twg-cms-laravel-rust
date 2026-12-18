use laravel::http::middleware::LimitUploads;
use laravel::http::{NoContent, UploadedFile};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::Listing;
use crate::cms::content::{self, media_json};
use crate::cms::environments;
use crate::cms::images;
use crate::cms::sites;
use crate::models::{Media, User};

const ALLOWED_TYPES: &[&str] = &[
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

pub fn upload_limit() -> LimitUploads {
    LimitUploads::megabytes(64)
}

#[laravel::query]
pub struct MediaFilters {
    /// A MIME type prefix, such as `image/`.
    kind: Option<String>,
}

pub async fn index(
    Query(listing): Query<Listing>,
    Query(filters): Query<MediaFilters>,
) -> laravel::Result<Json<Value>> {
    let mut query = Media::query();

    if let Some(search) = &listing.search {
        query = query
            .filter(Media::filename.contains(search) | Media::title.contains(search) | Media::alt.contains(search));
    }
    if let Some(kind) = &filters.kind {
        query = query.filter(Media::mime_type.starts_with(kind));
    }

    let total = query.clone().count().await?;
    let media = query
        .order_by(Media::id.desc())
        .limit(u64::from(listing.per_page))
        .offset(listing.offset())
        .get()
        .await?;

    let mut rows = Vec::with_capacity(media.len());
    for item in &media {
        rows.push(media_json(item).await?);
    }

    Ok(Json(json!({ "data": rows, "meta": listing.meta(total) })))
}

pub async fn show(media: Media) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "data": media_json(&media).await? })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Upload {
    #[validate(required)]
    file: UploadedFile,
    #[validate(max_length(1024))]
    alt: Option<String>,
    #[validate(max_length(255))]
    title: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(upload): Valid<Upload>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    // The type comes from the file's contents, never from the name the browser sent...
    let Some(mime_type) = upload
        .file
        .content_type()
        .filter(|mime| ALLOWED_TYPES.contains(mime))
        .map(str::to_owned)
    else {
        invalid!(file => "This type of file cannot be uploaded.");
    };

    let filename = display_name(upload.file.client_name());
    let size = i64::try_from(upload.file.size()).unwrap_or(i64::MAX);
    let dimensions = imagesize::size(upload.file.path())
        .ok()
        .filter(|_| mime_type.starts_with("image/"));

    let now = laravel::now();
    let directory = match sites::current() {
        site if site.is_empty() => format!("media/{}/{:02}", now.year(), now.month()),
        site => format!("{}/media/{}/{:02}", sites::media_root(&site), now.year(), now.month()),
    };
    let original = if images::resizable(&mime_type) {
        tokio::fs::read(upload.file.path()).await?
    } else {
        Vec::new()
    };
    let path = upload.file.store(&directory).disk("public").await?;
    let sizes = images::generate("public", &path, &mime_type, original).await?;

    let media = create!(Media {
        disk: "public",
        path,
        filename,
        mime_type,
        size,
        width: dimensions.and_then(|size| i32::try_from(size.width).ok()),
        height: dimensions.and_then(|size| i32::try_from(size.height).ok()),
        alt: upload.alt.clone(),
        title: upload.title.clone(),
        uploaded_by: user.id,
        sizes,
    })
    .await?;

    Ok((StatusCode::CREATED, Json(json!({ "data": media_json(&media).await? }))))
}

#[laravel::input(fills = Media)]
#[validate(authenticated)]
pub struct EditMedia {
    #[validate(max_length(1024))]
    alt: Option<String>,
    #[validate(max_length(255))]
    title: Option<String>,
    caption: Option<String>,
}

pub async fn update(mut media: Media, Valid(input): Valid<EditMedia>) -> laravel::Result<Json<Value>> {
    update!(media { ..input }).await?;

    content::changed("media", "updated", media.id, None).await?;

    Ok(Json(json!({ "data": media_json(&media).await? })))
}

pub async fn destroy(media: Media) -> laravel::Result<NoContent> {
    if !environments::file_used_elsewhere(&media.path).await? {
        storage::disk(&media.disk)?.delete(&media.path).await?;
        images::remove(&media.disk, &media.sizes).await?;
    }

    let id = media.id;
    media.delete().await?;

    content::changed("media", "deleted", id, None).await?;

    Ok(NoContent)
}

/// The uploaded name, kept only as a label: no directories, no control characters.
fn display_name(client_name: &str) -> String {
    let name = client_name.rsplit(['/', '\\']).next().unwrap_or_default();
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
