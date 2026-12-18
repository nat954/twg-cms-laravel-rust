use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::reject_invalid_fields;
use crate::cms::access::{self, is_known_capability};
use crate::cms::content::{self, Schema};
use crate::cms::fields::{self, FieldErrors};
use crate::cms::location::{Location, Target};
use crate::models::{OptionsPage, User};

pub async fn index() -> laravel::Result<Json<Value>> {
    let pages = OptionsPage::query()
        .order_by(OptionsPage::menu_position)
        .order_by(OptionsPage::id)
        .get()
        .await?;

    Ok(Json(json!({ "data": pages })))
}

#[laravel::input(fills = OptionsPage)]
#[validate(authenticated)]
pub struct NewOptionsPage {
    #[validate(required, max_length(80), alpha_dash, ascii, lowercase, unique(OptionsPage::slug))]
    slug: String,
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(255))]
    menu_title: Option<String>,
    #[validate(exists(OptionsPage::slug))]
    parent_slug: Option<String>,
    #[validate(max_length(60))]
    icon: Option<String>,
    #[fill(skip)]
    capability: Option<String>,
    #[serde(default)]
    menu_position: i32,
    #[fill(skip)]
    show_in_api: Option<bool>,
}

pub async fn store(Valid(input): Valid<NewOptionsPage>) -> laravel::Result<Created<OptionsPage>> {
    let capability = capability(input.capability.as_deref())?;

    let page = create!(OptionsPage {
        capability,
        show_in_api: input.show_in_api.unwrap_or(true),
        ..&input
    })
    .await?;

    content::changed("options_page", "created", page.id, None).await?;

    Ok(Created(page))
}

#[laravel::input(fills = OptionsPage)]
#[validate(authenticated)]
pub struct EditOptionsPage {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(255))]
    menu_title: Option<String>,
    #[validate(exists(OptionsPage::slug))]
    parent_slug: Option<String>,
    #[validate(max_length(60))]
    icon: Option<String>,
    #[fill(skip)]
    capability: Option<String>,
    #[serde(default)]
    menu_position: i32,
    #[fill(skip)]
    show_in_api: Option<bool>,
}

pub async fn update(
    mut options_page: OptionsPage,
    Valid(input): Valid<EditOptionsPage>,
) -> laravel::Result<Json<Value>> {
    let capability = capability(input.capability.as_deref())?;

    update!(options_page {
        capability,
        show_in_api: input.show_in_api.unwrap_or(true),
        ..&input
    })
    .await?;

    content::changed("options_page", "updated", options_page.id, None).await?;

    Ok(Json(json!({ "data": options_page })))
}

pub async fn destroy(options_page: OptionsPage) -> laravel::Result<NoContent> {
    let id = options_page.id;

    options_page.delete().await?;

    content::changed("options_page", "deleted", id, None).await?;

    Ok(NoContent)
}

/// A page's stored values with the fields its editor should show.
pub async fn values(
    Authenticated(user): Authenticated<User>,
    options_page: OptionsPage,
) -> laravel::Result<Json<Value>> {
    access::authorize(&user, &options_page.capability).await?;

    let schema = Schema::load().await?;
    let location = Location {
        target: Target::OptionsPage,
        options_page: Some(&options_page.slug),
        ..Location::default()
    };
    let groups: Vec<Value> = schema
        .groups_for(&location)
        .into_iter()
        .map(|group| json!({ "id": group.id, "key": group.key, "title": group.title, "fields": schema.resolve(&group.fields) }))
        .collect();

    Ok(Json(
        json!({ "data": options_page.fields, "page": options_page, "field_groups": groups }),
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct OptionValues {
    #[serde(default)]
    fields: Value,
}

pub async fn update_values(
    Authenticated(user): Authenticated<User>,
    mut options_page: OptionsPage,
    Valid(input): Valid<OptionValues>,
) -> laravel::Result<Json<Value>> {
    access::authorize(&user, &options_page.capability).await?;

    let schema = Schema::load().await?;
    let location = Location {
        target: Target::OptionsPage,
        options_page: Some(&options_page.slug),
        ..Location::default()
    };
    let mut errors = FieldErrors::default();
    let fields = Value::Object(fields::sanitize(
        &schema.fields_for(&location),
        &input.fields,
        "fields",
        &mut errors,
    ));
    reject_invalid_fields(errors)?;

    update!(options_page { fields }).await?;

    content::changed("options", "updated", options_page.id, None).await?;

    Ok(Json(json!({ "data": options_page.fields })))
}

fn capability(wanted: Option<&str>) -> laravel::Result<String> {
    let capability = wanted.unwrap_or("options.manage");

    if !is_known_capability(capability) || capability == "*" {
        laravel::validation::invalid!(capability => "Choose an existing capability.");
    }

    Ok(capability.to_owned())
}
