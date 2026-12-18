use laravel::auth::Auth;
use laravel::model::update;
use laravel::prelude::*;
use regex::Regex;
use serde_json::{Value, json};

use super::entries::{detailed, visible};
use super::previewing;
use crate::cms::content::{Presenter, normalize_path};
use crate::cms::settings::General;
use crate::cms::{cache, terms};
use crate::models::{Entry, Redirect, Term, User};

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

        let presenter = Presenter::load(false).await?;
        let (language, rest) = presenter.languages.split(&path);

        let entry = match entry {
            None if rest == "/" && path != "/" => presenter.front_page_in(language).await?,
            entry => entry,
        };

        if let Some(entry) = entry.filter(|entry| visible(entry, preview)) {
            return Ok(json!({ "type": "entry", "data": detailed(&entry, preview).await? }));
        }

        if let Some(term) = term_at(&presenter, &path).await? {
            return Ok(json!({ "type": "term", "data": term }));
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

/// Finds the term whose page lives at `path`, by its last segment and then
/// by checking the whole address against the taxonomy's permalink.
async fn term_at(presenter: &Presenter, path: &str) -> laravel::Result<Option<Value>> {
    let Some((_, slug)) = path.rsplit_once('/') else {
        return Ok(None);
    };

    let with_pages: Vec<String> = presenter
        .taxonomies
        .values()
        .filter(|taxonomy| taxonomy.serves_pages())
        .map(|taxonomy| taxonomy.slug.clone())
        .collect();

    let candidates = Term::query()
        .filter(Term::taxonomy.is_in(with_pages))
        .filter(Term::slug.eq(slug))
        .order_by(Term::id)
        .get()
        .await?;

    for term in candidates {
        let Some(taxonomy) = presenter.taxonomies.get(&term.taxonomy) else {
            continue;
        };

        if terms::path(taxonomy, &term, &presenter.languages, &presenter.term_parents).as_deref() != Some(path) {
            continue;
        }

        let count = terms::live_counts(&taxonomy.slug)
            .await?
            .get(&term.id)
            .copied()
            .unwrap_or_default();

        return Ok(Some(terms::present_page(presenter, taxonomy, &term, count).await?));
    }

    Ok(None)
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
