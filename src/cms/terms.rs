//! Filing entries under terms, and presenting terms to the API.

use std::collections::{BTreeMap, HashMap};

use laravel::db::{self, col};
use laravel::model::create;
use laravel::validation::invalid;
use serde_json::{Map, Value, json};

use crate::cms::content::Presenter;
use crate::cms::fields::{self, References};
use crate::cms::languages::Languages;
use crate::cms::location::{Location, Target};
use crate::cms::seo::{self, SeoSettings};
use crate::cms::settings::absolute_url;
use crate::models::{EntryTerm, Setting, Taxonomy, Term};

/// Replaces an entry's terms in each submitted taxonomy. `submitted` maps a
/// taxonomy's slug to term IDs; taxonomies it leaves out keep their terms.
pub async fn sync(entry_id: u64, post_type: &str, submitted: &Value) -> laravel::Result<()> {
    if submitted.is_null() {
        return Ok(());
    }

    let Ok(wanted) = serde_json::from_value::<BTreeMap<String, Vec<u64>>>(submitted.clone()) else {
        invalid!(terms => "Give each taxonomy a list of term IDs.");
    };

    for (slug, mut ids) in wanted {
        let taxonomy = Taxonomy::first_where(Taxonomy::slug.eq(&slug)).await?;

        if !taxonomy.is_some_and(|taxonomy| taxonomy.applies_to(post_type)) {
            invalid!(terms => format!("`{slug}` is not a taxonomy of this post type."));
        }

        ids.sort_unstable();
        ids.dedup();

        let found = Term::query()
            .filter(Term::taxonomy.eq(&slug))
            .filter(Term::id.is_in(ids.clone()))
            .count()
            .await?;

        if found != ids.len() as u64 {
            invalid!(terms => format!("Some of those terms are not in `{slug}`."));
        }

        db::table("entry_terms")
            .filter(col("entry_id").eq(entry_id))
            .filter(
                col("term_id").is_in(
                    db::table("terms")
                        .select(["id"])
                        .filter(col("taxonomy").eq(slug.as_str())),
                ),
            )
            .delete()
            .await?;

        for term_id in ids {
            create!(EntryTerm { entry_id, term_id }).await?;
        }
    }

    Ok(())
}

/// The terms each of the given entries is filed under.
pub async fn of_entries(entry_ids: &[u64]) -> laravel::Result<HashMap<u64, Vec<Term>>> {
    let mut filed: HashMap<u64, Vec<Term>> = HashMap::new();

    if entry_ids.is_empty() {
        return Ok(filed);
    }

    let links = EntryTerm::query()
        .filter(EntryTerm::entry_id.is_in(entry_ids.to_vec()))
        .order_by(EntryTerm::id)
        .get()
        .await?;

    if links.is_empty() {
        return Ok(filed);
    }

    let terms: HashMap<u64, Term> = Term::find_many(links.iter().map(|link| link.term_id).collect::<Vec<_>>())
        .await?
        .into_iter()
        .map(|term| (term.id, term))
        .collect();

    for link in links {
        if let Some(term) = terms.get(&link.term_id) {
            filed.entry(link.entry_id).or_default().push(term.clone());
        }
    }

    Ok(filed)
}

/// An entry's term IDs by taxonomy, as the editor submits them.
pub async fn ids_of_entry(entry_id: u64) -> laravel::Result<BTreeMap<String, Vec<u64>>> {
    let mut ids: BTreeMap<String, Vec<u64>> = BTreeMap::new();

    for term in of_entries(&[entry_id]).await?.remove(&entry_id).unwrap_or_default() {
        ids.entry(term.taxonomy).or_default().push(term.id);
    }

    Ok(ids)
}

/// How many live entries are filed under each term of a taxonomy.
pub async fn live_counts(taxonomy: &str) -> laravel::Result<HashMap<u64, u64>> {
    let filed: Vec<u64> = db::table("entry_terms as filed")
        .join("terms as term", col("term.id").eq(col("filed.term_id")))
        .join("entries as entry", col("entry.id").eq(col("filed.entry_id")))
        .filter(col("term.taxonomy").eq(taxonomy))
        .filter(col("entry.status").eq("published"))
        .pluck("filed.term_id")
        .await?;

    let mut counts = HashMap::new();
    for term_id in filed {
        *counts.entry(term_id).or_default() += 1;
    }

    Ok(counts)
}

/// The parent and slug of each term whose address includes the terms above it.
pub type Parents = HashMap<u64, (Option<u64>, String)>;

/// Loads what `path` needs to place terms under their parents. Only
/// taxonomies whose permalink has `{parents}` are read.
pub async fn parents(taxonomies: &HashMap<String, Taxonomy>) -> laravel::Result<Parents> {
    let nesting: Vec<String> = taxonomies
        .values()
        .filter(|taxonomy| taxonomy.serves_pages() && taxonomy.nests_parents())
        .map(|taxonomy| taxonomy.slug.clone())
        .collect();

    if nesting.is_empty() {
        return Ok(Parents::new());
    }

    Ok(Term::query()
        .filter(Term::taxonomy.is_in(nesting))
        .get()
        .await?
        .into_iter()
        .map(|term| (term.id, (term.parent_id, term.slug)))
        .collect())
}

