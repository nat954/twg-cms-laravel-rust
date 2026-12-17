use app::models::User;
use app::testing::{content_key_for, token_for};
use laravel::testing::prelude::*;

#[laravel::test]
async fn menus_resolve_entry_links_and_nest(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    let key = content_key_for(&admin).await?;

    let about = app
        .post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "About Us", "status": "published" }))
        .await
        .json()["data"]["id"]
        .as_u64()
        .unwrap();
    let draft = app
        .post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "Coming Soon" }))
        .await
        .json()["data"]["id"]
        .as_u64()
        .unwrap();

    app.post("/api/v1/admin/field-groups")
        .token(&token)
        .json(json!({
            "title": "Menu Item Extras",
            "location": [[{ "param": "nav_menu_item", "operator": "==", "value": "location/primary" }]],
            "fields": [{ "label": "Icon", "name": "icon", "type": "text" }],
        }))
        .await
        .assert_created();

    app.post("/api/v1/admin/menus")
        .token(&token)
        .json(json!({
            "name": "Main Menu",
            "location": "primary",
            "items": [
                { "entry_id": about, "fields": { "icon": "info", "junk": true }, "children": [
                    { "label": "Docs", "url": "https://example.com/docs", "target": "_blank" },
                ] },
                { "entry_id": draft },
                { "id": "", "label": "Contact", "url": "/contact", "target": "" },
            ],
        }))
        .await
        .assert_created()
        .assert_json_path("data.slug", "main-menu");

    app.get("/api/v1/menus/primary")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.slug", "main-menu")
        .assert_json_count_at("data.items", 2)
        .assert_json_path("data.items.0.label", "About Us")
        .assert_json_path("data.items.0.path", "/about-us")
        .assert_json_path("data.items.0.fields.icon", "info")
        .assert_json_missing_path("data.items.0.fields.junk")
        .assert_json_path("data.items.0.children.0.url", "https://example.com/docs")
        .assert_json_path("data.items.0.children.0.target", "_blank")
        .assert_json_path("data.items.1.label", "Contact");

    app.get("/api/v1/menus/main-menu").token(&key).await.assert_ok();
    app.get("/api/v1/menus")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1);

    Ok(())
}

#[laravel::test]
async fn a_location_shows_one_menu(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;

    app.post("/api/v1/admin/menus")
        .token(&token)
        .json(json!({ "name": "Old", "location": "footer" }))
        .await
        .assert_created();
    app.post("/api/v1/admin/menus")
        .token(&token)
        .json(json!({ "name": "New", "location": "footer" }))
        .await
        .assert_created();

    app.get("/api/v1/admin/menus/old")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.location", json!(null));
    app.get("/api/v1/menus/footer")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.name", "New");

    Ok(())
}

#[laravel::test]
async fn menu_items_need_somewhere_to_go(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;

    app.post("/api/v1/admin/menus")
        .token(token_for(&admin).await?)
        .json(json!({ "name": "Broken", "items": [{ "label": "Nowhere" }] }))
        .await
        .assert_invalid(&["items.0.url"]);

    Ok(())
}

#[laravel::test]
async fn authors_cannot_manage_menus(app: Application) -> laravel::Result<()> {
    let author = User::factory().role("author").create().await?;

    app.post("/api/v1/admin/menus")
        .token(token_for(&author).await?)
        .json(json!({ "name": "Mine" }))
        .await
        .assert_forbidden();

    Ok(())
}
