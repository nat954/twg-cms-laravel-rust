use laravel::http::middleware::LimitUploads;
use laravel::http::{NoContent, UploadedFile};
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::Listing;
use crate::cms::content::{self, media_json};
use crate::cms::images;
use crate::cms::library::{self, Details};
use crate::models::{Media, User};

pub fn upload_limit() -> LimitUploads {
    LimitUploads::megabytes(library::LARGEST_MEGABYTES)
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
        .filter(|mime| library::ALLOWED_TYPES.contains(mime))
    else {
        invalid!(file => "This type of file cannot be uploaded.");
    };

    // Only an image is read into memory, to measure and resize it...
    let contents = if mime_type.starts_with("image/") {
        upload.file.bytes().await?
    } else {
        Vec::new()
    };
    let path = upload.file.store(library::directory()).disk("public").await?;
    let details = Details {
        filename: library::display_name(upload.file.client_name()),
        alt: upload.alt.clone(),
        title: upload.title.clone(),
        uploaded_by: user.id,
    };
    let media = library::record(path, mime_type, contents, details).await?;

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
    storage::disk(&media.disk)?.delete(&media.path).await?;
    images::remove(&media.disk, &media.sizes).await?;

    let id = media.id;
    media.delete().await?;

    content::changed("media", "deleted", id, None).await?;

    Ok(NoContent)
}
