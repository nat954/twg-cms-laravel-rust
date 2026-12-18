use app::models::User;
use app::testing::{content_key_for, token_for};
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn templates_are_listed_with_what_they_hold(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;

    app.get("/api/v1/admin/site-templates")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.0.slug", "priority-plumbing")
        .assert_json_path("data.0.name", "Priority Plumbing & Drainage")
        .assert_json_path("data.0.post_types.0.count", 7)
        .assert_json_path("data.0.post_types.3.name", "Suburbs")
        .assert_json_path("data.0.post_types.3.count", 84);

    Ok(())
}

#[laravel::test]
async fn the_priority_plumbing_template_builds_the_whole_site(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    let key = content_key_for(&admin).await?;

    app.post("/api/v1/admin/site-templates/priority-plumbing/applications")
        .token(&token)
        .await
        .assert_created()
        .assert_json_path("data.post_types", 3)
        .assert_json_path("data.terms", 2)
        .assert_json_path("data.field_groups", 9)
        .assert_json_path("data.options_pages", 3)
        .assert_json_path("data.forms", 2)
        .assert_json_path("data.entries", 108)
        .assert_json_path("data.menus", 5)
        .assert_json_path("data.media", 2);

    let home = app.get("/api/v1/resolve?path=/").token(&key).await.assert_ok().json();
    assert_eq!(home["data"]["title"], "Home");
    assert_eq!(home["data"]["fields"]["hero_highlight"], "drainage.");
    assert_eq!(home["data"]["fields"]["hero_form"]["slug"], "callback");
    assert_eq!(home["data"]["fields"]["sections"][0]["acf_fc_layout"], "service_tiles");
    assert_eq!(
        home["data"]["fields"]["sections"][0]["services"][0]["title"],
        "Maintenance & repairs"
    );

    let suburb = app
        .get("/api/v1/resolve?path=/plumber-takapuna")
        .token(&key)
        .await
        .assert_ok()
        .json();
    assert_eq!(suburb["data"]["type"], "suburb");
    assert_eq!(suburb["data"]["fields"]["region"]["title"], "North Shore");
    assert_eq!(suburb["data"]["fields"]["faqs"].as_array().map(Vec::len), Some(6));
    assert_eq!(suburb["data"]["fields"]["nearby"].as_array().map(Vec::len), Some(12));

    let service = app
        .get("/api/v1/resolve?path=/drain-unblocking")
        .token(&key)
        .await
        .assert_ok()
        .json();
    assert_eq!(service["data"]["fields"]["icon"], "drain");
    assert_eq!(service["data"]["terms"]["service_group"][0]["slug"], "drainage");

    app.get("/api/v1/options/business")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.phone_display", "021 135 2566")
        .assert_json_path_where("data.logo.id", |id: u64| id > 0);

    app.get("/api/v1/options/site-sections")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data.area_services", 8)
        .assert_json_path("data.callback_form.slug", "callback");

    app.get("/api/v1/menus/primary")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data.items", 4)
        .assert_json_path("data.items.0.children.0.children.0.label", "Maintenance & repairs");

    app.get("/api/v1/forms/enquiry")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data.fields", 7);

    app.post("/api/v1/admin/site-templates/priority-plumbing/applications")
        .token(&token)
        .await
        .assert_created()
        .assert_json_path("data.entries", 0)
        .assert_json_path("data.forms", 0)
        .assert_json_path("data.field_groups", 0);

    Ok(())
}

#[laravel::test]
async fn an_unknown_template_is_not_found(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;

    app.post("/api/v1/admin/site-templates/nope/applications")
        .token(&token)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_new_site_can_start_from_a_template(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    let slug = format!("t_{}", laravel::str::random(10).to_lowercase());
    let domain = format!("{}.example.test", slug.replace('_', "-"));

    app.put("/api/v1/admin/settings")
        .token(&token)
        .json(json!({ "settings": { "site_name": "First Site", "multisite": true } }))
        .await
        .assert_ok();

    app.post("/api/v1/admin/sites")
        .token(&token)
        .json(json!({
            "name": "Plumbers",
            "slug": slug,
            "domains": [domain],
            "admin_name": "Site Admin",
            "admin_email": "owner@plumbers.test",
            "admin_password": "a-long-enough-password",
            "template": "priority-plumbing",
        }))
        .await
        .assert_created();

    let theirs = app
        .post("/api/v1/auth/login")
        .header("host", &domain)
        .json(json!({ "email": "owner@plumbers.test", "password": "a-long-enough-password" }))
        .await
        .assert_ok()
        .json()["token"]
        .as_str()
        .unwrap()
        .to_owned();

    app.get("/api/v1/entries/service")
        .header("host", &domain)
        .token(&theirs)
        .await
        .assert_ok()
        .assert_json_path("meta.total", 13);

    // The first site is left as it was.
    app.get("/api/v1/admin/post-types")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2);

    app.delete(&format!("/api/v1/admin/sites/{slug}?confirm={slug}"))
        .token(&token)
        .await
        .assert_no_content();

    Ok(())
}
