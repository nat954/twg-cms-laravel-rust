use laravel::auth::Auth;
use laravel::model::update;
use laravel::prelude::*;
use regex::Regex;
use serde_json::json;

use super::entries::{detailed, visible};
use super::previewing;
use crate::cms::cache;
use crate::cms::content::normalize_path;
use crate::cms::settings::General;
use crate::models::{Entry, Redirect, User};

#[laravel::query]
pub struct Lookup {
    path: String,
    #[default]
    preview: bool,
}

/// Answers "what lives at this URL?" for a frontend's catch-all route: an
/// entry, a redirect to follow, or nothing.
pub async fn show(auth: Auth<User>, Query(lookup): Query<Lookup>, request: Request) -> laravel::Result<Response> {
    let preview = previewing(&auth, &request, lookup.preview).await?;
    let path = normalize_path(&lookup.path);
    let key = (!preview).then(|| format!("path:{path}"));

    cache::respond(&request, key, async {
        let entry = if path == "/" {
            match General::read().await?.front_page_id {
                Some(id) => Entry::find(id).await?,
                None => None,
            }
        } else {
            Entry::first_where(Entry::path.eq(&path)).await?
        };

        if let Some(entry) = entry.filter(|entry| visible(entry, preview)) {
            return Ok(json!({ "type": "entry", "data": detailed(&entry, preview).await? }));
        }

        if let Some((mut redirect, destination)) = redirect_for(&path).await? {
            update!(redirect { hits += 1 }).await?;

            return Ok(json!({
                "type": "redirect",
                "data": { "destination": destination, "status_code": redirect.status_code },
            }));
        }

        Err(laravel::abort_with(404, "Nothing lives at this path."))
    })
    .await
}

async fn redirect_for(path: &str) -> laravel::Result<Option<(Redirect, String)>> {
    let exact = Redirect::query()
        .filter(Redirect::active.eq(true))
        .filter(Redirect::is_regex.eq(false))
        .filter(Redirect::source.eq(path))
        .first()
        .await?;

    if let Some(redirect) = exact {
        let destination = redirect.destination.clone();

        return Ok(Some((redirect, destination)));
    }

    let patterns = Redirect::query()
        .filter(Redirect::active.eq(true))
        .filter(Redirect::is_regex.eq(true))
        .order_by(Redirect::id)
        .get()
        .await?;

    for redirect in patterns {
        let Ok(pattern) = Regex::new(&redirect.source) else {
            continue;
        };

        if pattern.is_match(path) {
            let destination = pattern.replace(path, redirect.destination.as_str()).into_owned();

            return Ok(Some((redirect, destination)));
        }
    }

    Ok(None)
}