/// Where a term's page lives, or `None` when its taxonomy has no pages.
pub fn path(taxonomy: &Taxonomy, term: &Term, languages: &Languages, parents: &Parents) -> Option<String> {
    if !taxonomy.serves_pages() {
        return None;
    }

    let mut above = Vec::new();
    let mut next = term.parent_id;

    // The cap guards against terms that were made each other's parent.
    while let Some((parent, slug)) = next.and_then(|id| parents.get(&id)).filter(|_| above.len() < 20) {
        above.push(slug.as_str());
        next = *parent;
    }
    above.reverse();

    let path = taxonomy
        .pattern()
        .replace("{parents}", &above.join("/"))
        .replace("{term}", &term.slug)
        .replace("//", "/");

    Some(format!("{}{path}", languages.prefix(term.language.as_deref())))
}

/// A term as an entry lists it.
pub fn summary(taxonomy: &Taxonomy, term: &Term, languages: &Languages, parents: &Parents) -> Value {
    let mut summary = json!({
        "id": term.id,
        "taxonomy": term.taxonomy,
        "name": term.name,
        "slug": term.slug,
        "parent_id": term.parent_id,
        "path": path(taxonomy, term, languages, parents),
    });

    if languages.enabled() {
        summary["language"] = json!(languages.code_of(term.language.as_deref()));
    }

    summary
}

/// A term in full, with its custom fields shaped for the API.
pub async fn present(presenter: &Presenter, taxonomy: &Taxonomy, term: &Term, count: u64) -> laravel::Result<Value> {
    let definitions = presenter.schema.api_fields_for(&location(&taxonomy.slug));

    let mut references = References::default();
    fields::collect_references(&definitions, &term.fields, &mut references);
    let resolved = presenter.resolve(references).await?;

    let languages = &presenter.languages;
    let parents = &presenter.term_parents;
    let mut presented = summary(taxonomy, term, languages, parents);
    presented["description"] = json!(term.description);
    presented["url"] = json!(path(taxonomy, term, languages, parents).map(|path| absolute_url(&path)));

    if languages.enabled() {
        let mut translations = Map::new();

        if let Some(group) = term.translation_group {
            for sibling in Term::query()
                .filter(Term::translation_group.eq(group))
                .filter(Term::id.ne(term.id))
                .order_by(Term::id)
                .get()
                .await?
            {
                translations.insert(
                    languages.code_of(sibling.language.as_deref()).to_owned(),
                    summary(taxonomy, &sibling, languages, parents),
                );
            }
        }

        presented["translations"] = Value::Object(translations);
    }

    presented["count"] = json!(count);
    presented["fields"] = Value::Object(fields::format(&definitions, &term.fields, &resolved));

    Ok(presented)
}

/// A term as its own page: in full, with the `<head>` a frontend renders for it.
pub async fn present_page(
    presenter: &Presenter,
    taxonomy: &Taxonomy,
    term: &Term,
    count: u64,
) -> laravel::Result<Value> {
    let mut presented = present(presenter, taxonomy, term, count).await?;

    if let Some(path) = path(taxonomy, term, &presenter.languages, &presenter.term_parents) {
        let settings: SeoSettings = Setting::read(SeoSettings::KEY).await?;
        presented["seo"] = seo::term_head(taxonomy, term, &path, &presenter.general, &settings);
    }

    Ok(presented)
}

pub fn location(taxonomy: &str) -> Location<'_> {
    Location {
        target: Target::Term,
        taxonomy: Some(taxonomy),
        ..Location::default()
    }
}

/// Groups terms by taxonomy for an entry's API output.
pub fn grouped(terms: &[Term], presenter: &Presenter) -> Map<String, Value> {
    let mut groups: Map<String, Value> = Map::new();

    for term in terms {
        let Some(taxonomy) = presenter
            .taxonomies
            .get(&term.taxonomy)
            .filter(|taxonomy| taxonomy.is_public)
        else {
            continue;
        };

        if let Value::Array(group) = groups.entry(&term.taxonomy).or_insert_with(|| json!([])) {
            group.push(summary(taxonomy, term, &presenter.languages, &presenter.term_parents));
        }
    }

    groups
}

/// The page of every public term that has published entries, as
/// `(taxonomy slug, path)`, for sitemaps.
pub async fn archives(presenter: &Presenter) -> laravel::Result<Vec<(String, String)>> {
    let mut archives = Vec::new();

    let mut taxonomies: Vec<&Taxonomy> = presenter
        .taxonomies
        .values()
        .filter(|taxonomy| taxonomy.serves_pages())
        .collect();
    taxonomies.sort_by_key(|taxonomy| taxonomy.id);

    for taxonomy in taxonomies {
        let counts = live_counts(&taxonomy.slug).await?;

        for term in Term::query()
            .filter(Term::taxonomy.eq(&taxonomy.slug))
            .order_by(Term::id)
            .get()
            .await?
        {
            if let Some(path) = path(taxonomy, &term, &presenter.languages, &presenter.term_parents)
                && counts.contains_key(&term.id)
            {
                archives.push((taxonomy.slug.clone(), path));
            }
        }
    }

    Ok(archives)
}
