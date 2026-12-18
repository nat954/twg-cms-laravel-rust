pub mod media;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::http::middleware::LimitUploads;
use laravel::http::{NoContent, UploadedFile};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::cms::agent::files::{self, LARGEST_UPLOAD_MEGABYTES};
use crate::http::handlers::admin::Listing;
use crate::models::{AgentFile, User};

const MOST_LINES: usize = 2000;

pub fn upload_limit() -> LimitUploads {
    LimitUploads::megabytes(LARGEST_UPLOAD_MEGABYTES)
}

#[laravel::query]
pub struct FileFilters {
    /// The name of the zip archive the files were unpacked from.
    archive: Option<String>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(listing): Query<Listing>,
    Query(filters): Query<FileFilters>,
) -> laravel::Result<Json<Value>> {
    let mut query = AgentFile::query().filter(AgentFile::user_id.eq(user.id));

    if let Some(search) = &listing.search {
        query = query.filter(AgentFile::name.contains(search));
    }
    if let Some(archive) = &filters.archive {
        query = query.filter(AgentFile::archive.eq(archive));
    }

    let total = query.clone().count().await?;
    let found = query
        .order_by(AgentFile::id.asc())
        .limit(u64::from(listing.per_page))
        .offset(listing.offset())
        .get()
        .await?;

    Ok(Json(json!({
        "data": found.iter().map(files::summary).collect::<Vec<_>>(),
        "meta": listing.meta(total),
    })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Upload {
    file: Option<UploadedFile>,
    #[validate(max_length(255))]
    name: Option<String>,
    content: Option<String>,
    /// How `content` is written: `text` (the default) or `base64`.
    encoding: Option<String>,
}

/// Takes a file as a multipart upload, or as content written into JSON. A zip
/// archive is unpacked, and the files inside it are what is kept.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(upload): Valid<Upload>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let staged = match (&upload.file, &upload.name, &upload.content) {
        (Some(file), _, _) => files::stage(&user, file).await?,
        (None, Some(name), Some(content)) => {
            let contents = match upload.encoding.as_deref() {
                Some("base64") => match STANDARD.decode(content.trim()) {
                    Ok(contents) => contents,
                    Err(_) => invalid!(content => "The content is not valid base64."),
                },
                _ => content.clone().into_bytes(),
            };

            files::stage_contents(&user, name, contents).await?
        }
        _ => invalid!(file => "Send a file, or a name and its content."),
    };

    match staged {
        Ok(staged) => Ok((StatusCode::CREATED, Json(listed(&staged)))),
        Err(problem) => invalid!(file => problem),
    }
}

/// The files an upload became: every one of them, or a count and the first
/// few when a large archive was unpacked.
pub fn listed(staged: &[AgentFile]) -> Value {
    const SHOWN: usize = 50;

    json!({
        "data": staged.iter().take(SHOWN).map(files::summary).collect::<Vec<_>>(),
        "meta": {
            "total": staged.len(),
            "archive": staged.first().and_then(|file| file.archive.clone()),
            "more": staged.len() > SHOWN,
        }
    })
}

#[laravel::query]
pub struct Lines {
    #[default = 1]
    #[validate(min_value(1))]
    from_line: usize,
    #[default = 200]
    #[validate(min_value(1), max_value(2000))]
    lines: usize,
}

/// A file's details and, when it is text, the lines asked for.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(lines): Query<Lines>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let file = own(&request, &user).await?;
    let mut data = files::summary(&file);

    if files::is_text(&file) {
        let contents = files::contents(&file).await?;
        let text = String::from_utf8_lossy(&contents);
        let shown: Vec<&str> = text
            .lines()
            .skip(lines.from_line - 1)
            .take(lines.lines.min(MOST_LINES))
            .collect();

        data["from_line"] = json!(lines.from_line);
        data["total_lines"] = json!(text.lines().count());
        data["text"] = json!(shown.join("\n"));
    }

    Ok(Json(json!({ "data": data })))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<NoContent> {
    files::discard(own(&request, &user).await?).await?;

    Ok(NoContent)
}

/// The file in the route, when it is the signed-in user's own.
async fn own(request: &Request, user: &User) -> laravel::Result<AgentFile> {
    let file: AgentFile = request.model("file").await?;
    laravel::abort_unless(file.user_id == user.id, 404)?;

    Ok(file)
}
