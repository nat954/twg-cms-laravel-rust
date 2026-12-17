use std::collections::HashMap;

use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::cms::content::{self, path_for};
use crate::cms::languages::Languages;
use crate::models::{Entry, PostType};

pub async fn index() -> laravel::Result<Json<Value>> {
    let post_types = PostType::query()
        .order_by(PostType::menu_position)
        .order_by(PostType::id)
        .get()
        .await?;

    Ok(Json(json!({ "data": post_types })))
}

#[laravel::input(fills = PostType)]
#[validate(authenticated)]
pub struct NewPostType {
    #[validate(required, max_length(40), alpha_dash, ascii, lowercase, unique(PostType::slug))]
    slug: String,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(255))]
    singular_name: String,
    #[validate(max_length(1000))]
    description: Option<String>,
    #[validate(max_length(60))]
    icon: Option<String>,
    #[validate(max_length(120))]
    rewrite_slug: Option<String>,
    #[serde(default)]
    hierarchical: bool,
    #[serde(default)]
    has_archive: bool,
    #[serde(default)]
    is_public: bool,
    #[serde(default)]
    supports: Vec<String>,
    #[serde(default)]
    menu_position: i32,
}

pub async fn store(Valid(input): Valid<NewPostType>) -> laravel::Result<Created<PostType>> {
    let post_type = create!(PostType { ..input }).await?;

    content::changed("post_type", "created", post_type.id, None).await?;

    Ok(Created(post_type))
}

#[laravel::input(fills = PostType)]
#[validate(authenticated)]
pub struct EditPostType {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(255))]
    singular_name: String,
    #[validate(max_length(1000))]
    description: Option<String>,
    #[validate(max_length(60))]
    icon: Option<String>,
    #[validate(max_length(120))]
    rewrite_slug: Option<String>,
    #[serde(default)]
    hierarchical: bool,
    #[serde(default)]
    has_archive: bool,
    #[serde(default)]
    is_public: bool,
    #[serde(default)]
    supports: Vec<String>,
    #[serde(default)]
    menu_position: i32,
}

pub async fn update(mut post_type: PostType, Valid(input): Valid<EditPostType>) -> laravel::Result<Json<Value>> {
    let previous_base = post_type.base_path();

    update!(post_type { ..input }).await?;

    if post_type.base_path() != previous_base {
        move_entries(&post_type).await?;
    }

    content::changed("post_type", "updated", post_type.id, None).await?;

    Ok(Json(json!({ "data": post_type })))
}

/// Deleting a type deletes its entries with it.
pub async fn destroy(post_type: PostType) -> laravel::Result<NoContent> {
    if post_type.is_system {
        return Err(laravel::abort_with(422, "Built-in post types cannot be deleted."));
    }

    Entry::query()
        .filter(Entry::post_type.eq(&post_type.slug))
        .delete()
        .await?;

    let id = post_type.id;
    post_type.delete().await?;

    content::changed("post_type", "deleted", id, None).await?;

    Ok(NoContent)
}

/// A new URL prefix moves every entry of the type, top-level entries first.
async fn move_entries(post_type: &PostType) -> laravel::Result<()> {
    let post_types = HashMap::from([(post_type.slug.clone(), post_type.clone())]);

    let roots = Entry::query()
        .filter(Entry::post_type.eq(&post_type.slug))
        .filter(Entry::parent_id.is_null())
        .get()
        .await?;

    let languages = Languages::load().await?;

    for mut entry in roots {
        let path = path_for(
            post_type,
            &entry.slug,
            None,
            &languages.prefix(entry.language.as_deref()),
        );

        update!(entry { path }).await?;

        content::refresh_descendant_paths(&entry, &post_types).await?;
    }

    Ok(())
}
