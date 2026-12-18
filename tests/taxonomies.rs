use app::models::User;
use app::testing::{content_key_for, token_for};
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<(String, String)> {
    let admin = User::factory().administrator().create().await?;

    Ok((token_for(&admin).await?, content_key_for(&admin).await?))
}

async fn term(app: &Application, token: &str, body: serde_json::Value) -> u64 {
    app.post("/api/v1/admin/terms")
        .token(token)
        .json(body)
        .await
        .assert_created()
        .json()["data"]["id"]
        .as_u64()
        .unwrap()
}

#[laravel::test]
async fn entries_are_filed_under_terms_and_filtered_by_them(app: Application) -> laravel::Result<()> {
    let (token, key) = admin().await?;

    let news = term(&app, &token, json!({ "taxonomy": "category", "name": "News" })).await;
    let local = term(
        &app,
        &token,
        json!({ "taxonomy": "category", "name": "Local News", "parent_id": news }),
    )
    .await;
    let rural = term(&app, &token, json!({ "taxonomy": "tag", "name": "Rural" })).await;
    term(&app, &token, json!({ "taxonomy": "category", "name": "Empty" })).await;

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "post", "title": "Field Day", "status": "published", "terms": { "category": [local], "tag": [rural] } }))
        .await
        .assert_created();
    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "post", "title": "Unfiled", "status": "published" }))
        .await
        .assert_created();

    app.get("/api/v1/entries/post/field-day")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.terms.category.0.slug", "local-news")
        .assert_json_path("data.terms.category.0.path", "/category/local-news")
        .assert_json_path("data.terms.tag.0.name", "Rural");

    // A parent term finds what is filed under its children.
    app.get("/api/v1/entries/post?taxonomy=category&term=news")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.slug", "field-day");
    app.get(format!("/api/v1/entries/post?taxonomy=tag&term={rural}"))
        .token(&key)
        .await
        .assert_json_count_at("data", 1);
    app.get("/api/v1/entries/post?taxonomy=category&term=empty")
        .token(&key)
        .await
        .assert_json_count_at("data", 0);

    app.get("/api/v1/terms/category")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_count_at("data", 3);
    app.get("/api/v1/terms/category?hide_empty=true")
        .token(&key)
        .await
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.slug", "local-news")
        .assert_json_path("data.0.count", 1);

    app.get("/api/v1/resolve?path=/category/local-news")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("type", "term")
        .assert_json_path("data.parent_id", news);

    app.get("/sitemap.xml")
        .await
        .assert_see("/category/local-news</loc>")
        .assert_dont_see("/category/empty</loc>");

    Ok(())
}

#[laravel::test]
async fn saving_terms_replaces_only_the_submitted_taxonomies(app: Application) -> laravel::Result<()> {
    let (token, _) = admin().await?;

    let news = term(&app, &token, json!({ "taxonomy": "category", "name": "News" })).await;
    let events = term(&app, &token, json!({ "taxonomy": "category", "name": "Events" })).await;
    let rural = term(&app, &token, json!({ "taxonomy": "tag", "name": "Rural" })).await;

    let id = app
        .post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "post", "title": "Show", "terms": { "category": [news], "tag": [rural] } }))
        .await
        .json()["data"]["id"]
        .as_u64()
        .unwrap();

    app.put(format!("/api/v1/admin/entries/{id}"))
        .token(&token)
        .json(json!({ "terms": { "category": [events] } }))
        .await
        .assert_ok();

    app.get(format!("/api/v1/admin/entries/{id}"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("terms.category", json!([events]))
        .assert_json_path("terms.tag", json!([rural]));

    app.put(format!("/api/v1/admin/entries/{id}"))
        .token(&token)
        .json(json!({ "terms": { "category": [rural] } }))
        .await
        .assert_invalid(&["terms"]);

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "Pages have no categories", "terms": { "category": [news] } }))
        .await
        .assert_invalid(&["terms"]);

    Ok(())
}

