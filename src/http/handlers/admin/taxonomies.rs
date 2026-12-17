use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::cms::content;
use crate::models::{PostType, Taxonomy, Term};

pub async fn index() -> laravel::Result<Json<Value>> {
    let taxonomies = Taxonomy::query()
        .order_by(Taxonomy::menu_position)
        .order_by(Taxonomy::id)
        .get()
        .await?;

    Ok(Json(json!({ "data": taxonomies })))
}

#[laravel::input(fills = Taxonomy)]
#[validate(authenticated)]
pub struct NewTaxonomy {
    #[validate(required, max_length(40), alpha_dash, ascii, lowercase, unique(Taxonomy::slug))]
    slug: String,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(255))]
    singular_name: String,
    #[validate(max_length(1000))]
    description: Option<String>,
    #[validate(max_length(120))]
    rewrite_slug: Option<String>,
    #[serde(default)]
    hierarchical: bool,
    #[serde(default)]
    is_public: bool,
    #[serde(default)]
    post_types: Vec<String>,
    #[serde(default)]
    menu_position: i32,
}

pub async fn store(Valid(input): Valid<NewTaxonomy>) -> laravel::Result<Created<Taxonomy>> {
    known_post_types(&input.post_types).await?;

    let taxonomy = create!(Taxonomy { ..input }).await?;

    content::changed("taxonomy", "created", taxonomy.id, None).await?;

    Ok(Created(taxonomy))
}

#[laravel::input(fills = Taxonomy)]
#[validate(authenticated)]
pub struct EditTaxonomy {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(255))]
    singular_name: String,
    #[validate(max_length(1000))]
    description: Option<String>,
    #[validate(max_length(120))]
    rewrite_slug: Option<String>,
    #[serde(default)]
    hierarchical: bool,
    #[serde(default)]
    is_public: bool,
    #[serde(default)]
    post_types: Vec<String>,
    #[serde(default)]
    menu_position: i32,
}

pub async fn update(mut taxonomy: Taxonomy, Valid(input): Valid<EditTaxonomy>) -> laravel::Result<Json<Value>> {
    known_post_types(&input.post_types).await?;

    update!(taxonomy { ..input }).await?;

    content::changed("taxonomy", "updated", taxonomy.id, None).await?;

    Ok(Json(json!({ "data": taxonomy })))
}

/// Deleting a taxonomy deletes its terms with it.
pub async fn destroy(taxonomy: Taxonomy) -> laravel::Result<NoContent> {
    if taxonomy.is_system {
        return Err(laravel::abort_with(422, "Built-in taxonomies cannot be deleted."));
    }

    Term::query().filter(Term::taxonomy.eq(&taxonomy.slug)).delete().await?;

    let id = taxonomy.id;
    taxonomy.delete().await?;

    content::changed("taxonomy", "deleted", id, None).await?;

    Ok(NoContent)
}

async fn known_post_types(slugs: &[String]) -> laravel::Result<()> {
    let known = PostType::query()
        .filter(PostType::slug.is_in(slugs.to_vec()))
        .count()
        .await?;

    if known != slugs.len() as u64 {
        invalid!(post_types => "Choose post types that exist.");
    }

    Ok(())
}
