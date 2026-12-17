use app::models::{Media, User};
use app::testing::{content_key_for, token_for};
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn images_upload_with_their_dimensions(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;

    let uploaded = app
        .post("/api/v1/admin/media")
        .token(&token)
        .form([("alt", "A paddock")])
        .attach("file", Attachment::fake_image("../../paddock.png", 1000, 500))
        .await
        .assert_created()
        .assert_json_path("data.filename", "paddock.png")
        .assert_json_path("data.mime_type", "image/png")
        .assert_json_path("data.width", 1000)
        .assert_json_path("data.height", 500)
        .assert_json_path("data.sizes.thumbnail.width", 300)
        .assert_json_path("data.sizes.thumbnail.height", 300)
        .assert_json_path("data.sizes.small.width", 480)
        .assert_json_path("data.sizes.small.height", 240)
        .assert_json_path("data.sizes.medium.width", 768)
        .assert_json_missing_path("data.sizes.large")
        .assert_json_path("data.alt", "A paddock")
        .json();

    let media = Media::find_or_fail(uploaded["data"]["id"].as_u64().unwrap()).await?;
    assert!(media.path.starts_with("media/"));
    disk.assert_exists(&media.path).await;
    assert!(uploaded["data"]["srcset"].as_str().unwrap().ends_with(" 1000w"));
    let small = media.sizes["small"].path.clone();
    assert_eq!(small, media.path.replace(".png", "-480x240.png"));
    disk.assert_exists(&small).await;

    app.get(format!("/api/v1/media/{}", media.id))
        .token(content_key_for(&admin).await?)
        .await
        .assert_ok()
        .assert_json_path("data.alt", "A paddock");

    app.put(format!("/api/v1/admin/media/{}", media.id))
        .token(&token)
        .json(json!({ "alt": "Sheep in a paddock" }))
        .await
        .assert_ok();
    app.get("/api/v1/admin/media?kind=image/")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.0.alt", "Sheep in a paddock");

    app.delete(format!("/api/v1/admin/media/{}", media.id))
        .token(&token)
        .await
        .assert_no_content();
    disk.assert_missing(&media.path).await;
    disk.assert_missing(&small).await;

    Ok(())
}

#[laravel::test]
async fn files_are_judged_by_their_contents(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let admin = User::factory().administrator().create().await?;

    app.post("/api/v1/admin/media")
        .token(token_for(&admin).await?)
        .attach(
            "file",
            Attachment::from_data(b"<?php echo 'hi';".to_vec(), "innocent.png"),
        )
        .await
        .assert_invalid(&["file"]);

    assert_eq!(Media::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn subscribers_cannot_upload(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let subscriber = User::factory().create().await?;

    app.post("/api/v1/admin/media")
        .token(token_for(&subscriber).await?)
        .attach("file", Attachment::fake_image("a.png", 10, 10))
        .await
        .assert_forbidden();

    Ok(())
}
