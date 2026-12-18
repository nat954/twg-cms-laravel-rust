use app::models::User;
use app::testing::{content_key_for, token_for};
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;

async fn manage_sites(app: &Application, token: &str) {
    app.put("/api/v1/admin/settings")
        .token(token)
        .json(json!({ "settings": { "site_name": "First Site", "multisite": true } }))
        .await
        .assert_ok();
}

/// A site's schema is real and outlives the test's transaction, so each test
/// names its own and deletes it at the end.
fn fresh_slug() -> String {
    format!("t_{}", laravel::str::random(10).to_lowercase())
}

#[laravel::test]
async fn each_site_keeps_its_own_content_users_and_keys(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    let key = content_key_for(&admin).await?;
    let disk = storage::fake("public")?;
    let slug = fresh_slug();
    let domain = format!("{}.example.test", slug.replace('_', "-"));

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "First Site Page", "status": "published" }))
        .await
        .assert_created();

    // Managing sites is off until the first site turns it on.
    app.get("/api/v1/admin/sites").token(&token).await.assert_not_found();
    manage_sites(&app, &token).await;

    app.post("/api/v1/admin/sites")
        .token(&token)
        .json(json!({
            "name": "Second Site",
            "slug": slug,
            "domains": [domain],
            "admin_name": "Site Admin",
            "admin_email": "owner@second.test",
            "admin_password": "a-long-enough-password",
        }))
        .await
        .assert_created()
        .assert_json_path("data.slug", slug.as_str());

    // The first site's tokens open nothing on the second site.
    app.get("/api/v1/entries/page")
        .header("host", &domain)
        .token(&key)
        .await
        .assert_unauthorized();

    let theirs = app
        .post("/api/v1/auth/login")
        .header("host", &domain)
        .json(json!({ "email": "owner@second.test", "password": "a-long-enough-password" }))
        .await
        .assert_ok()
        .json()["token"]
        .as_str()
        .unwrap()
        .to_owned();

    app.get("/api/v1/entries/page")
        .header("host", &domain)
        .token(&theirs)
        .await
        .assert_ok()
        .assert_json_count_at("data", 0);

    app.post("/api/v1/admin/entries")
        .header("host", &domain)
        .token(&theirs)
        .json(json!({ "post_type": "page", "title": "Second Site Page", "status": "published" }))
        .await
        .assert_created();

    app.get("/api/v1/entries/page")
        .header("host", &domain)
        .token(&theirs)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.title", "Second Site Page")
        .assert_json_path("data.0.url", format!("https://{domain}/second-site-page").as_str());

    app.get("/api/v1/entries/page")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.title", "First Site Page");

    let uploaded = app
        .post("/api/v1/admin/media")
        .header("host", &domain)
        .token(&theirs)
        .attach("file", Attachment::fake_image("barn.png", 40, 40))
        .await
        .assert_created()
        .json();
    let url = uploaded["data"]["url"].as_str().unwrap();
    let upload = url[url
        .find(&format!("sites/{slug}/"))
        .expect("the upload is in the site's folder")..]
        .to_owned();
    disk.assert_exists(&upload).await;

    // An administrator of the first site is handed a pass that signs them in to the second.
    let link = app
        .post("/api/v1/admin/site-visits")
        .token(&token)
        .json(json!({ "site": slug }))
        .await
        .assert_ok()
        .json()["url"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(link.contains(&domain));
    let arrival = &link[link.find("/admin/switch").unwrap()..];

    app.get(arrival)
        .header("host", &domain)
        .await
        .assert_redirect_to("/admin");
    app.get(arrival).await.assert_forbidden();
    app.get("/admin/switch?pass=made-up")
        .header("host", &domain)
        .await
        .assert_forbidden();
    app.post("/api/v1/admin/site-visits")
        .header("host", &domain)
        .token(&theirs)
        .json(json!({ "site": "" }))
        .await
        .assert_forbidden();

    // Only the first site manages sites.
    app.get("/api/v1/admin/sites")
        .header("host", &domain)
        .token(&theirs)
        .await
        .assert_not_found();

    app.delete(format!("/api/v1/admin/sites/{slug}"))
        .token(&token)
        .await
        .assert_unprocessable();
    app.delete(format!("/api/v1/admin/sites/{slug}?confirm={slug}"))
        .token(&token)
        .await
        .assert_no_content();

    disk.assert_missing(&upload).await;

    Ok(())
}

#[laravel::test]
async fn a_domain_belongs_to_one_site(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    let slug = fresh_slug();
    let domain = format!("{}.example.test", slug.replace('_', "-"));

    let site = |slug: String| {
        json!({
            "name": "A Site",
            "slug": slug,
            "domains": [domain],
            "admin_name": "Site Admin",
            "admin_email": "owner@second.test",
            "admin_password": "a-long-enough-password",
        })
    };

    manage_sites(&app, &token).await;

    app.post("/api/v1/admin/sites")
        .token(&token)
        .json(site(slug.clone()))
        .await
        .assert_created();
    app.post("/api/v1/admin/sites")
        .token(&token)
        .json(site(fresh_slug()))
        .await
        .assert_unprocessable();

    app.delete(format!("/api/v1/admin/sites/{slug}?confirm={slug}"))
        .token(&token)
        .await
        .assert_no_content();

    Ok(())
}
