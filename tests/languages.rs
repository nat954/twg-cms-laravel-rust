use app::models::User;
use app::testing::{content_key_for, token_for};
use laravel::testing::prelude::*;
use serde_json::Value;

async fn admin() -> laravel::Result<(String, String)> {
    let admin = User::factory().administrator().create().await?;

    Ok((token_for(&admin).await?, content_key_for(&admin).await?))
}

async fn speak_french_too(app: &Application, token: &str, front_page_id: Option<u64>) {
    app.put("/api/v1/admin/settings")
        .token(token)
        .json(json!({ "settings": {
            "site_name": "Farmland",
            "language": "en",
            "multilingual": true,
            "languages": [
                { "code": "en", "name": "English", "locale": "en-NZ" },
                { "code": "fr", "name": "Français", "locale": "fr-FR" },
            ],
            "front_page_id": front_page_id,
        } }))
        .await
        .assert_ok();
}

async fn entry(app: &Application, token: &str, body: Value) -> Value {
    app.post("/api/v1/admin/entries")
        .token(token)
        .json(body)
        .await
        .assert_created()
        .json()["data"]
        .clone()
}

#[laravel::test]
async fn languages_are_off_until_a_site_turns_them_on(app: Application) -> laravel::Result<()> {
    let (token, key) = admin().await?;

    let about = entry(
        &app,
        &token,
        json!({ "post_type": "page", "title": "About", "status": "published" }),
    )
    .await;

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "À propos", "language": "fr", "translation_of": about["id"] }))
        .await
        .assert_unprocessable();

    let served = app
        .get("/api/v1/entries/page/about")
        .token(&key)
        .await
        .assert_ok()
        .json();
    assert!(served["data"].get("language").is_none());
    assert!(served["data"].get("translations").is_none());

    Ok(())
}

#[laravel::test]
async fn translations_are_linked_and_live_under_their_language(app: Application) -> laravel::Result<()> {
    let (token, key) = admin().await?;
    speak_french_too(&app, &token, None).await;

    let about = entry(
        &app,
        &token,
        json!({ "post_type": "page", "title": "About", "status": "published" }),
    )
    .await;
    let a_propos = entry(
        &app,
        &token,
        json!({
            "post_type": "page",
            "title": "À propos",
            "slug": "a-propos",
            "status": "published",
            "language": "fr",
            "translation_of": about["id"],
        }),
    )
    .await;

    assert_eq!(about["path"], "/about");
    assert_eq!(a_propos["path"], "/fr/a-propos");

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "Encore", "language": "fr", "translation_of": about["id"] }))
        .await
        .assert_unprocessable();

    app.get("/api/v1/resolve?path=/fr/a-propos")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.language", "fr")
        .assert_json_path("data.translations.en.path", "/about")
        .assert_json_path("data.seo.alternates.0.hreflang", "fr-FR")
        .assert_json_path("data.seo.alternates.1.hreflang", "en-NZ")
        .assert_json_path("data.seo.alternates.2.hreflang", "x-default");

    app.get("/api/v1/entries/page")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.title", "About");
    app.get("/api/v1/entries/page?lang=fr")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.title", "À propos");
    app.get("/api/v1/entries/page?lang=all")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2);

    app.get(format!("/api/v1/admin/entries/{}", about["id"]))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.language", "en")
        .assert_json_path("translations.0.language", "fr");

    Ok(())
}

#[laravel::test]
async fn the_front_page_has_a_home_in_each_language(app: Application) -> laravel::Result<()> {
    let (token, key) = admin().await?;
    speak_french_too(&app, &token, None).await;

    let home = entry(
        &app,
        &token,
        json!({ "post_type": "page", "title": "Home", "status": "published" }),
    )
    .await;
    entry(
        &app,
        &token,
        json!({ "post_type": "page", "title": "Accueil", "status": "published", "language": "fr", "translation_of": home["id"] }),
    )
    .await;
    speak_french_too(&app, &token, home["id"].as_u64()).await;

    app.get("/api/v1/resolve?path=/fr")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.title", "Accueil")
        .assert_json_path("data.path", "/fr")
        .assert_json_path("data.translations.en.path", "/");

    app.get("/api/v1/site?lang=fr")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.language", "fr")
        .assert_json_path("data.front_page.title", "Accueil")
        .assert_json_path("data.languages.1.path", "/fr");

    Ok(())
}

#[laravel::test]
async fn menus_and_terms_follow_the_language(app: Application) -> laravel::Result<()> {
    let (token, key) = admin().await?;
    speak_french_too(&app, &token, None).await;

    for (name, language) in [("Main Menu", "en"), ("Menu Principal", "fr")] {
        app.post("/api/v1/admin/menus")
            .token(&token)
            .json(json!({ "name": name, "location": "primary", "language": language, "items": [] }))
            .await
            .assert_created();
    }

    app.get("/api/v1/menus/primary")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.name", "Main Menu");
    app.get("/api/v1/menus/primary?lang=fr")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.name", "Menu Principal");

    let news = app
        .post("/api/v1/admin/terms")
        .token(&token)
        .json(json!({ "taxonomy": "category", "name": "News" }))
        .await
        .assert_created()
        .json()["data"]["id"]
        .clone();
    app.post("/api/v1/admin/terms")
        .token(&token)
        .json(json!({ "taxonomy": "category", "name": "Actualités", "slug": "actualites", "language": "fr", "translation_of": news }))
        .await
        .assert_created();

    app.get("/api/v1/terms/category?lang=fr")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.path", "/fr/category/actualites")
        .assert_json_path("data.0.translations.en.path", "/category/news");

    Ok(())
}
