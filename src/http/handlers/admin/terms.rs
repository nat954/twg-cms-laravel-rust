use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::http::NoContent;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::{Listing, reject_invalid_fields};
use crate::cms::content::{self, Presenter, Schema};
use crate::cms::fields::{self, FieldErrors};
use crate::cms::languages::Languages;
use crate::cms::terms;
use crate::models::{Taxonomy, Term};

#[laravel::query]
pub struct TermFilters {
    taxonomy: String,
    language: Option<String>,
}

pub async fn index(Query(listing): Query<Listing>, Query(filters): Query<TermFilters>) -> laravel::Result<Json<Value>> {
    let mut query = Term::query().filter(Term::taxonomy.eq(&filters.taxonomy));

    if let Some(search) = &listing.search {
        query = query.filter(Term::name.contains(search) | Term::slug.contains(search));
    }

    let languages = Languages::load().await?;
    if let Some(code) = filters.language.as_deref().filter(|code| languages.knows(code)) {
        query = if languages.is_default(Some(code)) {
            query.filter(Term::language.is_null() | Term::language.eq(code))
        } else {
            query.filter(Term::language.eq(code))
        };
    }

    let total = query.clone().count().await?;
    let terms = query
        .order_by(Term::name)
        .limit(u64::from(listing.per_page))
        .offset(listing.offset())
        .get()
        .await?;

    let filed: Vec<u64> = db::table("entry_terms")
        .filter(col("term_id").is_in(terms.iter().map(|term| term.id).collect::<Vec<_>>()))
        .pluck("term_id")
        .await?;
    let mut counts: HashMap<u64, u64> = HashMap::new();
    for term_id in filed {
        *counts.entry(term_id).or_default() += 1;
    }

    let rows: Vec<Value> = terms
        .iter()
        .map(|term| {
            let mut row = json!(term);
            row["count"] = json!(counts.get(&term.id).copied().unwrap_or_default());
            row
        })
        .collect();

    let schema = Schema::load().await?;

    Ok(Json(json!({
        "data": rows,
        "meta": listing.meta(total),
        "field_definitions": schema.fields_for(&terms::location(&filters.taxonomy)),
        "field_groups": field_groups(&schema, &filters.taxonomy),
    })))
}

/// One term with the field groups its editor shows and the address of its page.
pub async fn show(term: Term) -> laravel::Result<Json<Value>> {
    let presenter = Presenter::load(true).await?;
    let path = presenter
        .taxonomies
        .get(&term.taxonomy)
        .and_then(|taxonomy| terms::path(taxonomy, &term, &presenter.languages, &presenter.term_parents));

    Ok(Json(json!({
        "field_groups": field_groups(&presenter.schema, &term.taxonomy),
        "path": path,
        "data": term,
    })))
}

fn field_groups(schema: &Schema, taxonomy: &str) -> Vec<Value> {
    schema
        .groups_for(&terms::location(taxonomy))
        .into_iter()
        .map(|group| json!({ "id": group.id, "key": group.key, "title": group.title, "fields": schema.resolve(&group.fields) }))
        .collect()
}

#[laravel::input]
#[validate(authenticated)]
pub struct TermInput {
    /// Only read when creating: a term stays in its taxonomy.
    #[validate(exists(Taxonomy::slug))]
    taxonomy: Option<String>,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(200))]
    slug: Option<String>,
    #[validate(max_length(5000))]
    description: Option<String>,
    parent_id: Option<u64>,
    #[serde(default)]
    fields: Value,
    #[validate(max_length(20))]
    language: Option<String>,
    /// The term this one translates.
    translation_of: Option<u64>,
}

pub async fn store(Valid(input): Valid<TermInput>) -> laravel::Result<(StatusCode, Json<Value>)> {
    let Some(taxonomy) = input.taxonomy.clone() else {
        invalid!(taxonomy => "Say which taxonomy the term belongs to.");
    };

    let slug = free_slug(&taxonomy, input.slug.as_deref().unwrap_or(&input.name), None).await?;
    let parent_id = parent_in(&taxonomy, input.parent_id, None).await?;
    let fields = field_values(&taxonomy, &input.fields).await?;
    let (language, translation_group) = translation(&input, &taxonomy, None).await?;

    let term = create!(Term {
        taxonomy,
        parent_id,
        name: &input.name,
        slug,
        description: input.description.clone(),
        fields,
        language,
        translation_group,
    })
    .await?;

    content::changed("term", "created", term.id, None).await?;

    Ok((StatusCode::CREATED, Json(json!({ "data": term }))))
}

