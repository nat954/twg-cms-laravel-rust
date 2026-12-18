use app::models::User;
use app::testing::token_for;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_setup_guide_follows_what_the_site_has(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;

    app.get("/api/v1/admin/dashboard")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.setup.named", false)
        .assert_json_path("data.setup.field_groups", false)
        .assert_json_path("data.setup.pages", false)
        .assert_json_path("data.setup.front_page", false)
        .assert_json_path("data.setup.team", false);

    app.put("/api/v1/admin/settings")
        .token(&token)
        .json(json!({ "settings": { "site_name": "Farmland" } }))
        .await
        .assert_ok();
    app.post("/api/v1/admin/field-groups")
        .token(&token)
        .json(json!({
            "title": "Page Content",
            "location": [[{ "param": "post_type", "operator": "==", "value": "page" }]],
            "fields": [{ "label": "Intro", "name": "intro", "type": "text" }],
        }))
        .await
        .assert_created();
    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "Home", "status": "published" }))
        .await
        .assert_created();
    User::factory().create().await?;

    app.get("/api/v1/admin/dashboard")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.setup.named", true)
        .assert_json_path("data.setup.field_groups", true)
        .assert_json_path("data.setup.pages", true)
        .assert_json_path("data.setup.front_page", false)
        .assert_json_path("data.setup.team", true);

    Ok(())
}
