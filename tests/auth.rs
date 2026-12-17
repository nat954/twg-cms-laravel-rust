use app::models::User;
use app::testing::{content_key_for, token_for};
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_login_returns_a_token_that_authenticates_later_requests(app: Application) -> laravel::Result<()> {
    let user = User::factory().editor().create().await?;

    let response = app
        .post("/api/v1/auth/login")
        .json(json!({ "email": user.email.to_uppercase(), "password": "password", "device_name": "iPhone" }))
        .await;

    response
        .assert_ok()
        .assert_json_path("user.role", "editor")
        .assert_json_path("token_type", "Bearer");

    let token = response.json()["token"].as_str().unwrap().to_owned();

    app.get("/api/v1/auth/me")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.email", user.email.as_str());

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/api/v1/auth/login")
        .json(json!({ "email": user.email, "password": "not-the-password" }))
        .await
        .assert_invalid(&["email"]);

    Ok(())
}

#[laravel::test]
async fn suspended_users_cannot_log_in_or_use_their_tokens(app: Application) -> laravel::Result<()> {
    let user = User::factory().suspended().create().await?;
    let token = token_for(&user).await?;

    app.post("/api/v1/auth/login")
        .json(json!({ "email": user.email, "password": "password" }))
        .await
        .assert_invalid(&["email"]);

    app.get("/api/v1/auth/me").token(&token).await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn logging_out_revokes_the_token(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = token_for(&user).await?;

    app.post("/api/v1/auth/logout").token(&token).await.assert_no_content();

    app.get("/api/v1/auth/me").token(&token).await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn unknown_tokens_are_unauthorized(app: Application) {
    app.get("/api/v1/auth/me")
        .token("twg_not-a-real-token")
        .await
        .assert_unauthorized();
    app.get("/api/v1/auth/me").await.assert_unauthorized();
}

#[laravel::test]
async fn registration_is_closed_until_it_is_enabled(app: Application) -> laravel::Result<()> {
    let registration = json!({
        "name": "New Member",
        "email": "member@example.com",
        "password": "a-long-and-unusual-passphrase-42",
        "password_confirmation": "a-long-and-unusual-passphrase-42",
    });

    app.post("/api/v1/auth/register")
        .json(&registration)
        .await
        .assert_forbidden();

    let admin = User::factory().administrator().create().await?;
    app.put("/api/v1/admin/settings")
        .token(token_for(&admin).await?)
        .json(json!({ "settings": { "site_name": "Example", "registration_enabled": true } }))
        .await
        .assert_ok();

    app.post("/api/v1/auth/register")
        .json(&registration)
        .await
        .assert_ok()
        .assert_json_path("user.role", "subscriber");

    Ok(())
}

#[laravel::test]
async fn the_admin_api_is_closed_to_subscribers_and_content_keys(app: Application) -> laravel::Result<()> {
    let subscriber = User::factory().create().await?;
    let admin = User::factory().administrator().create().await?;

    app.get("/api/v1/admin/me").await.assert_unauthorized();
    app.get("/api/v1/admin/me")
        .token(token_for(&subscriber).await?)
        .await
        .assert_forbidden();
    app.get("/api/v1/admin/me")
        .token(content_key_for(&admin).await?)
        .await
        .assert_forbidden();
    app.get("/api/v1/admin/me")
        .token(token_for(&admin).await?)
        .await
        .assert_ok();

    Ok(())
}
