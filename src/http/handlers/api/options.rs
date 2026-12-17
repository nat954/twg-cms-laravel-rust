use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::cms::cache;
use crate::cms::content::Presenter;
use crate::models::OptionsPage;

/// Every options page's values, keyed by the page's slug.
pub async fn index(request: Request) -> laravel::Result<Response> {
    cache::respond(&request, Some("options".to_owned()), async {
        let presenter = Presenter::load(false).await?;
        let mut options = Map::new();

        for page in OptionsPage::query()
            .filter(OptionsPage::show_in_api.eq(true))
            .get()
            .await?
        {
            options.insert(page.slug.clone(), Value::Object(presenter.options(&page).await?));
        }

        Ok(json!({ "data": options }))
    })
    .await
}

pub async fn show(Params(page): Params<String>, request: Request) -> laravel::Result<Response> {
    cache::respond(&request, Some(format!("options:{page}")), async {
        let page = OptionsPage::query()
            .filter(OptionsPage::slug.eq(&page))
            .filter(OptionsPage::show_in_api.eq(true))
            .first_or_fail()
            .await?;

        Ok(json!({ "data": Presenter::load(false).await?.options(&page).await? }))
    })
    .await
}
