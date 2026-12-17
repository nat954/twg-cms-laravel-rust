use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::cms::access::{AccessCache, is_known_capability};
use crate::models::{Role, User};

pub async fn index() -> laravel::Result<Json<Value>> {
    let roles = Role::query().order_by(Role::id).get().await?;

    Ok(Json(json!({ "data": roles })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewRole {
    #[validate(required, max_length(60), alpha_dash, ascii, lowercase, unique(Role::slug))]
    slug: String,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(1000))]
    description: Option<String>,
    #[serde(default)]
    capabilities: Vec<String>,
}

pub async fn store(Valid(input): Valid<NewRole>) -> laravel::Result<Created<Role>> {
    let capabilities = known(&input.capabilities)?;

    let role = create!(Role {
        slug: &input.slug,
        name: &input.name,
        description: input.description.clone(),
        capabilities,
    })
    .await?;

    laravel::resolve::<AccessCache>().await?.forget_roles();

    Ok(Created(role))
}

#[laravel::input]
#[validate(authenticated)]
pub struct EditRole {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(1000))]
    description: Option<String>,
    #[serde(default)]
    capabilities: Vec<String>,
}

pub async fn update(mut role: Role, Valid(input): Valid<EditRole>) -> laravel::Result<Json<Value>> {
    let capabilities = known(&input.capabilities)?;

    if role.slug == "administrator" && !capabilities.iter().any(|capability| capability == "*") {
        invalid!(capabilities => "Administrators always keep every capability.");
    }

    update!(role {
        name: &input.name,
        description: input.description.clone(),
        capabilities
    })
    .await?;

    laravel::resolve::<AccessCache>().await?.forget_roles();

    Ok(Json(json!({ "data": role })))
}

pub async fn destroy(role: Role) -> laravel::Result<NoContent> {
    if role.is_system {
        return Err(laravel::abort_with(422, "Built-in roles cannot be deleted."));
    }

    if User::query().filter(User::role.eq(&role.slug)).exists().await? {
        return Err(laravel::abort_with(
            422,
            "Move this role's users to another role first.",
        ));
    }

    role.delete().await?;

    laravel::resolve::<AccessCache>().await?.forget_roles();

    Ok(NoContent)
}

fn known(capabilities: &[String]) -> laravel::Result<Vec<String>> {
    if let Some(unknown) = capabilities.iter().find(|capability| !is_known_capability(capability)) {
        invalid!(capabilities => format!("`{unknown}` is not a capability."));
    }

    let mut capabilities = capabilities.to_vec();
    capabilities.sort();
    capabilities.dedup();

    Ok(capabilities)
}
