use app::cms::seo::on_host_form;
use app::models::User;
use app::testing::{add_body_field, content_key_for, token_for};
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<(String, String)> {
    let admin = User::factory().administrator().create().await?;

    Ok((token_for(&admin).await?, content_key_for(&admin).await?))
}

#[laravel::test]
async fn entries_carry_the_head_a_frontend_renders(app: Application) -> laravel::Result<()> {
    let (token, key) = admin().await?;
    add_body_field("page").await?;

    app.put("/api/v1/admin/settings")
        .token(&token)
        .json(json!({ "settings": { "site_name": "Farmland", "tagline": "Grown locally" } }))
        .await
        .assert_ok();

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "Services", "status": "published" }))
        .await
        .assert_created();
    let services = app.get("/api/v1/entries/page/services").token(&key).await.json()["data"]["id"]
        .as_u64()
        .unwrap();

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({
            "post_type": "page",
            "title": "Fencing",
            "parent_id": services,
            "status": "published",
            "fields": { "body": "<p>We build <strong>fences</strong> that last.</p>" },
        }))
        .await
        .assert_created();

    app.get("/api/v1/entries/page/fencing")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.path", "/services/fencing")
        .assert_json_path("data.seo.title", "Fencing - Farmland")
        .assert_json_path("data.seo.description", "We build fences that last.")
        .assert_json_path(
            "data.seo.robots",
            "index, follow, max-snippet:-1, max-image-preview:large, max-video-preview:-1",
        )
        .assert_json_path("data.seo.og.type", "website")
        .assert_json_path("data.seo.og.site_name", "Farmland")
        .assert_json_path("data.seo.twitter.card", "summary_large_image")
        .assert_json_count_at("data.seo.breadcrumbs", 3)
        .assert_json_path("data.seo.breadcrumbs.0.title", "Home")
        .assert_json_path("data.seo.breadcrumbs.1.path", "/services")
        .assert_json_path("data.seo.breadcrumbs.2.title", "Fencing")
        .assert_json_path("data.seo.schema.@context", "https://schema.org");

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({
            "post_type": "post",
            "title": "Spring News",
            "status": "published",
            "seo": {
                "title": "%title% %sep% Read it on %sitename%",
                "description": "All the news from spring.",
                "robots": ["noindex", "bogus"],
                "canonical": "/blog/spring",
            },
        }))
        .await
        .assert_created();

    app.get("/api/v1/entries/post/spring-news")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.seo.title", "Spring News - Read it on Farmland")
        .assert_json_path("data.seo.description", "All the news from spring.")
        .assert_json_path("data.seo.robots", "noindex, follow")
        .assert_json_path("data.seo.og.type", "article");

    Ok(())
}

#[laravel::test]
async fn the_sitemap_lists_only_indexable_published_entries(app: Application) -> laravel::Result<()> {
    let (token, key) = admin().await?;

    for entry in [
        json!({ "post_type": "page", "title": "Visible", "status": "published" }),
        json!({ "post_type": "page", "title": "Hidden", "status": "published", "seo": { "robots": ["noindex"] } }),
        json!({ "post_type": "page", "title": "Unfinished" }),
        json!({ "post_type": "post", "title": "A & B", "status": "published" }),
    ] {
        app.post("/api/v1/admin/entries")
            .token(&token)
            .json(entry)
            .await
            .assert_created();
    }

    app.get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "application/xml")
        .assert_see("/visible</loc>")
        .assert_see("/blog/a-b</loc>")
        .assert_dont_see("/hidden</loc>")
        .assert_dont_see("/unfinished</loc>");

    app.get("/api/v1/seo/sitemap")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2);

    app.put("/api/v1/admin/seo/settings")
        .token(&token)
        .json(json!({ "settings": { "post_types": { "post": { "exclude_from_sitemap": true } } } }))
        .await
        .assert_ok();

    app.get("/api/v1/seo/sitemap")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1);

    Ok(())
}

#[laravel::test]
async fn robots_txt_follows_the_seo_settings(app: Application) -> laravel::Result<()> {
    let (token, _) = admin().await?;

    app.get("/robots.txt")
        .await
        .assert_ok()
        .assert_see("Disallow:\n")
        .assert_see("Sitemap: ");

    app.put("/api/v1/admin/seo/settings")
        .token(&token)
        .json(json!({ "settings": { "robots_txt": "User-agent: *\nDisallow: /private", "twitter_site": "", "default_og_image": null } }))
        .await
        .assert_ok();
    app.get("/robots.txt").await.assert_see("Disallow: /private");

    app.put("/api/v1/admin/seo/settings")
        .token(&token)
        .json(json!({ "settings": { "noindex_site": true } }))
        .await
        .assert_ok();
    app.get("/robots.txt")
        .await
        .assert_see("Disallow: /\n")
        .assert_dont_see("Sitemap");
    app.get("/sitemap.xml").await.assert_ok().assert_dont_see("<loc>");

    Ok(())
}

