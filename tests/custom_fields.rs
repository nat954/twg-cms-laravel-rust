use app::models::{Media, User};
use app::testing::{content_key_for, token_for};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin_token() -> laravel::Result<(User, String)> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;

    Ok((admin, token))
}

async fn image() -> laravel::Result<Media> {
    create!(Media {
        path: "media/2026/12/barn.jpg",
        filename: "barn.jpg",
        mime_type: "image/jpeg",
        width: 1600,
        height: 900,
        alt: "A red barn",
    })
    .await
}

#[laravel::test]
async fn field_values_are_validated_stored_and_shaped_for_the_api(app: Application) -> laravel::Result<()> {
    let (admin, token) = admin_token().await?;
    let key = content_key_for(&admin).await?;
    let barn = image().await?;

    app.post("/api/v1/admin/field-groups")
        .token(&token)
        .json(json!({
            "title": "Page Builder",
            "location": [[{ "param": "post_type", "operator": "==", "value": "page" }]],
            "fields": [
                { "label": "Subtitle", "name": "subtitle", "type": "text", "required": true },
                { "label": "Featured", "name": "featured", "type": "true_false" },
                { "label": "Rating", "name": "rating", "type": "number", "min": 1, "max": 5 },
                { "label": "Hero Image", "name": "hero_image", "type": "image" },
                { "label": "Related", "name": "related", "type": "relationship" },
                { "label": "Colour", "name": "colour", "type": "select", "choices": { "red": "Red", "green": "Green" } },
                { "label": "CTA", "name": "cta", "type": "group", "sub_fields": [
                    { "label": "Link", "name": "link", "type": "link" },
                ] },
                { "label": "Team", "name": "team", "type": "repeater", "sub_fields": [
                    { "label": "Name", "name": "name", "type": "text", "required": true },
                    { "label": "Email", "name": "email", "type": "email" },
                ] },
                { "label": "Sections", "name": "sections", "type": "flexible_content", "layouts": [
                    { "name": "quote", "label": "Quote", "sub_fields": [{ "label": "Text", "name": "text", "type": "textarea" }] },
                    { "name": "gallery", "label": "Gallery", "sub_fields": [{ "label": "Images", "name": "images", "type": "gallery" }] },
                ] },
            ],
        }))
        .await
        .assert_created();

    let other = app
        .post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "post", "title": "A Related Post", "status": "published" }))
        .await
        .json()["data"]["id"]
        .as_u64()
        .unwrap();

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({
            "post_type": "page",
            "title": "Broken",
            "fields": {
                "rating": 9,
                "colour": "purple",
                "team": [{ "email": "not-an-email" }],
                "sections": [{ "acf_fc_layout": "missing" }],
            },
        }))
        .await
        .assert_invalid(&[
            "fields.subtitle",
            "fields.rating",
            "fields.colour",
            "fields.team.0.name",
            "fields.team.0.email",
            "fields.sections.0",
        ]);

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({
            "post_type": "page",
            "title": "Landing",
            "status": "published",
            "fields": {
                "subtitle": "Grown locally",
                "rating": "4",
                "hero_image": barn.id,
                "related": [other],
                "colour": "green",
                "cta": { "link": { "url": "/contact", "title": "Talk to us" } },
                "team": [{ "name": "Nat", "email": "nat@example.com" }],
                "sections": [
                    { "acf_fc_layout": "quote", "text": "Great work." },
                    { "acf_fc_layout": "gallery", "images": [barn.id] },
                ],
                "not_a_field": "dropped",
            },
        }))
        .await
        .assert_created()
        .assert_json_path("data.fields.rating", 4)
        .assert_json_missing_path("data.fields.not_a_field");

    app.get("/api/v1/entries/page/landing")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.fields.subtitle", "Grown locally")
        .assert_json_path("data.fields.featured", false)
        .assert_json_path("data.fields.hero_image.alt", "A red barn")
        .assert_json_path("data.fields.hero_image.width", 1600)
        .assert_json_path("data.fields.related.0.title", "A Related Post")
        .assert_json_path("data.fields.related.0.path", "/blog/a-related-post")
        .assert_json_path("data.fields.cta.link.url", "/contact")
        .assert_json_path("data.fields.team.0.name", "Nat")
        .assert_json_path("data.fields.sections.0.acf_fc_layout", "quote")
        .assert_json_path("data.fields.sections.1.images.0.filename", "barn.jpg");

    app.get("/api/v1/entries/post/a-related-post")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_missing_path("data.fields.subtitle");

    Ok(())
}

#[laravel::test]
async fn an_options_page_screen_names_the_field_groups_it_shows(app: Application) -> laravel::Result<()> {
    let (_, token) = admin_token().await?;

    app.post("/api/v1/admin/options-pages")
        .token(&token)
        .json(json!({ "slug": "globals", "title": "Globals" }))
        .await
        .assert_created();
    app.get("/api/v1/admin/options-pages/globals/values")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("field_groups", 0);

    let group = app
        .post("/api/v1/admin/field-groups")
        .token(&token)
        .json(json!({
            "title": "Globals",
            "location": [[{ "param": "options_page", "operator": "==", "value": "globals" }]],
            "fields": [{ "label": "Phone", "type": "text" }],
        }))
        .await
        .assert_created()
        .json()["data"]["id"]
        .clone();

    app.get("/api/v1/admin/options-pages/globals/values")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("field_groups.0.id", group)
        .assert_json_path("field_groups.0.fields.0.name", "phone");

    Ok(())
}

