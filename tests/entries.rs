use app::models::{Entry, EntryStatus, User};
use app::testing::token_for;
use laravel::testing::prelude::*;

#[laravel::test]
async fn editors_create_pages_with_a_slug_and_path(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    let response = app
        .post("/api/v1/admin/entries")
        .token(token_for(&editor).await?)
        .json(json!({ "post_type": "page", "title": "About Us", "status": "published", "content": "<p>Hello</p>" }))
        .await;

    response
        .assert_created()
        .assert_json_path("data.slug", "about-us")
        .assert_json_path("data.path", "/about-us")
        .assert_json_path("data.status", "published");

    let entry = Entry::first_where(Entry::path.eq("/about-us")).await?.unwrap();
    assert_eq!(entry.author_id, Some(editor.id));
    assert!(entry.published_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_taken_slug_gets_a_numbered_suffix(app: Application) -> laravel::Result<()> {
    let token = token_for(&User::factory().editor().create().await?).await?;

    for expected in ["/contact", "/contact-2"] {
        app.post("/api/v1/admin/entries")
            .token(&token)
            .json(json!({ "post_type": "page", "title": "Contact" }))
            .await
            .assert_created()
            .assert_json_path("data.path", expected);
    }

    Ok(())
}

#[laravel::test]
async fn posts_live_under_their_type_prefix(app: Application) -> laravel::Result<()> {
    let token = token_for(&User::factory().editor().create().await?).await?;

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "post", "title": "Hello World" }))
        .await
        .assert_created()
        .assert_json_path("data.path", "/blog/hello-world");

    Ok(())
}

#[laravel::test]
async fn child_pages_follow_their_parent_when_it_is_renamed(app: Application) -> laravel::Result<()> {
    let token = token_for(&User::factory().editor().create().await?).await?;

    let parent = app
        .post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "Services" }))
        .await
        .json()["data"]["id"]
        .as_u64()
        .unwrap();

    let child = app
        .post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "Web Design", "parent_id": parent }))
        .await;
    child
        .assert_created()
        .assert_json_path("data.path", "/services/web-design");
    let child = child.json()["data"]["id"].as_u64().unwrap();

    app.patch(format!("/api/v1/admin/entries/{parent}"))
        .token(&token)
        .json(json!({ "slug": "what-we-do" }))
        .await
        .assert_ok()
        .assert_json_path("data.path", "/what-we-do");

    assert_eq!(Entry::find_or_fail(child).await?.path, "/what-we-do/web-design");

    app.patch(format!("/api/v1/admin/entries/{parent}"))
        .token(&token)
        .json(json!({ "parent_id": child }))
        .await
        .assert_invalid(&["parent_id"]);

    Ok(())
}

#[laravel::test]
async fn contributors_submit_for_review_instead_of_publishing(app: Application) -> laravel::Result<()> {
    let contributor = User::factory().role("contributor").create().await?;

    app.post("/api/v1/admin/entries")
        .token(token_for(&contributor).await?)
        .json(json!({ "post_type": "post", "title": "My Draft", "status": "published" }))
        .await
        .assert_created()
        .assert_json_path("data.status", "pending");

    Ok(())
}

#[laravel::test]
async fn authors_cannot_change_entries_written_by_others(app: Application) -> laravel::Result<()> {
    let author = User::factory().role("author").create().await?;
    let editor = User::factory().editor().create().await?;

    let theirs = app
        .post("/api/v1/admin/entries")
        .token(token_for(&editor).await?)
        .json(json!({ "post_type": "post", "title": "Editor's Post" }))
        .await
        .json()["data"]["id"]
        .as_u64()
        .unwrap();

    let token = token_for(&author).await?;

    app.patch(format!("/api/v1/admin/entries/{theirs}"))
        .token(&token)
        .json(json!({ "title": "Mine now" }))
        .await
        .assert_forbidden();
    app.delete(format!("/api/v1/admin/entries/{theirs}"))
        .token(&token)
        .await
        .assert_forbidden();

    assert_eq!(Entry::find_or_fail(theirs).await?.title, "Editor's Post");

    Ok(())
}

#[laravel::test]
async fn deleting_moves_to_the_trash_then_deletes_for_good(app: Application) -> laravel::Result<()> {
    let token = token_for(&User::factory().editor().create().await?).await?;

    let id = app
        .post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "page", "title": "Old Page" }))
        .await
        .json()["data"]["id"]
        .as_u64()
        .unwrap();

    app.delete(format!("/api/v1/admin/entries/{id}"))
        .token(&token)
        .await
        .assert_no_content();
    assert_eq!(Entry::find_or_fail(id).await?.status, EntryStatus::Trash);

    app.delete(format!("/api/v1/admin/entries/{id}"))
        .token(&token)
        .await
        .assert_no_content();
    assert!(Entry::find(id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn custom_post_types_get_their_own_urls(app: Application) -> laravel::Result<()> {
    let token = token_for(&User::factory().administrator().create().await?).await?;

    app.post("/api/v1/admin/post-types")
        .token(&token)
        .json(json!({ "slug": "project", "name": "Projects", "singular_name": "Project", "rewrite_slug": "work", "is_public": true, "has_archive": true }))
        .await
        .assert_created();

    let id = app
        .post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({ "post_type": "project", "title": "Farm Rebrand" }))
        .await
        .assert_created()
        .assert_json_path("data.path", "/work/farm-rebrand")
        .json()["data"]["id"]
        .as_u64()
        .unwrap();

    app.put("/api/v1/admin/post-types/project")
        .token(&token)
        .json(json!({ "name": "Projects", "singular_name": "Project", "rewrite_slug": "case-studies", "is_public": true }))
        .await
        .assert_ok();

    assert_eq!(Entry::find_or_fail(id).await?.path, "/case-studies/farm-rebrand");

    app.delete("/api/v1/admin/post-types/page")
        .token(&token)
        .await
        .assert_unprocessable();

    Ok(())
}
