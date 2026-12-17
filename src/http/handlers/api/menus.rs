use laravel::prelude::*;
use serde_json::json;

use crate::cms::cache;
use crate::cms::content::Presenter;
use crate::models::Menu;

pub async fn index(request: Request) -> laravel::Result<Response> {
    cache::respond(&request, Some("menus".to_owned()), async {
        let presenter = Presenter::load(false).await?;
        let mut menus = Vec::new();

        for menu in Menu::query().order_by(Menu::name).get().await? {
            menus.push(presenter.menu(&menu).await?);
        }

        Ok(json!({ "data": menus }))
    })
    .await
}

/// Finds a menu by its slug, or by the location it is assigned to.
pub async fn show(Params(menu): Params<String>, request: Request) -> laravel::Result<Response> {
    cache::respond(&request, Some(format!("menu:{menu}")), async {
        let menu = Menu::query()
            .filter(Menu::slug.eq(&menu) | Menu::location.eq(&menu))
            .order_by(Menu::id)
            .first_or_fail()
            .await?;

        Ok(json!({ "data": Presenter::load(false).await?.menu(&menu).await? }))
    })
    .await
}
