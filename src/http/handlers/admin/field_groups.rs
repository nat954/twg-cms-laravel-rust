use std::collections::HashSet;

use laravel::http::NoContent;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, invalid};
use serde_json::{Value, json};

use crate::cms::content;
use crate::cms::fields::{FieldDefinition, FieldType};
use crate::cms::location::LocationRules;
use crate::models::FieldGroup;

pub async fn index() -> laravel::Result<Json<Value>> {
    let groups = FieldGroup::query()
        .order_by(FieldGroup::menu_order)
        .order_by(FieldGroup::title)
        .get()
        .await?;

    Ok(Json(json!({ "data": groups })))
}

pub async fn show(field_group: FieldGroup) -> Json<Value> {
    Json(json!({ "data": field_group }))
}

#[laravel::input]
#[validate(authenticated)]
pub struct FieldGroupInput {
    #[validate(max_length(120), alpha_dash, ascii)]
    key: Option<String>,
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(1000))]
    description: Option<String>,
    #[serde(default)]
    fields: Value,
    #[serde(default)]
    location: Value,
    #[serde(default)]
    menu_order: i32,
    #[validate(one_of(["normal", "side", "acf_after_title"]))]
    position: Option<String>,
    active: Option<bool>,
    show_in_api: Option<bool>,
}

pub async fn store(Valid(input): Valid<FieldGroupInput>) -> laravel::Result<(StatusCode, Json<Value>)> {
    let key = input
        .key
        .clone()
        .unwrap_or_else(|| format!("group_{}", laravel::str::random(13).to_lowercase()));

    if FieldGroup::query().filter(FieldGroup::key.eq(&key)).exists().await? {
        invalid!(key => "A field group with this key already exists.");
    }

    let group = create!(FieldGroup {
        key,
        title: &input.title,
        description: input.description.clone(),
        fields: definitions(&input.fields)?,
        location: location(&input.location)?,
        menu_order: input.menu_order,
        position: input.position.as_deref().unwrap_or("normal"),
        active: input.active.unwrap_or(true),
        show_in_api: input.show_in_api.unwrap_or(true),
    })
    .await?;

    content::changed("field_group", "created", group.id, None).await?;

    Ok((StatusCode::CREATED, Json(json!({ "data": group }))))
}

pub async fn update(mut field_group: FieldGroup, Valid(input): Valid<FieldGroupInput>) -> laravel::Result<Json<Value>> {
    update!(field_group {
        title: &input.title,
        description: input.description.clone(),
        fields: definitions(&input.fields)?,
        location: location(&input.location)?,
        menu_order: input.menu_order,
        position: input.position.as_deref().unwrap_or("normal"),
        active: input.active.unwrap_or(true),
        show_in_api: input.show_in_api.unwrap_or(true),
    })
    .await?;

    content::changed("field_group", "updated", field_group.id, None).await?;

    Ok(Json(json!({ "data": field_group })))
}

pub async fn destroy(field_group: FieldGroup) -> laravel::Result<NoContent> {
    let id = field_group.id;

    field_group.delete().await?;

    content::changed("field_group", "deleted", id, None).await?;

    Ok(NoContent)
}