#[laravel::test]
async fn custom_taxonomies_attach_to_post_types_and_carry_fields(app: Application) -> laravel::Result<()> {
    let (token, key) = admin().await?;

    app.post("/api/v1/admin/taxonomies")
        .token(&token)
        .json(json!({ "slug": "region", "name": "Regions", "singular_name": "Region", "is_public": true, "post_types": ["page", "post"] }))
        .await
        .assert_created();

    app.post("/api/v1/admin/taxonomies")
        .token(&token)
        .json(json!({ "slug": "mood", "name": "Moods", "singular_name": "Mood", "post_types": ["nothing"] }))
        .await
        .assert_invalid(&["post_types"]);

    app.post("/api/v1/admin/field-groups")
        .token(&token)
        .json(json!({
            "title": "Region details",
            "location": [[{ "param": "taxonomy", "operator": "==", "value": "region" }]],
            "fields": [{ "label": "Population", "name": "population", "type": "number", "required": true }],
        }))
        .await
        .assert_created();

    app.post("/api/v1/admin/terms")
        .token(&token)
        .json(json!({ "taxonomy": "region", "name": "Waikato" }))
        .await
        .assert_invalid(&["fields.population"]);

    let waikato = term(
        &app,
        &token,
        json!({ "taxonomy": "region", "name": "Waikato", "fields": { "population": 500000 } }),
    )
    .await;

    app.post("/api/v1/admin/terms")
        .token(&token)
        .json(json!({ "taxonomy": "region", "name": "Waikato", "fields": { "population": 1 } }))
        .await
        .assert_invalid(&["slug"]);

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "Our Patch", "status": "published", "terms": { "region": [waikato] } }))
        .await
        .assert_created();

    app.get("/api/v1/terms/region/waikato")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.fields.population", 500000)
        .assert_json_path("data.count", 1);

    app.get("/api/v1/site")
        .token(&key)
        .await
        .assert_json_path("data.taxonomies.0.slug", "region");

    app.delete("/api/v1/admin/taxonomies/category")
        .token(&token)
        .await
        .assert_status(422);
    app.delete("/api/v1/admin/taxonomies/region")
        .token(&token)
        .await
        .assert_no_content();
    app.get("/api/v1/terms/region").token(&key).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn authors_file_entries_but_cannot_manage_terms(app: Application) -> laravel::Result<()> {
    let author = User::factory().role("author").create().await?;

    app.post("/api/v1/admin/terms")
        .token(token_for(&author).await?)
        .json(json!({ "taxonomy": "tag", "name": "Mine" }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_taxonomy_decides_where_its_term_pages_live(app: Application) -> laravel::Result<()> {
    let (token, key) = admin().await?;

    let news = term(&app, &token, json!({ "taxonomy": "category", "name": "News" })).await;
    let local = term(
        &app,
        &token,
        json!({ "taxonomy": "category", "name": "Local", "parent_id": news }),
    )
    .await;
    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "post", "title": "Field Day", "status": "published", "terms": { "category": [local] } }))
        .await
        .assert_created();

    let category = |permalink: &str| json!({ "name": "Categories", "singular_name": "Category", "hierarchical": true, "is_public": true, "post_types": ["post"], "permalink": permalink });

    for wrong in [
        "/topics",
        "/topics/{term}/more",
        "/{parents}/topics/{term}",
        "/To Pics/{term}",
    ] {
        app.put("/api/v1/admin/taxonomies/category")
            .token(&token)
            .json(category(wrong))
            .await
            .assert_invalid(&["permalink"]);
    }

    app.put("/api/v1/admin/taxonomies/category")
        .token(&token)
        .json(category("blog/topics/{parents}/{term}/"))
        .await
        .assert_ok()
        .assert_json_path("data.permalink", "/blog/topics/{parents}/{term}");

    app.get("/api/v1/terms/category/local")
        .token(&key)
        .await
        .assert_json_path("data.path", "/blog/topics/news/local");
    app.get("/api/v1/terms/category/news")
        .token(&key)
        .await
        .assert_json_path("data.path", "/blog/topics/news");
    app.get("/api/v1/resolve?path=/blog/topics/news/local")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("type", "term")
        .assert_json_path("data.id", local);
    app.get("/api/v1/resolve?path=/blog/topics/local")
        .token(&key)
        .await
        .assert_not_found();
    app.get("/api/v1/resolve?path=/category/local")
        .token(&key)
        .await
        .assert_not_found();
    app.get("/sitemap.xml")
        .await
        .assert_see("/blog/topics/news/local</loc>");

    // No prefix at all: terms live at the top level.
    app.put("/api/v1/admin/taxonomies/category")
        .token(&token)
        .json(category("/{term}"))
        .await
        .assert_ok();
    app.get("/api/v1/resolve?path=/local")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.id", local);
    app.get("/api/v1/site")
        .token(&key)
        .await
        .assert_json_path("data.taxonomies.0.permalink", "/{term}")
        .assert_json_path("data.taxonomies.0.base_path", "");

    Ok(())
}

