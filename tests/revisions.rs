use app::models::{Revision, User};
use app::testing::{add_body_field, token_for};
use laravel::testing::prelude::*;

#[laravel::test]
async fn each_content_change_is_kept_and_can_be_restored(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let token = token_for(&editor).await?;
    add_body_field("page").await?;

    let id = app
        .post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "First title", "fields": { "body": "<p>First draft.</p>" } }))
        .await
        .json()["data"]["id"]
        .as_u64()
        .unwrap();

    app.put(format!("/api/v1/admin/entries/{id}"))
        .token(&token)
        .json(json!({ "title": "Second title", "fields": { "body": "<p>Second draft.</p>" } }))
        .await
        .assert_ok();

    // Changing only the status or order is not a new version of the content.
    app.put(format!("/api/v1/admin/entries/{id}"))
        .token(&token)
        .json(json!({ "menu_order": 4 }))
        .await
        .assert_ok();

    let revisions = app
        .get(format!("/api/v1/admin/entries/{id}/revisions"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_json_path("data.0.title", "Second title")
        .assert_json_path("data.0.author", editor.name.as_str())
        .assert_json_path("data.1.title", "First title")
        .json();
    let first = revisions["data"][1]["id"].as_u64().unwrap();

    app.get(format!("/api/v1/admin/revisions/{first}"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.fields.body", "<p>First draft.</p>");

    app.post(format!("/api/v1/admin/revisions/{first}/restoration"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.title", "First title")
        .assert_json_path("data.fields.body", "<p>First draft.</p>")
        .assert_json_path("data.menu_order", 4);

    app.get(format!("/api/v1/admin/entries/{id}/revisions"))
        .token(&token)
        .await
        .assert_json_count_at("data", 3);

    Ok(())
}

#[laravel::test]
async fn only_the_newest_revisions_are_kept(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let token = token_for(&editor).await?;

    let id = app
        .post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "Version 0" }))
        .await
        .json()["data"]["id"]
        .as_u64()
        .unwrap();

    for version in 1..=32 {
        app.put(format!("/api/v1/admin/entries/{id}"))
            .token(&token)
            .json(json!({ "title": format!("Version {version}") }))
            .await
            .assert_ok();
    }

    assert_eq!(Revision::query().filter(Revision::entry_id.eq(id)).count().await?, 30);

    app.get(format!("/api/v1/admin/entries/{id}/revisions"))
        .token(&token)
        .await
        .assert_json_path("data.29.title", "Version 3");

    Ok(())
}

#[laravel::test]
async fn authors_cannot_read_or_restore_revisions_of_others(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let author = User::factory().role("author").create().await?;
    let author_token = token_for(&author).await?;

    let id = app
        .post("/api/v1/admin/entries")
        .token(token_for(&editor).await?)
        .json(json!({ "post_type": "page", "title": "Editor's page" }))
        .await
        .json()["data"]["id"]
        .as_u64()
        .unwrap();
    let revision = Revision::query()
        .filter(Revision::entry_id.eq(id))
        .first_or_fail()
        .await?;

    app.get(format!("/api/v1/admin/entries/{id}/revisions"))
        .token(&author_token)
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/admin/revisions/{}/restoration", revision.id))
        .token(&author_token)
        .await
        .assert_forbidden();

    Ok(())
}
