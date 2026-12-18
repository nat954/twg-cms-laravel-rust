//! Files handed to the assistant, or to an AI tool connected over MCP: kept
//! on the private disk until they are read, added to the media library, or
//! thrown away. A zip archive is unpacked into the files inside it.

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use laravel::http::UploadedFile;
use laravel::model::create;
use laravel::prelude::*;
use laravel::storage;
use serde_json::{Value, json};
use tokio::task;

use crate::cms::library;
use crate::cms::sites;
use crate::models::{AgentFile, User};

const DISK: &str = "local";
const KEPT_HOURS: i64 = 7 * 24;
const LARGEST_FILE: u64 = library::LARGEST_MEGABYTES as u64 * 1024 * 1024;
pub const LARGEST_UPLOAD_MEGABYTES: usize = 512;
const LARGEST_UNPACKED: u64 = 2 * 1024 * 1024 * 1024;
const MOST_UNPACKED: usize = 2000;

/// Keeps an upload for its owner. A zip archive becomes the files inside it.
/// The `Err` says, in words fit for the person, why the upload was refused.
pub async fn stage(user: &User, upload: &UploadedFile) -> laravel::Result<Result<Vec<AgentFile>, String>> {
    forget_old(user).await?;

    let name = library::display_name(upload.client_name());

    if upload.content_type() == Some("application/zip") {
        return unpack(user, upload.path().to_owned(), name).await;
    }
    if upload.size() > LARGEST_FILE {
        return Ok(Err(too_large(&name)));
    }

    let file = keep(user, name, upload.bytes().await?, None).await?;

    Ok(Ok(vec![file]))
}

/// Keeps a file whose contents arrived in a request's JSON.
pub async fn stage_contents(
    user: &User,
    name: &str,
    contents: Vec<u8>,
) -> laravel::Result<Result<Vec<AgentFile>, String>> {
    forget_old(user).await?;

    let name = library::display_name(name);

    if infer::get(&contents).is_some_and(|kind| kind.mime_type() == "application/zip") {
        let archive = tempfile::NamedTempFile::new()?;
        tokio::fs::write(archive.path(), &contents).await?;

        return unpack(user, archive.path().to_owned(), name).await;
    }

    Ok(Ok(vec![keep(user, name, contents, None).await?]))
}

pub async fn contents(file: &AgentFile) -> laravel::Result<Vec<u8>> {
    Ok(storage::disk(DISK)?.get(&file.path).await?.to_vec())
}

pub async fn discard(file: AgentFile) -> laravel::Result<()> {
    storage::disk(DISK)?.delete(&file.path).await?;
    file.delete().await?;

    Ok(())
}

pub fn summary(file: &AgentFile) -> Value {
    json!({
        "id": file.id,
        "name": file.name,
        "mime_type": file.mime_type,
        "size": file.size,
        "archive": file.archive,
        "is_text": is_text(file),
        "can_be_media": file.mime_type.as_deref().is_some_and(|kind| library::ALLOWED_TYPES.contains(&kind)),
        "created_at": file.created_at,
    })
}