#[laravel::test]
async fn redirects_validate_and_reach_the_frontend(app: Application) -> laravel::Result<()> {
    let (token, key) = admin().await?;

    app.post("/api/v1/admin/seo/redirects")
        .token(&token)
        .json(json!({ "source": "old-page/", "destination": "/new-page", "status_code": 302 }))
        .await
        .assert_created()
        .assert_json_path("source", "/old-page");

    app.post("/api/v1/admin/seo/redirects")
        .token(&token)
        .json(json!({ "source": "/old-page", "destination": "/elsewhere" }))
        .await
        .assert_invalid(&["source"]);

    app.post("/api/v1/admin/seo/redirects")
        .token(&token)
        .json(json!({ "source": "^/shop/(.*", "destination": "/store/$1", "is_regex": true }))
        .await
        .assert_invalid(&["source"]);

    app.post("/api/v1/admin/seo/redirects")
        .token(&token)
        .json(json!({ "source": "/x", "destination": "/y", "status_code": 200 }))
        .await
        .assert_invalid(&["status_code"]);

    app.post("/api/v1/admin/seo/redirects")
        .token(&token)
        .json(json!({ "source": "^/shop/(.*)$", "destination": "/store/$1", "is_regex": true }))
        .await
        .assert_created();

    app.get("/api/v1/resolve?path=/shop/boots")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("type", "redirect")
        .assert_json_path("data.destination", "/store/boots")
        .assert_json_path("data.status_code", 301);

    app.get("/api/v1/seo/redirects")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2);

    Ok(())
}

#[laravel::test]
async fn content_analysis_scores_a_draft(app: Application) -> laravel::Result<()> {
    let (token, _) = admin().await?;

    let weak = app
        .post("/api/v1/admin/seo/analyze")
        .token(&token)
        .json(json!({ "title": "Hello", "slug": "", "fields": { "body": "<p>Short.</p>" } }))
        .await
        .assert_ok()
        .json()["data"]["score"]
        .as_u64()
        .unwrap();

    let strong = app
        .post("/api/v1/admin/seo/analyze")
        .token(&token)
        .json(json!({
            "title": "Rural fencing for lifestyle blocks",
            "slug": "rural-fencing",
            "fields": { "body": "<p>Rural fencing keeps stock in.</p><h2>Why rural fencing matters</h2><p><a href=\"/contact\">Talk to us</a> or read <a href=\"https://example.com\">more</a>.</p>" },
            "seo": {
                "focus_keyword": "rural fencing",
                "description": "Rural fencing built to last, from post and rail to deer netting, by a local team that knows the land.",
            },
        }))
        .await
        .assert_ok()
        .assert_json_path("data.checks.1.id", "keyword_in_title")
        .assert_json_path("data.checks.1.passed", true)
        .json()["data"]["score"]
        .as_u64()
        .unwrap();

    assert!(strong > weak + 40, "expected {strong} to beat {weak} comfortably");

    Ok(())
}

#[test]
fn the_site_address_takes_the_chosen_host_form() {
    assert_eq!(
        on_host_form("https://www.farmland.co.nz", false),
        "https://farmland.co.nz"
    );
    assert_eq!(on_host_form("https://farmland.co.nz", false), "https://farmland.co.nz");
    assert_eq!(
        on_host_form("https://farmland.co.nz", true),
        "https://www.farmland.co.nz"
    );
    assert_eq!(
        on_host_form("https://www.farmland.co.nz:8443/nz", true),
        "https://www.farmland.co.nz:8443/nz"
    );
    assert_eq!(on_host_form("http://localhost:8000", true), "http://localhost:8000");
    assert_eq!(on_host_form("http://127.0.0.1:8000", true), "http://127.0.0.1:8000");
}

#[laravel::test]
async fn the_editor_previews_an_unsaved_entry(app: Application) -> laravel::Result<()> {
    let (token, _) = admin().await?;

    app.put("/api/v1/admin/settings")
        .token(&token)
        .json(json!({ "settings": { "site_name": "Farmland" } }))
        .await
        .assert_ok();

    let preview = app
        .post("/api/v1/admin/seo/analyze")
        .token(&token)
        .json(json!({
            "post_type": "post",
            "title": "Spring News",
            "fields": { "summary": "<p>All the news from spring.</p>" },
            "seo": { "og_title": "Spring on the farm" },
        }))
        .await
        .assert_ok()
        .assert_json_path("preview.title", "Spring News - Farmland")
        .assert_json_path("preview.description", "All the news from spring.")
        .assert_json_path("preview.site_name", "Farmland")
        .assert_json_path("preview.og.title", "Spring on the farm")
        .assert_json_path("preview.twitter.title", "Spring on the farm")
        .assert_json_path("preview.og.image", serde_json::Value::Null)
        .json()["preview"]
        .clone();

    let automatic = preview["automatic_canonical"].as_str().unwrap();
    assert!(
        automatic.ends_with("/blog/spring-news"),
        "unexpected canonical {automatic}"
    );
    assert_eq!(preview["canonical"], preview["automatic_canonical"]);

    let created = app
        .post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "post", "title": "Spring News", "status": "published" }))
        .await
        .assert_created()
        .json();

    let overridden = app
        .post("/api/v1/admin/seo/analyze")
        .token(&token)
        .json(json!({
            "id": created["data"]["id"],
            "title": "Spring News",
            "slug": "spring",
            "seo": { "canonical": "/news/spring" },
        }))
        .await
        .assert_ok()
        .json()["preview"]
        .clone();

    assert!(overridden["canonical"].as_str().unwrap().ends_with("/news/spring"));
    assert!(
        overridden["automatic_canonical"]
            .as_str()
            .unwrap()
            .ends_with("/blog/spring")
    );

    Ok(())
}

