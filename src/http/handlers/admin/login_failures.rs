//! Recent wrong passwords, newest first, so an admin can see who is guessing.

use laravel::prelude::*;
use serde_json::{Value, json};

use super::Listing;
use crate::models::LoginFailure;

pub async fn index(Query(listing): Query<Listing>) -> laravel::Result<Json<Value>> {
    let mut query = LoginFailure::query();

    if let Some(search) = &listing.search {
        query = query.filter(LoginFailure::ip.contains(search) | LoginFailure::login.contains(search));
    }

    let total = query.clone().count().await?;
    let failures = query
        .order_by(LoginFailure::id.desc())
        .limit(u64::from(listing.per_page))
        .offset(listing.offset())
        .get()
        .await?;

    Ok(Json(json!({ "data": failures, "meta": listing.meta(total) })))
}