pub async fn update(mut term: Term, Valid(input): Valid<TermInput>) -> laravel::Result<Json<Value>> {
    let slug = free_slug(
        &term.taxonomy,
        input.slug.as_deref().unwrap_or(&input.name),
        Some(term.id),
    )
    .await?;
    let parent_id = parent_in(&term.taxonomy, input.parent_id, Some(term.id)).await?;
    let fields = field_values(&term.taxonomy, &input.fields).await?;
    let (language, translation_group) = translation(&input, &term.taxonomy, Some(&term)).await?;

    update!(term {
        parent_id,
        name: &input.name,
        slug,
        description: input.description.clone(),
        fields,
        language,
        translation_group,
    })
    .await?;

    content::changed("term", "updated", term.id, None).await?;

    Ok(Json(json!({ "data": term })))
}

pub async fn destroy(term: Term) -> laravel::Result<NoContent> {
    let id = term.id;

    term.delete().await?;

    content::changed("term", "deleted", id, None).await?;

    Ok(NoContent)
}

/// The language and translation group a submitted term ends up with.
async fn translation(
    input: &TermInput,
    taxonomy: &str,
    term: Option<&Term>,
) -> laravel::Result<(Option<String>, Option<u64>)> {
    let languages = Languages::load().await?;

    if !languages.enabled() {
        return Ok((
            term.and_then(|term| term.language.clone()),
            term.and_then(|term| term.translation_group),
        ));
    }

    if let Some(code) = input.language.as_deref()
        && !languages.knows(code)
    {
        invalid!(language => "This is not one of the site's languages.");
    }
    let language = languages.stored(input.language.as_deref());

    let Some(source_id) = input.translation_of else {
        return Ok((language, term.and_then(|term| term.translation_group)));
    };

    let source = Term::find(source_id)
        .await?
        .filter(|source| source.taxonomy == taxonomy && Some(source.id) != term.map(|term| term.id));
    let Some(mut source) = source else {
        invalid!(translation_of => "The original must be another term of the same taxonomy.");
    };

    let group = source.translation_group.unwrap_or(source.id);
    let taken = Term::query()
        .filter(Term::translation_group.eq(group) | Term::id.eq(source.id))
        .filter(Term::id.ne(term.map(|term| term.id).unwrap_or_default()))
        .get()
        .await?
        .iter()
        .any(|sibling| languages.code_of(sibling.language.as_deref()) == languages.code_of(language.as_deref()));

    if taken {
        invalid!(language => "That term already exists in this language.");
    }

    if source.translation_group.is_none() {
        update!(source {
            translation_group: group
        })
        .await?;
    }

    Ok((language, Some(group)))
}

async fn free_slug(taxonomy: &str, wanted: &str, ignoring: Option<u64>) -> laravel::Result<String> {
    let slug = wanted.ascii().slug().to_string();

    if slug.is_empty() {
        invalid!(slug => "The slug needs at least one letter or number.");
    }

    let taken = Term::query()
        .filter(Term::taxonomy.eq(taxonomy))
        .filter(Term::slug.eq(&slug))
        .filter(Term::id.ne(ignoring.unwrap_or_default()))
        .exists()
        .await?;

    if taken {
        invalid!(slug => "Another term in this taxonomy already uses this slug.");
    }

    Ok(slug)
}

async fn parent_in(taxonomy: &str, parent_id: Option<u64>, term_id: Option<u64>) -> laravel::Result<Option<u64>> {
    let Some(parent_id) = parent_id else {
        return Ok(None);
    };

    let parent = Term::find(parent_id)
        .await?
        .filter(|parent| parent.taxonomy == taxonomy && Some(parent.id) != term_id);

    if parent.is_none() {
        invalid!(parent_id => "The parent must be another term of the same taxonomy.");
    }

    Ok(Some(parent_id))
}

async fn field_values(taxonomy: &str, submitted: &Value) -> laravel::Result<Value> {
    let definitions = Schema::load().await?.fields_for(&terms::location(taxonomy));
    let mut errors = FieldErrors::default();
    let values = fields::sanitize(&definitions, submitted, "fields", &mut errors);
    reject_invalid_fields(errors)?;

    Ok(Value::Object(values))
}