#[laravel::test]
async fn options_pages_hold_site_wide_fields(app: Application) -> laravel::Result<()> {
    let (admin, token) = admin_token().await?;

    app.post("/api/v1/admin/options-pages")
        .token(&token)
        .json(json!({ "slug": "theme-settings", "title": "Theme Settings" }))
        .await
        .assert_created();

    app.post("/api/v1/admin/field-groups")
        .token(&token)
        .json(json!({
            "title": "Footer",
            "location": [[{ "param": "options_page", "operator": "==", "value": "theme-settings" }]],
            "fields": [
                { "label": "Phone", "type": "text" },
                { "label": "Social Links", "type": "repeater", "sub_fields": [{ "label": "URL", "name": "url", "type": "url" }] },
            ],
        }))
        .await
        .assert_created()
        .assert_json_path("data.fields.0.name", "phone")
        .assert_json_path("data.fields.1.name", "social_links");

    app.put("/api/v1/admin/options-pages/theme-settings/values")
        .token(&token)
        .json(json!({ "fields": { "phone": "09 123 4567", "social_links": [{ "url": "nope" }] } }))
        .await
        .assert_invalid(&["fields.social_links.0.url"]);

    app.put("/api/v1/admin/options-pages/theme-settings/values")
        .token(&token)
        .json(json!({ "fields": { "phone": "09 123 4567", "social_links": [{ "url": "https://example.com/twg" }] } }))
        .await
        .assert_ok();

    app.get("/api/v1/options/theme-settings")
        .token(content_key_for(&admin).await?)
        .await
        .assert_ok()
        .assert_json(
            json!({ "data": { "phone": "09 123 4567", "social_links": [{ "url": "https://example.com/twg" }] } }),
        );

    Ok(())
}

#[laravel::test]
async fn acf_json_exports_import_with_clones_and_template_rules(app: Application) -> laravel::Result<()> {
    let (admin, token) = admin_token().await?;

    app.post("/api/v1/admin/field-groups/import")
        .token(&token)
        .json(json!({ "groups": [
            {
                "key": "group_shared",
                "title": "Shared Button",
                "fields": [{ "key": "field_btn_label", "label": "Button Label", "name": "button_label", "type": "text", "required": 0, "maxlength": "" }],
                "location": [[{ "param": "post_type", "operator": "==", "value": "nothing" }]],
                "active": true,
            },
            {
                "key": "group_landing",
                "title": "Landing Template",
                "fields": [
                    { "key": "field_layout", "label": "Layout", "name": "layout", "type": "radio", "choices": { "wide": "Wide", "narrow": "Narrow" }, "required": 1 },
                    { "key": "field_btn_clone", "label": "Button", "name": "button", "type": "clone", "clone": ["group_shared"], "display": "seamless" },
                ],
                "location": [[
                    { "param": "post_type", "operator": "==", "value": "page" },
                    { "param": "page_template", "operator": "==", "value": "landing" },
                ]],
                "active": true,
            },
        ] }))
        .await
        .assert_ok()
        .assert_json_count_at("data", 2);

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "Plain", "status": "published", "fields": { "layout": "wide" } }))
        .await
        .assert_created()
        .assert_json_missing_path("data.fields.layout");

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "Promo", "template": "landing", "status": "published" }))
        .await
        .assert_invalid(&["fields.layout"]);

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({
            "post_type": "page",
            "title": "Promo",
            "template": "landing",
            "status": "published",
            "fields": { "layout": "wide", "button_label": "Buy now" },
        }))
        .await
        .assert_created();

    app.get("/api/v1/entries/page/promo")
        .token(content_key_for(&admin).await?)
        .await
        .assert_ok()
        .assert_json_path("data.fields.layout", "wide")
        .assert_json_path("data.fields.button_label", "Buy now");

    Ok(())
}

#[laravel::test]
async fn sibling_fields_cannot_share_a_name(app: Application) -> laravel::Result<()> {
    let (_, token) = admin_token().await?;

    app.post("/api/v1/admin/field-groups")
        .token(&token)
        .json(json!({ "title": "Clash", "fields": [
            { "label": "Title", "name": "title", "type": "text" },
            { "label": "Other Title", "name": "title", "type": "textarea" },
        ] }))
        .await
        .assert_invalid(&["fields.1.name"]);

    Ok(())
}

#[laravel::test]
async fn only_those_who_manage_fields_may_define_them(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    app.post("/api/v1/admin/field-groups")
        .token(token_for(&editor).await?)
        .json(json!({ "title": "Sneaky" }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn layouts_keep_their_thumbnail_and_categories(app: Application) -> laravel::Result<()> {
    let (_, token) = admin_token().await?;

    let saved = app
        .post("/api/v1/admin/field-groups")
        .token(&token)
        .json(json!({
            "title": "Page Builder",
            "fields": [
                { "label": "Sections", "name": "sections", "type": "flexible_content", "layouts": [
                    {
                        "name": "hero",
                        "label": "Hero",
                        "acfe_flexible_thumbnail": 12,
                        "acfe_flexible_category": ["Headers"],
                        "sub_fields": [{ "label": "Heading", "name": "heading", "type": "text" }],
                    },
                ] },
            ],
        }))
        .await
        .assert_created()
        .json();

    let layout = &saved["data"]["fields"][0]["layouts"][0];
    assert_eq!(layout["acfe_flexible_thumbnail"], 12);
    assert_eq!(layout["acfe_flexible_category"], json!(["Headers"]));

    Ok(())
}
