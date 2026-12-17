use laravel::http::NoContent;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::reject_invalid_fields;
use crate::cms::content::{self, Schema};
use crate::cms::fields::{self, FieldDefinition, FieldErrors};
use crate::cms::languages::Languages;
use crate::cms::location::{Location, Target};
use crate::models::{Menu, MenuItem};

pub async fn index() -> laravel::Result<Json<Value>> {
    let menus = Menu::query().order_by(Menu::name).get().await?;

    Ok(Json(json!({ "data": menus })))
}

pub async fn show(menu: Menu) -> laravel::Result<Json<Value>> {
    let schema = Schema::load().await?;
    let location = Location {
        target: Target::MenuItem,
        menu: Some(&menu.slug),
        menu_location: menu.location.as_deref(),
        ..Location::default()
    };

    Ok(Json(json!({
        "item_field_definitions": schema.fields_for(&location),
        "field_definitions": schema.fields_for(&Location { target: Target::Menu, ..location.clone() }),
        "data": menu,
    })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct MenuInput {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(80), alpha_dash, ascii, lowercase)]
    slug: Option<String>,
    #[validate(max_length(80))]
    location: Option<String>,
    #[validate(max_length(20))]
    language: Option<String>,
    #[serde(default)]
    items: Value,
    #[serde(default)]
    fields: Value,
}

pub async fn store(Valid(input): Valid<MenuInput>) -> laravel::Result<(StatusCode, Json<Value>)> {
    let slug = input.slug.clone().unwrap_or_else(|| input.name.ascii().slug());

    if slug.is_empty() || Menu::query().filter(Menu::slug.eq(&slug)).exists().await? {
        invalid!(slug => "Choose a slug no other menu uses.");
    }

    let language = Languages::load().await?.stored(input.language.as_deref());
    release_location(input.location.as_deref(), language.as_deref(), None).await?;

    let (items, fields) = contents(&input, &slug).await?;
    let menu = create!(Menu {
        slug,
        name: &input.name,
        location: input.location.clone(),
        items,
        fields,
        language,
    })
    .await?;

    content::changed("menu", "created", menu.id, None).await?;

    Ok((StatusCode::CREATED, Json(json!({ "data": menu }))))
}

pub async fn update(mut menu: Menu, Valid(input): Valid<MenuInput>) -> laravel::Result<Json<Value>> {
    let language = Languages::load().await?.stored(input.language.as_deref());
    release_location(input.location.as_deref(), language.as_deref(), Some(menu.id)).await?;

    let (items, fields) = contents(&input, &menu.slug).await?;

    update!(menu {
        name: &input.name,
        location: input.location.clone(),
        items,
        fields,
        language,
    })
    .await?;

    content::changed("menu", "updated", menu.id, None).await?;

    Ok(Json(json!({ "data": menu })))
}

pub async fn destroy(menu: Menu) -> laravel::Result<NoContent> {
    let id = menu.id;

    menu.delete().await?;

    content::changed("menu", "deleted", id, None).await?;

    Ok(NoContent)
}

/// A location shows one menu per language, so assigning it takes it from
/// whichever menu had it in that language.
async fn release_location(location: Option<&str>, language: Option<&str>, keeping: Option<u64>) -> laravel::Result<()> {
    let Some(location) = location else {
        return Ok(());
    };

    let holders = Menu::query()
        .filter(Menu::location.eq(location))
        .filter(Menu::id.ne(keeping.unwrap_or_default()))
        .get()
        .await?;

    for mut holder in holders
        .into_iter()
        .filter(|holder| holder.language.as_deref() == language)
    {
        update!(holder {
            location: None::<String>
        })
        .await?;
    }

    Ok(())
}

async fn contents(input: &MenuInput, slug: &str) -> laravel::Result<(Vec<MenuItem>, Value)> {
    let mut items: Vec<MenuItem> = if input.items.is_null() {
        Vec::new()
    } else {
        match super::submitted(&input.items) {
            Ok(items) => items,
            Err(error) => invalid!(items => format!("The menu items are not valid: {error}.")),
        }
    };

    let schema = Schema::load().await?;
    let location = Location {
        target: Target::MenuItem,
        menu: Some(slug),
        menu_location: input.location.as_deref(),
        ..Location::default()
    };
    let item_fields = schema.fields_for(&location);
    let menu_fields = schema.fields_for(&Location {
        target: Target::Menu,
        ..location.clone()
    });

    let mut errors = FieldErrors::default();
    tidy(&mut items, &item_fields, "items", &mut errors);
    let fields = Value::Object(fields::sanitize(&menu_fields, &input.fields, "fields", &mut errors));
    reject_invalid_fields(errors)?;

    Ok((items, fields))
}

fn tidy(items: &mut [MenuItem], definitions: &[FieldDefinition], path: &str, errors: &mut FieldErrors) {
    for (index, item) in items.iter_mut().enumerate() {
        let path = format!("{path}.{index}");

        if item.id.is_empty() {
            item.id = laravel::str::random(10).to_lowercase();
        }

        if item.entry_id.is_none() && item.url.as_deref().is_none_or(str::is_empty) {
            errors
                .0
                .push((format!("{path}.url"), "A menu item needs a URL or an entry.".to_owned()));
        }

        item.fields = Value::Object(fields::sanitize(
            definitions,
            &item.fields,
            &format!("{path}.fields"),
            errors,
        ));

        tidy(&mut item.children, definitions, &format!("{path}.children"), errors);
    }
}
