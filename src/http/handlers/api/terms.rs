use laravel::prelude::*;
use serde_json::json;

use crate::cms::content::Presenter;
use crate::cms::{cache, terms};
use crate::models::{Taxonomy, Term};

#[laravel::query]
#[derive(Debug)]
pub struct TermFilters {
    search: Option<String>,
    /// Only the children of this term. `0` asks for top-level terms.
    parent: Option<u64>,
    /// Leaves out terms no published entry is filed under.
    #[default]
    hide_empty: bool,
    /// With several languages on: a language code, or `all`. Defaults to the default language.
    lang: Option<String>,
}

/// Every term of a taxonomy, each with the number of published entries under it.
pub async fn index(
    Params(taxonomy): Params<String>,
    Query(filters): Query<TermFilters>,
    request: Request,
) -> laravel::Result<Response> {
    cache::respond(&request, Some(format!("terms:{taxonomy}:{filters:?}")), async {
        let taxonomy = public_taxonomy(&taxonomy).await?;
        let mut query = Term::query().filter(Term::taxonomy.eq(&taxonomy.slug));

        if let Some(search) = &filters.search {
            query = query.filter(Term::name.contains(search));
        }
        if let Some(parent) = filters.parent {
            query = if parent == 0 {
                query.filter(Term::parent_id.is_null())
            } else {
                query.filter(Term::parent_id.eq(parent))
            };
        }

        let presenter = Presenter::load(false).await?;
        let languages = &presenter.languages;

        if let Some(code) = languages.wanted(filters.lang.as_deref()) {
            query = if languages.is_default(Some(code)) {
                query.filter(Term::language.is_null() | Term::language.eq(code))
            } else {
                query.filter(Term::language.eq(code))
            };
        }

        let counts = terms::live_counts(&taxonomy.slug).await?;
        let mut presented = Vec::new();

        for term in query.order_by(Term::name).get().await? {
            let count = counts.get(&term.id).copied().unwrap_or_default();

            if count > 0 || !filters.hide_empty {
                presented.push(terms::present(&presenter, &taxonomy, &term, count).await?);
            }
        }

        Ok(json!({ "data": presented }))
    })
    .await
}

/// Finds one term by its ID or its slug.
pub async fn show(Params((taxonomy, term)): Params<(String, String)>, request: Request) -> laravel::Result<Response> {
    cache::respond(&request, Some(format!("term:{taxonomy}:{term}")), async {
        let taxonomy = public_taxonomy(&taxonomy).await?;
        let in_taxonomy = Term::query().filter(Term::taxonomy.eq(&taxonomy.slug));

        let term = match term.parse::<u64>() {
            Ok(id) => in_taxonomy.filter(Term::id.eq(id)).first().await?,
            Err(_) => in_taxonomy.filter(Term::slug.eq(&term)).first().await?,
        }
        .or_abort(404)?;

        let count = terms::live_counts(&taxonomy.slug)
            .await?
            .get(&term.id)
            .copied()
            .unwrap_or_default();

        Ok(json!({ "data": terms::present_page(&Presenter::load(false).await?, &taxonomy, &term, count).await? }))
    })
    .await
}

pub(crate) async fn public_taxonomy(slug: &str) -> laravel::Result<Taxonomy> {
    Taxonomy::first_where(Taxonomy::slug.eq(slug))
        .await?
        .filter(|taxonomy| taxonomy.is_public)
        .or_abort(404)
}
