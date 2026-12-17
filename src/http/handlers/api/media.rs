use laravel::prelude::*;
use serde_json::json;

use crate::cms::cache;
use crate::cms::content::media_json;
use crate::models::Media;

pub async fn show(Params(id): Params<u64>, request: Request) -> laravel::Result<Response> {
    cache::respond(&request, Some(format!("media:{id}")), async {
        Ok(json!({ "data": media_json(&Media::find_or_fail(id).await?).await? }))
    })
    .await
}
