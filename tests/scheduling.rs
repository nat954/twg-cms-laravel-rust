use app::cms::schedule;
use app::models::User;
use app::testing::{content_key_for, token_for};
use laravel::testing::prelude::*;

#[laravel::test]
async fn an_entry_published_for_later_goes_live_when_its_time_comes(app: Application) -> laravel::Result<()> {
    app.freeze_second();

    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    let key = content_key_for(&admin).await?;
    let tomorrow = laravel::now().plus(1.day()).timestamp();

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "post", "title": "Launch Day", "status": "published", "published_at": tomorrow }))
        .await
        .assert_created()
        .assert_json_path("data.status", "scheduled");

    schedule::publish_due().await?;
    app.get("/api/v1/entries/post/launch-day")
        .token(&key)
        .await
        .assert_not_found();
    app.get("/sitemap.xml").await.assert_dont_see("launch-day");

    app.travel(25.hours());
    schedule::publish_due().await?;

    app.get("/api/v1/entries/post/launch-day")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.status", "published")
        .assert_json_path("data.published_at", json!(tomorrow));

    Ok(())
}

#[laravel::test]
async fn scheduling_without_a_future_time_publishes_now(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;

    let id = app
        .post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "post", "title": "Right Away", "status": "scheduled" }))
        .await
        .assert_created()
        .assert_json_path("data.status", "published")
        .json()["data"]["id"]
        .as_u64()
        .unwrap();

    // Moving a live entry's date into the future takes it down until then.
    app.put(format!("/api/v1/admin/entries/{id}"))
        .token(&token)
        .json(json!({ "published_at": laravel::now().plus(2.days()).timestamp() }))
        .await
        .assert_ok()
        .assert_json_path("data.status", "scheduled");

    app.put(format!("/api/v1/admin/entries/{id}"))
        .token(&token)
        .json(json!({ "status": "draft" }))
        .await
        .assert_ok()
        .assert_json_path("data.status", "draft");

    Ok(())
}

#[laravel::test]
async fn contributors_cannot_schedule(app: Application) -> laravel::Result<()> {
    let contributor = User::factory().role("contributor").create().await?;

    app.post("/api/v1/admin/entries")
        .token(token_for(&contributor).await?)
        .json(json!({ "post_type": "post", "title": "Sneaky", "status": "scheduled", "published_at": laravel::now().plus(1.day()).timestamp() }))
        .await
        .assert_created()
        .assert_json_path("data.status", "pending");

    Ok(())
}