/// Every field group in ACF's JSON export format.
pub async fn export() -> laravel::Result<Json<Vec<Value>>> {
    let groups = FieldGroup::query().order_by(FieldGroup::id).get().await?;

    Ok(Json(
        groups
            .iter()
            .map(|group| {
                json!({
                    "key": group.key,
                    "title": group.title,
                    "fields": group.fields,
                    "location": group.location,
                    "menu_order": group.menu_order,
                    "position": group.position,
                    "active": group.active,
                    "description": group.description.clone().unwrap_or_default(),
                    "show_in_rest": group.show_in_api,
                })
            })
            .collect(),
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Import {
    /// One field group, or a list of them, as ACF's "Export as JSON" writes them.
    groups: Value,
}

/// Creates or replaces field groups from an ACF JSON export, matched by key.
pub async fn import(Valid(input): Valid<Import>) -> laravel::Result<Json<Value>> {
    let groups = match &input.groups {
        Value::Array(groups) => groups.clone(),
        group @ Value::Object(_) => vec![group.clone()],
        _ => invalid!(groups => "Provide a field group or a list of field groups."),
    };

    let mut imported = Vec::new();

    for (index, group) in groups.iter().enumerate() {
        let text = |name: &str| group.get(name).and_then(Value::as_str).map(str::to_owned);
        let flag = |name: &str| group.get(name).map(crate::cms::fields::lenient::truthy);

        let (Some(key), Some(title)) = (text("key"), text("title")) else {
            invalid!(format!("groups.{index}") => "A field group needs a key and a title.");
        };

        let fields = definitions(group.get("fields").unwrap_or(&Value::Null))?;
        let location = location(group.get("location").unwrap_or(&Value::Null))?;
        let menu_order = group.get("menu_order").and_then(Value::as_i64).unwrap_or_default() as i32;
        let position = text("position").unwrap_or_else(|| "normal".to_owned());
        let active = flag("active").unwrap_or(true);
        let show_in_api = flag("show_in_rest").or_else(|| flag("show_in_api")).unwrap_or(true);
        let description = text("description").filter(|description| !description.is_empty());

        let stored = match FieldGroup::first_where(FieldGroup::key.eq(&key)).await? {
            Some(mut existing) => {
                update!(existing {
                    title,
                    description,
                    fields,
                    location,
                    menu_order,
                    position,
                    active,
                    show_in_api
                })
                .await?;
                existing
            }
            None => {
                create!(FieldGroup {
                    key,
                    title,
                    description,
                    fields,
                    location,
                    menu_order,
                    position,
                    active,
                    show_in_api
                })
                .await?
            }
        };

        imported.push(json!({ "id": stored.id, "key": stored.key, "title": stored.title }));
    }

    content::changed("field_group", "imported", 0, None).await?;

    Ok(Json(json!({ "data": imported })))
}

fn location(submitted: &Value) -> laravel::Result<LocationRules> {
    if submitted.is_null() {
        return Ok(Vec::new());
    }

    match serde_json::from_value(submitted.clone()) {
        Ok(rules) => Ok(rules),
        Err(_) => invalid!(location => "Location rules must be a list of rule groups."),
    }
}

/// Parses submitted definitions, gives each field a key and a name when one
/// is missing, and rejects sibling fields that share a name.
fn definitions(submitted: &Value) -> laravel::Result<Vec<FieldDefinition>> {
    if submitted.is_null() {
        return Ok(Vec::new());
    }

    let mut fields: Vec<FieldDefinition> = match serde_json::from_value(submitted.clone()) {
        Ok(fields) => fields,
        Err(error) => invalid!(fields => format!("The field definitions are not valid: {error}.")),
    };

    let mut errors = InvalidInput::new();
    complete(&mut fields, "fields", &mut errors);

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(fields)
}

fn complete(fields: &mut [FieldDefinition], path: &str, errors: &mut InvalidInput) {
    let mut names = HashSet::new();

    for (index, field) in fields.iter_mut().enumerate() {
        let path = format!("{path}.{index}");

        if field.key.is_empty() {
            field.key = format!("field_{}", laravel::str::random(13).to_lowercase());
        }

        if field.kind == FieldType::Unknown {
            errors.add(format!("{path}.type"), "This field type is not supported.");
        }

        let needs_name = !field.kind.is_presentational() && field.kind != FieldType::Clone;

        if field.name.is_empty() && needs_name {
            field.name = field.label.ascii().slug_with("_");
        }

        if needs_name && field.name.is_empty() {
            errors.add(format!("{path}.name"), "Give the field a name or a label.");
        } else if needs_name && !names.insert(field.name.clone()) {
            errors.add(
                format!("{path}.name"),
                format!("Another field here is already named `{}`.", field.name),
            );
        }

        complete(&mut field.sub_fields, &format!("{path}.sub_fields"), errors);

        for (layout_index, layout) in field.layouts.iter_mut().enumerate() {
            if layout.key.is_empty() {
                layout.key = format!("layout_{}", laravel::str::random(13).to_lowercase());
            }
            if layout.name.is_empty() {
                layout.name = layout.label.ascii().slug_with("_");
            }

            complete(
                &mut layout.sub_fields,
                &format!("{path}.layouts.{layout_index}.sub_fields"),
                errors,
            );
        }
    }
}
