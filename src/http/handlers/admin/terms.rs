use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::http::NoContent;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::{Listing, reject_invalid_fields};
use crate::cms::content::{self, Schema};
use crate::cms::fields::{self, FieldErrors};
use crate::cms::terms;
use crate::models::{Taxonomy, Term};

#[laravel::query]
pub struct TermFilters {
    taxonomy: String,
}

pub async fn index(Query(listing): Query<Listing>, Query(filters): Query<TermFilters>) -> laravel::Result<Json<Value>> {
    let mut query = Term::query().filter(Term::taxonomy.eq(&filters.taxonomy));

    if let Some(search) = &listing.search {
        query = query.filter(Term::name.contains(search) | Term::slug.contains(search));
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

    let definitions = Schema::load().await?.fields_for(&terms::location(&filters.taxonomy));

    Ok(Json(
        json!({ "data": rows, "meta": listing.meta(total), "field_definitions": definitions }),
    ))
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
}

pub async fn store(Valid(input): Valid<TermInput>) -> laravel::Result<(StatusCode, Json<Value>)> {
    let Some(taxonomy) = input.taxonomy.clone() else {
        invalid!(taxonomy => "Say which taxonomy the term belongs to.");
    };

    let slug = free_slug(&taxonomy, input.slug.as_deref().unwrap_or(&input.name), None).await?;
    let parent_id = parent_in(&taxonomy, input.parent_id, None).await?;
    let fields = field_values(&taxonomy, &input.fields).await?;

    let term = create!(Term {
        taxonomy,
        parent_id,
        name: &input.name,
        slug,
        description: input.description.clone(),
        fields,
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

    update!(term {
        parent_id,
        name: &input.name,
        slug,
        description: input.description.clone(),
        fields,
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
