use app::models::User;
use app::testing::token_for;
use laravel::testing::prelude::*;

#[laravel::test]
async fn custom_roles_grant_exactly_their_capabilities(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;

    app.post("/api/v1/admin/roles")
        .token(&token)
        .json(json!({ "slug": "seo-manager", "name": "SEO Manager", "capabilities": ["admin.access", "seo.manage"] }))
        .await
        .assert_created();

    let manager = User::factory().role("seo-manager").create().await?;
    let manager_token = token_for(&manager).await?;

    app.get("/api/v1/admin/seo/settings")
        .token(&manager_token)
        .await
        .assert_ok();
    app.get("/api/v1/admin/users")
        .token(&manager_token)
        .await
        .assert_forbidden();
    app.get("/api/v1/admin/entries")
        .token(&manager_token)
        .await
        .assert_forbidden();

    app.put("/api/v1/admin/roles/seo-manager")
        .token(&token)
        .json(json!({ "name": "SEO Manager", "capabilities": ["admin.access"] }))
        .await
        .assert_ok();

    app.get("/api/v1/admin/seo/settings")
        .token(&manager_token)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn roles_only_accept_known_capabilities(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;

    app.post("/api/v1/admin/roles")
        .token(token_for(&admin).await?)
        .json(json!({ "slug": "wizard", "name": "Wizard", "capabilities": ["cast.spells"] }))
        .await
        .assert_invalid(&["capabilities"]);

    Ok(())
}

#[laravel::test]
async fn built_in_roles_are_protected(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;

    app.delete("/api/v1/admin/roles/editor")
        .token(&token)
        .await
        .assert_status(422);

    app.put("/api/v1/admin/roles/administrator")
        .token(&token)
        .json(json!({ "name": "Administrator", "capabilities": ["admin.access"] }))
        .await
        .assert_invalid(&["capabilities"]);

    Ok(())
}

#[laravel::test]
async fn administrators_manage_users_but_editors_do_not(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let editor = User::factory().editor().create().await?;
    let token = token_for(&admin).await?;

    app.post("/api/v1/admin/users")
        .token(token_for(&editor).await?)
        .json(json!({ "name": "X", "email": "x@example.com", "password": "correct-horse-battery", "role": "administrator" }))
        .await
        .assert_forbidden();

    let created = app
        .post("/api/v1/admin/users")
        .token(&token)
        .json(json!({ "name": "Writer", "email": "Writer@Example.com", "password": "correct-horse-battery", "role": "author" }))
        .await
        .assert_created()
        .assert_json_path("email", "writer@example.com")
        .assert_json_missing_path("password")
        .json();

    app.post("/api/v1/auth/login")
        .json(json!({ "email": "writer@example.com", "password": "correct-horse-battery" }))
        .await
        .assert_ok();

    app.put(format!("/api/v1/admin/users/{}", created["id"]))
        .token(&token)
        .json(json!({ "name": "Writer", "email": "writer@example.com", "role": "nonexistent", "status": "active" }))
        .await
        .assert_invalid(&["role"]);

    Ok(())
}

#[laravel::test]
async fn nobody_demotes_or_deletes_themselves(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;

    app.put(format!("/api/v1/admin/users/{}", admin.id))
        .token(&token)
        .json(json!({ "name": admin.name, "email": admin.email, "role": "subscriber", "status": "active" }))
        .await
        .assert_invalid(&["role"]);

    app.delete(format!("/api/v1/admin/users/{}", admin.id))
        .token(&token)
        .await
        .assert_status(422);

    Ok(())
}

#[laravel::test]
async fn suspended_users_lose_their_tokens(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let editor = User::factory().editor().create().await?;
    let editor_token = token_for(&editor).await?;

    app.get("/api/v1/admin/me").token(&editor_token).await.assert_ok();

    app.put(format!("/api/v1/admin/users/{}", editor.id))
        .token(token_for(&admin).await?)
        .json(json!({ "name": editor.name, "email": editor.email, "role": "editor", "status": "suspended" }))
        .await
        .assert_ok();

    app.get("/api/v1/admin/me")
        .token(&editor_token)
        .await
        .assert_unauthorized();

    Ok(())
}