#[laravel::test]
async fn a_taxonomy_without_pages_keeps_its_terms_in_the_api_only(app: Application) -> laravel::Result<()> {
    let (token, key) = admin().await?;

    let rural = term(&app, &token, json!({ "taxonomy": "tag", "name": "Rural" })).await;
    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "post", "title": "Field Day", "status": "published", "terms": { "tag": [rural] } }))
        .await
        .assert_created();

    app.get("/api/v1/resolve?path=/tag/rural").token(&key).await.assert_ok();

    app.put("/api/v1/admin/taxonomies/tag")
        .token(&token)
        .json(json!({ "name": "Tags", "singular_name": "Tag", "is_public": true, "has_pages": false, "post_types": ["post"] }))
        .await
        .assert_ok();

    app.get("/api/v1/resolve?path=/tag/rural")
        .token(&key)
        .await
        .assert_not_found();
    app.get("/sitemap.xml").await.assert_dont_see("/tag/rural</loc>");
    app.get("/api/v1/terms/tag/rural")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.name", "Rural")
        .assert_json_path("data.path", serde_json::Value::Null)
        .assert_json_path("data.url", serde_json::Value::Null);
    app.get("/api/v1/entries/post/field-day")
        .token(&key)
        .await
        .assert_json_path("data.terms.tag.0.slug", "rural");
    app.get("/api/v1/site")
        .token(&key)
        .await
        .assert_json_path("data.taxonomies.0.has_pages", false);

    Ok(())
}

#[laravel::test]
async fn the_term_editor_gets_the_field_groups_of_its_taxonomy(app: Application) -> laravel::Result<()> {
    let (token, _) = admin().await?;

    app.post("/api/v1/admin/field-groups")
        .token(&token)
        .json(json!({
            "title": "Category details",
            "location": [[{ "param": "taxonomy", "operator": "==", "value": "category" }]],
            "fields": [{ "key": "field_intro", "label": "Intro", "name": "intro", "type": "text" }],
        }))
        .await
        .assert_created();

    let news = term(
        &app,
        &token,
        json!({ "taxonomy": "category", "name": "News", "fields": { "intro": "Latest" } }),
    )
    .await;
    let rural = term(&app, &token, json!({ "taxonomy": "tag", "name": "Rural" })).await;

    app.get(format!("/api/v1/admin/terms/{news}"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.fields.intro", "Latest")
        .assert_json_path("path", "/category/news")
        .assert_json_path("field_groups.0.title", "Category details")
        .assert_json_path("field_groups.0.fields.0.name", "intro");
    app.get(format!("/api/v1/admin/terms/{rural}"))
        .token(&token)
        .await
        .assert_json_count_at("field_groups", 0);
    app.get("/api/v1/admin/terms?taxonomy=category")
        .token(&token)
        .await
        .assert_json_path("field_groups.0.title", "Category details");

    Ok(())
}
