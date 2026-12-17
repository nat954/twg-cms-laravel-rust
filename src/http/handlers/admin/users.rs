use laravel::hash::Password;
use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use super::{Listing, reject_invalid_fields};
use crate::cms::access::AccessCache;
use crate::cms::content::Schema;
use crate::cms::fields::{self, FieldErrors};
use crate::cms::location::{Location, Target};
use crate::models::{Role, User, UserStatus};

#[laravel::query]
pub struct UserFilters {
    role: Option<String>,
}

pub async fn index(Query(listing): Query<Listing>, Query(filters): Query<UserFilters>) -> laravel::Result<Json<Value>> {
    let mut query = User::query();

    if let Some(search) = &listing.search {
        query = query.filter(User::name.contains(search) | User::email.contains(search));
    }
    if let Some(role) = &filters.role {
        query = query.filter(User::role.eq(role));
    }

    let total = query.clone().count().await?;
    let users = query
        .order_by(User::name)
        .order_by(User::id)
        .limit(u64::from(listing.per_page))
        .offset(listing.offset())
        .get()
        .await?;

    Ok(Json(json!({ "data": users, "meta": listing.meta(total) })))
}

pub async fn show(user: User) -> laravel::Result<Json<Value>> {
    let schema = Schema::load().await?;
    let fields = schema.fields_for(&Location {
        target: Target::User,
        user_role: Some(&user.role),
        ..Location::default()
    });

    Ok(Json(json!({ "data": user, "field_definitions": fields })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewUser {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password)]
    password: Password,
    #[validate(required, exists(Role::slug))]
    role: String,
}

pub async fn store(Valid(input): Valid<NewUser>) -> laravel::Result<Created<User>> {
    let user = create!(User {
        name: &input.name,
        email: &input.email,
        password: &input.password,
        role: &input.role,
        email_verified_at: laravel::now(),
    })
    .await?;

    Ok(Created(user))
}

#[laravel::input]
#[validate(authenticated)]
pub struct EditUser {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = route("user")))]
    email: String,
    #[validate(password)]
    password: Option<Password>,
    #[validate(required, exists(Role::slug))]
    role: String,
    status: UserStatus,
    #[serde(default)]
    fields: Value,
}

pub async fn update(
    Authenticated(current): Authenticated<User>,
    mut user: User,
    Valid(input): Valid<EditUser>,
) -> laravel::Result<Json<Value>> {
    if current.id == user.id && (input.role != user.role || input.status != UserStatus::Active) {
        invalid!(role => "You cannot change your own role or suspend yourself.");
    }

    let schema = Schema::load().await?;
    let definitions = schema.fields_for(&Location {
        target: Target::User,
        user_role: Some(&input.role),
        ..Location::default()
    });
    let mut errors = FieldErrors::default();
    let fields = Value::Object(fields::sanitize(&definitions, &input.fields, "fields", &mut errors));
    reject_invalid_fields(errors)?;

    update!(user {
        name: &input.name,
        email: &input.email,
        role: &input.role,
        status: input.status,
        fields,
    })
    .await?;

    if let Some(password) = &input.password {
        update!(user { password }).await?;
    }

    laravel::resolve::<AccessCache>().await?.forget_tokens();

    Ok(Json(json!({ "data": user })))
}

pub async fn destroy(Authenticated(current): Authenticated<User>, user: User) -> laravel::Result<NoContent> {
    laravel::abort_if(current.id == user.id, 422)?;

    user.delete().await?;

    laravel::resolve::<AccessCache>().await?.forget_tokens();

    Ok(NoContent)
}