pub fn readable_size(bytes: i64) -> String {
    match bytes {
        ..1024 => format!("{bytes} bytes"),
        1024..1_048_576 => format!("{} KB", bytes / 1024),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

pub fn is_text(file: &AgentFile) -> bool {
    file.mime_type
        .as_deref()
        .is_some_and(|kind| kind.starts_with("text/") || matches!(kind, "application/json" | "application/xml"))
}

async fn keep(user: &User, name: String, contents: Vec<u8>, archive: Option<&str>) -> laravel::Result<AgentFile> {
    let site = match sites::current() {
        site if site.is_empty() => "main".to_owned(),
        site => site,
    };
    let path = format!("agent-files/{site}/{}/{}", user.id, laravel::str::random(40));
    let mime_type = kind_of(&name, &contents);
    let size = i64::try_from(contents.len()).unwrap_or(i64::MAX);

    storage::disk(DISK)?.put(&path, contents).await?;

    create!(AgentFile {
        user_id: user.id,
        name,
        mime_type,
        size,
        path,
        archive: archive.map(str::to_owned),
    })
    .await
}

/// The type the contents show. Text has no signature, so its name decides.
fn kind_of(name: &str, contents: &[u8]) -> Option<String> {
    if let Some(kind) = infer::get(contents) {
        return Some(kind.mime_type().to_owned());
    }
    if std::str::from_utf8(contents).is_err() {
        return None;
    }

    let extension = Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    Some(
        match extension.as_str() {
            "csv" => "text/csv",
            "tsv" => "text/tab-separated-values",
            "json" => "application/json",
            "xml" => "application/xml",
            "md" | "markdown" => "text/markdown",
            "html" | "htm" => "text/html",
            "svg" => "text/svg+xml",
            "yml" | "yaml" => "text/yaml",
            _ => "text/plain",
        }
        .to_owned(),
    )
}

struct Unpacked {
    name: String,
    path: PathBuf,
}

async fn unpack(user: &User, archive: PathBuf, name: String) -> laravel::Result<Result<Vec<AgentFile>, String>> {
    let directory = tempfile::tempdir()?;
    let into = directory.path().to_owned();

    let unpacked = match task::spawn_blocking(move || unpack_into(&archive, &into)).await? {
        Ok(unpacked) if unpacked.is_empty() => return Ok(Err(format!("{name} has no files in it."))),
        Ok(unpacked) => unpacked,
        Err(reason) => return Ok(Err(format!("{name} could not be unpacked: {reason}"))),
    };

    let mut files = Vec::with_capacity(unpacked.len());
    for entry in unpacked {
        let contents = tokio::fs::read(&entry.path).await?;
        files.push(keep(user, entry.name, contents, Some(&name)).await?);
    }

    Ok(Ok(files))
}

/// Writes an archive's files into a directory under names of our own choosing,
/// so nothing in the archive decides where on the disk it lands.
fn unpack_into(archive: &Path, directory: &Path) -> Result<Vec<Unpacked>, String> {
    let file = std::fs::File::open(archive).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;

    let mut unpacked = Vec::new();
    let mut total = 0;

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| error.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let Some(name) = entry.enclosed_name().and_then(|name| entry_name(&name)) else {
            continue;
        };
        if unpacked.len() == MOST_UNPACKED {
            return Err(format!("it holds more than {MOST_UNPACKED} files"));
        }

        // The size an archive declares can lie, so the bytes are counted as they come out...
        let path = directory.join(index.to_string());
        let mut output = std::fs::File::create(&path).map_err(|error| error.to_string())?;
        let size =
            io::copy(&mut entry.by_ref().take(LARGEST_FILE + 1), &mut output).map_err(|error| error.to_string())?;

        if size > LARGEST_FILE {
            return Err(too_large(&name));
        }
        total += size;
        if total > LARGEST_UNPACKED {
            return Err("its files come to more than 2 GB".to_owned());
        }

        unpacked.push(Unpacked { name, path });
    }

    Ok(unpacked)
}

/// An entry's name with its folders, or `None` for the clutter that operating
/// systems add to archives.
fn entry_name(path: &Path) -> Option<String> {
    let parts: Vec<String> = path.iter().map(|part| part.to_string_lossy().into_owned()).collect();

    let clutter = parts
        .iter()
        .any(|part| part.starts_with('.') || part == "__MACOSX" || part == "Thumbs.db" || part == "desktop.ini");
    if clutter || parts.is_empty() {
        return None;
    }

    Some(
        parts
            .join("/")
            .chars()
            .filter(|character| !character.is_control())
            .take(1000)
            .collect(),
    )
}

fn too_large(name: &str) -> String {
    format!(
        "{name} is larger than {} MB, the most one file can be.",
        library::LARGEST_MEGABYTES
    )
}

/// Files are a staging area, not storage: what nobody used in a week goes.
async fn forget_old(user: &User) -> laravel::Result<()> {
    let cutoff = laravel::now().timestamp().minus(KEPT_HOURS.hours());
    let old = AgentFile::query()
        .filter(AgentFile::user_id.eq(user.id))
        .filter(AgentFile::created_at.lt(cutoff))
        .get()
        .await?;

    for file in old {
        discard(file).await?;
    }

    Ok(())
}
