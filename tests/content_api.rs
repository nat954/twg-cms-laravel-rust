use app::models::User;
use app::testing::{add_body_field, content_key_for, token_for};
use laravel::testing::prelude::*;

async fn publish(app: &Application, token: &str, entry: serde_json::Value) -> u64 {
    let response = app.post("/api/v1/admin/entries").token(token).json(entry).await;
    response.assert_created();

    response.json()["data"]["id"].as_u64().unwrap()
}

#[laravel::test]
async fn content_needs_an_api_key(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;

    app.get("/api/v1/entries/page").await.assert_unauthorized();
    app.get("/api/v1/entries/page")
        .token(content_key_for(&admin).await?)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn only_published_entries_are_listed(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let token = token_for(&editor).await?;
    let key = content_key_for(&editor).await?;

    publish(
        &app,
        &token,
        json!({ "post_type": "post", "title": "Live", "status": "published" }),
    )
    .await;
    publish(
        &app,
        &token,
        json!({ "post_type": "post", "title": "Still Writing", "status": "draft" }),
    )
    .await;
    publish(&app, &token, json!({ "post_type": "post", "title": "Next Year", "status": "published", "published_at": "2099-01-01T00:00:00Z" })).await;

    app.get("/api/v1/entries/post")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.title", "Live")
        .assert_json_path("data.0.path", "/blog/live")
        .assert_json_path("meta.total", 1);

    app.get("/api/v1/entries/post/still-writing")
        .token(&key)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn editors_preview_drafts_but_content_keys_never_do(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let subscriber = User::factory().create().await?;
    let token = token_for(&editor).await?;

    publish(
        &app,
        &token,
        json!({ "post_type": "page", "title": "Unfinished", "status": "draft" }),
    )
    .await;

    app.get("/api/v1/resolve?path=/unfinished&preview=1")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.status", "draft");

    app.get("/api/v1/resolve?path=/unfinished&preview=1")
        .token(token_for(&subscriber).await?)
        .await
        .assert_not_found();
    app.get("/api/v1/resolve?path=/unfinished&preview=1")
        .token(content_key_for(&editor).await?)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn paths_resolve_to_entries_the_front_page_and_redirects(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    let key = content_key_for(&admin).await?;

    let home = publish(
        &app,
        &token,
        json!({ "post_type": "page", "title": "Home", "status": "published" }),
    )
    .await;
    publish(
        &app,
        &token,
        json!({ "post_type": "page", "title": "About", "status": "published" }),
    )
    .await;

    app.put("/api/v1/admin/settings")
        .token(&token)
        .json(json!({ "settings": { "site_name": "Farmland", "front_page_id": home } }))
        .await
        .assert_ok();

    app.post("/api/v1/admin/seo/redirects")
        .token(&token)
        .json(json!({ "source": "/about-us/", "destination": "/about" }))
        .await
        .assert_created();
    app.post("/api/v1/admin/seo/redirects")
        .token(&token)
        .json(json!({ "source": "^/news/(.+)$", "destination": "/blog/$1", "is_regex": true, "status_code": 302 }))
        .await
        .assert_created();

    app.get("/api/v1/resolve?path=/")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("type", "entry")
        .assert_json_path("data.title", "Home")
        .assert_json_path("data.path", "/");

    app.get("/api/v1/resolve?path=/about/")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.title", "About");

    app.get("/api/v1/resolve?path=/about-us")
        .token(&key)
        .await
        .assert_ok()
        .assert_json(json!({
            "type": "redirect",
            "data": { "destination": "/about", "status_code": 301 },
        }));

    app.get("/api/v1/resolve?path=/news/big-launch")
        .token(&key)
        .await
        .assert_ok()
        .assert_json(json!({
            "type": "redirect",
            "data": { "destination": "/blog/big-launch", "status_code": 302 },
        }));

    app.get("/api/v1/resolve?path=/nowhere")
        .token(&key)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn responses_are_cached_until_content_changes(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let token = token_for(&editor).await?;
    let key = content_key_for(&editor).await?;

    let id = publish(
        &app,
        &token,
        json!({ "post_type": "page", "title": "Pricing", "status": "published" }),
    )
    .await;

    let first = app.get("/api/v1/entries/page/pricing").token(&key).await;
    first.assert_ok().assert_header("x-cms-cache", "miss");
    let etag = first.header("etag").unwrap().to_owned();

    app.get("/api/v1/entries/page/pricing")
        .token(&key)
        .await
        .assert_ok()
        .assert_header("x-cms-cache", "hit");

    app.get("/api/v1/entries/page/pricing")
        .token(&key)
        .header("if-none-match", &etag)
        .await
        .assert_status(304);

    app.patch(format!("/api/v1/admin/entries/{id}"))
        .token(&token)
        .json(json!({ "title": "Plans & Pricing" }))
        .await
        .assert_ok();

    app.get("/api/v1/entries/page/pricing")
        .token(&key)
        .header("if-none-match", &etag)
        .await
        .assert_ok()
        .assert_header("x-cms-cache", "miss")
        .assert_json_path("data.title", "Plans & Pricing");

    Ok(())
}

#[laravel::test]
async fn listings_paginate_search_and_sort(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let token = token_for(&editor).await?;
    let key = content_key_for(&editor).await?;

    add_body_field("post").await?;

    for (title, body) in [
        ("Apples", "Crisp and red."),
        ("Bananas", "Ripe and yellow."),
        ("Cherries", "Small and sweet."),
    ] {
        publish(
            &app,
            &token,
            json!({ "post_type": "post", "title": title, "status": "published", "fields": { "body": body } }),
        )
        .await;
    }

    app.get("/api/v1/entries/post?per_page=2&orderby=title")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_json_path("data.0.title", "Apples")
        .assert_json_path("meta.total", 3)
        .assert_json_path("meta.last_page", 2);

    app.get("/api/v1/entries/post?per_page=2&orderby=title&page=2")
        .token(&key)
        .await
        .assert_json_path("data.0.title", "Cherries");

    app.get("/api/v1/entries/post?search=banan")
        .token(&key)
        .await
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.title", "Bananas")
        .assert_json_missing_path("data.0.content");

    app.get("/api/v1/entries/post?search=SWEET")
        .token(&key)
        .await
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.title", "Cherries");

    app.get("/api/v1/entries/post?search=body")
        .token(&key)
        .await
        .assert_json_count_at("data", 0);

    app.get("/api/v1/entries/secret-type")
        .token(&key)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_site_endpoint_describes_the_site(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;

    app.get("/api/v1/site")
        .token(content_key_for(&admin).await?)
        .await
        .assert_ok()
        .assert_json_path("data.post_types.0.slug", "page")
        .assert_json_path("data.post_types.1.base_path", "/blog");

    Ok(())
}