#[laravel::test]
async fn the_configured_model_writes_seo_from_custom_fields(app: Application) -> laravel::Result<()> {
    let (token, _) = admin().await?;
    let subject = json!({
        "post_type": "page",
        "title": "Fencing",
        "fields": {
            "intro": "<p>We build rural fences across the Waikato.</p>",
            "sections": [{ "acf_fc_layout": "text", "text": "<p>Post and rail, deer netting and electric fences.</p>" }],
            "gallery": [4, 9],
            "colour": "green",
        },
    });

    app.post("/api/v1/admin/seo/suggestions")
        .token(&token)
        .json(subject.clone())
        .await
        .assert_unprocessable();

    app.put("/api/v1/admin/settings")
        .token(&token)
        .json(json!({ "settings": { "site_name": "Farmland" } }))
        .await
        .assert_ok();
    app.put("/api/v1/admin/agent/settings")
        .token(&token)
        .json(json!({ "settings": {
            "provider": "anthropic",
            "connections": { "anthropic": { "api_key": "sk-ant-test" } },
        } }))
        .await
        .assert_ok();

    let answer = json!({
        "title": "Rural Fencing in the Waikato",
        "description": "Rural fencing built to last.",
        "focus_keyword": "Rural Fencing",
        "og_title": "Fences that last",
        "og_description": "Post and rail, deer netting and electric fences.",
    });
    let http = laravel::http::client::fake().with(
        "api.anthropic.com/v1/messages",
        json!({ "stop_reason": "end_turn", "content": [{ "type": "text", "text": format!("```json\n{answer}\n```") }] }),
    );

    app.post("/api/v1/admin/seo/suggestions")
        .token(&token)
        .json(subject)
        .await
        .assert_ok()
        .assert_json_path("data.title", "Rural Fencing in the Waikato %sep% %sitename%")
        .assert_json_path("data.description", "Rural fencing built to last.")
        .assert_json_path("data.focus_keyword", "rural fencing")
        .assert_json_path("data.og_title", "Fences that last");

    http.assert_sent(|request| {
        let prompt = request.data()["messages"][0]["content"].to_string();

        prompt.contains("intro: We build rural fences across the Waikato.")
            && prompt.contains("text: Post and rail, deer netting and electric fences.")
            && !prompt.contains("green")
            && prompt.contains("Website: Farmland")
    });

    Ok(())
}

#[laravel::test]
async fn term_pages_carry_a_head_built_from_their_templates(app: Application) -> laravel::Result<()> {
    let (token, key) = admin().await?;

    app.put("/api/v1/admin/settings")
        .token(&token)
        .json(json!({ "settings": { "site_name": "Farmland" } }))
        .await
        .assert_ok();
    app.post("/api/v1/admin/terms")
        .token(&token)
        .json(json!({ "taxonomy": "category", "name": "Fencing", "description": "Everything about fences." }))
        .await
        .assert_created();

    app.get("/api/v1/terms/category/fencing")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.seo.title", "Fencing - Farmland")
        .assert_json_path("data.seo.description", "Everything about fences.")
        .assert_json_path(
            "data.seo.robots",
            "index, follow, max-snippet:-1, max-image-preview:large, max-video-preview:-1",
        );

    let settings = json!({
        "separator": "|",
        "taxonomies": { "category": { "title_template": "%taxonomy%: %term% %sep% %sitename%", "noindex": true } },
    });

    app.post("/api/v1/admin/seo/examples")
        .token(&token)
        .json(json!({ "settings": settings, "subject": "taxonomy:category" }))
        .await
        .assert_ok()
        .assert_json_path("data.title", "Category: Fencing | Farmland")
        .assert_json_path("data.sample", "Fencing");
    app.post("/api/v1/admin/seo/examples")
        .token(&token)
        .json(json!({ "settings": { "homepage_title": "Welcome to %sitename%" }, "subject": "home" }))
        .await
        .assert_ok()
        .assert_json_path("data.title", "Welcome to Farmland");
    app.post("/api/v1/admin/seo/examples")
        .token(&token)
        .json(json!({ "settings": {}, "subject": "post_type:post" }))
        .await
        .assert_ok()
        .assert_json_path("missing", "Add a post to see an example.");

    app.put("/api/v1/admin/seo/settings")
        .token(&token)
        .json(json!({ "settings": settings }))
        .await
        .assert_ok();
    app.get("/api/v1/terms/category/fencing")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.seo.title", "Category: Fencing | Farmland")
        .assert_json_path("data.seo.robots", "noindex, follow");

    Ok(())
}
