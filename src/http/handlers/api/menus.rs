use laravel::prelude::*;
use serde_json::json;

use crate::cms::cache;
use crate::cms::content::Presenter;
use crate::cms::languages::Languages;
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

#[laravel::query]
pub struct Lang {
    pub(crate) lang: Option<String>,
}

/// Finds a menu by its slug, or by the location it is assigned to. With
/// several languages on, `lang` picks the menu a location shows in that
/// language, falling back to the default language's menu.
pub async fn show(
    Params(menu): Params<String>,
    Query(lang): Query<Lang>,
    request: Request,
) -> laravel::Result<Response> {
    cache::respond(&request, Some(format!("menu:{menu}:{:?}", lang.lang)), async {
        let presenter = Presenter::load(false).await?;
        let candidates = Menu::query()
            .filter(Menu::slug.eq(&menu) | Menu::location.eq(&menu))
            .order_by(Menu::id)
            .get()
            .await?;

        let found = in_language(&candidates, &presenter.languages, lang.lang.as_deref(), |candidate| {
            candidate.slug == menu
        })
        .or_abort(404)?;

        Ok(json!({ "data": presenter.menu(found).await? }))
    })
    .await
}

/// The best of some menus for a language: one named outright, then one in the
/// language asked for, then one in the default language.
pub(crate) fn in_language<'a>(
    menus: &'a [Menu],
    languages: &Languages,
    asked: Option<&str>,
    named: impl Fn(&Menu) -> bool,
) -> Option<&'a Menu> {
    let wanted = languages.wanted(asked).unwrap_or(languages.default_code());
    let speaks = |menu: &&Menu, code: &str| languages.code_of(menu.language.as_deref()) == code;

    menus
        .iter()
        .find(|menu| named(menu))
        .or_else(|| menus.iter().find(|menu| speaks(menu, wanted)))
        .or_else(|| menus.iter().find(|menu| speaks(menu, languages.default_code())))
}
