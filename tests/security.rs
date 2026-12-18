use app::cms::security::Security;
use app::models::{Setting, User};
use app::testing::{content_key_for, token_for};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn configure(settings: Value) -> laravel::Result<()> {
    let security: Security = serde_json::from_value(settings)?;

    Setting::write(Security::KEY, &security).await
}

async fn admin_token() -> laravel::Result<String> {
    token_for(&User::factory().administrator().create().await?).await
}

fn admin_login(email: &str, password: &str) -> [(&'static str, String); 2] {
    [("email", email.to_owned()), ("password", password.to_owned())]
}

#[laravel::test]
async fn too_many_wrong_passwords_lock_the_admin_sign_in_until_unblocked(app: Application) -> laravel::Result<()> {
    configure(json!({ "lockout": { "max_failures": 3, "window_minutes": 15, "duration_minutes": 30 } })).await?;
    let user = User::factory().administrator().create().await?;

    for _ in 0..2 {
        app.post("/admin/login")
            .form(admin_login(&user.email, "wrong"))
            .await
            .assert_invalid_messages(&[("email", "do not match")]);
    }
    app.post("/admin/login")
        .form(admin_login(&user.email, "wrong"))
        .await
        .assert_invalid_messages(&[("email", "Try again in 30 minutes")]);

    app.post("/admin/login")
        .form(admin_login(&user.email, "password"))
        .await
        .assert_invalid_messages(&[("email", "Too many failed sign-in attempts")]);

    let token = admin_token().await?;
    let log = app
        .get("/api/v1/admin/security/lockouts?active=true")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.0.ip", "127.0.0.1")
        .assert_json_path("data.0.active", true)
        .json();
    let id = log["data"][0]["id"].as_u64().unwrap();

    app.delete(format!("/api/v1/admin/security/lockouts/{id}"))
        .token(&token)
        .await
        .assert_no_content();

    app.get("/api/v1/admin/security/lockouts?active=true")
        .token(&token)
        .await
        .assert_json_path("meta.total", 0);
    app.get("/api/v1/admin/security/lockouts")
        .token(&token)
        .await
        .assert_json_path("data.0.active", false);

    app.post("/admin/login")
        .form(admin_login(&user.email, "password"))
        .await
        .assert_redirect_to("/admin")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_successful_sign_in_forgets_earlier_wrong_passwords(app: Application) -> laravel::Result<()> {
    configure(json!({ "lockout": { "max_failures": 2 } })).await?;
    let user = User::factory().administrator().create().await?;

    app.post("/admin/login").form(admin_login(&user.email, "wrong")).await;
    app.post("/admin/login")
        .form(admin_login(&user.email, "password"))
        .await
        .assert_authenticated_as(&user);
    app.post("/admin/logout").await;

    app.post("/admin/login")
        .form(admin_login(&user.email, "wrong"))
        .await
        .assert_invalid_messages(&[("email", "do not match")]);

    Ok(())
}

#[laravel::test]
async fn allowlisted_addresses_are_never_locked_out(app: Application) -> laravel::Result<()> {
    configure(json!({ "lockout": { "max_failures": 1, "allowlist": ["127.0.0.0/8"] } })).await?;
    let user = User::factory().administrator().create().await?;

    app.post("/admin/login").form(admin_login(&user.email, "wrong")).await;
    app.post("/admin/login").form(admin_login(&user.email, "wrong")).await;

    app.post("/admin/login")
        .form(admin_login(&user.email, "password"))
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn user_lockouts_block_the_login_but_not_other_accounts(app: Application) -> laravel::Result<()> {
    configure(json!({ "lockout": { "max_failures": 2, "lock_by": "user", "duration_minutes": 0 } })).await?;
    let guessed = User::factory().editor().create().await?;
    let other = User::factory().editor().create().await?;

    for _ in 0..2 {
        app.post("/api/v1/auth/login")
            .json(json!({ "email": guessed.email, "password": "wrong" }))
            .await;
    }

    app.post("/api/v1/auth/login")
        .json(json!({ "email": guessed.email, "password": "password" }))
        .await
        .assert_invalid_messages(&[("email", "Contact the site administrator")]);

    app.post("/api/v1/auth/login")
        .json(json!({ "email": other.email, "password": "password" }))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn admins_can_block_an_address_by_hand(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;
    let user = User::factory().editor().create().await?;

    app.post("/api/v1/admin/security/lockouts")
        .token(&token)
        .json(json!({ "ip": "127.0.0.1", "reason": "Spam", "minutes": 60 }))
        .await
        .assert_created()
        .assert_json_path("reason", "Spam");

    app.post("/api/v1/auth/login")
        .json(json!({ "email": user.email, "password": "password" }))
        .await
        .assert_invalid_messages(&[("email", "Too many failed sign-in attempts")]);

    app.post("/api/v1/admin/security/lockouts")
        .token(&token)
        .json(json!({ "reason": "Nobody" }))
        .await
        .assert_invalid(&["ip"]);

    Ok(())
}

#[laravel::test]
async fn the_secret_key_is_kept_but_never_shown(app: Application) -> laravel::Result<()> {
    let token = admin_token().await?;
    let settings = json!({
        "lockout": { "max_failures": 5, "window_minutes": 15, "duration_minutes": 30, "lock_by": "ip", "allowlist": [] },
        "captcha": { "provider": "turnstile", "site_key": "site-key", "secret_key": "top-secret", "min_score": 0.5, "admin": true, "frontend": true },
    });

    app.put("/api/v1/admin/security")
        .token(&token)
        .json(json!({ "settings": settings }))
        .await
        .assert_ok()
        .assert_json_path("data.captcha.secret_key", "")
        .assert_json_path("data.captcha.has_secret_key", true);

    let mut resubmitted = settings.clone();
    resubmitted["captcha"]["secret_key"] = json!(null);
    app.put("/api/v1/admin/security")
        .token(&token)
        .json(json!({ "settings": resubmitted }))
        .await
        .assert_ok();

    assert_eq!(Security::read().await?.captcha.secret_key, "top-secret");

    app.get("/api/v1/admin/security")
        .token(&token)
        .await
        .assert_dont_see("top-secret");

    let mut no_keys = settings;
    no_keys["captcha"]["site_key"] = json!("");
    app.put("/api/v1/admin/security")
        .token(&token)
        .json(json!({ "settings": no_keys }))
        .await
        .assert_invalid(&["settings.captcha.site_key"]);

    Ok(())
}

#[laravel::test]
async fn editors_cannot_change_security(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    app.get("/api/v1/admin/security")
        .token(&token_for(&editor).await?)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_admin_sign_in_asks_for_a_captcha_once_one_is_set_up(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "challenges.cloudflare.com/*",
        |request: &client::Request| json!({ "success": request.data()["response"] == "human" }),
    );
    configure(json!({ "captcha": { "provider": "turnstile", "site_key": "site-key", "secret_key": "secret" } }))
        .await?;
    let user = User::factory().administrator().create().await?;

    app.get("/admin/login")
        .await
        .assert_inertia()
        .equals("captcha.provider", "turnstile")
        .equals("captcha.site_key", "site-key")
        .missing("captcha.secret_key");

    app.post("/admin/login")
        .form(admin_login(&user.email, "password"))
        .await
        .assert_invalid(&["captcha_token"]);

    app.post("/admin/login")
        .form([
            ("email", user.email.as_str()),
            ("password", "password"),
            ("captcha_token", "robot"),
        ])
        .await
        .assert_invalid_messages(&[("captcha_token", "failed")]);

    app.post("/admin/login")
        .form([
            ("email", user.email.as_str()),
            ("password", "password"),
            ("captcha_token", "human"),
        ])
        .await
        .assert_authenticated_as(&user);

    http.assert_sent(|request| {
        request.url() == "https://challenges.cloudflare.com/turnstile/v0/siteverify"
            && request.data()["secret"] == "secret"
            && request.data()["remoteip"] == "127.0.0.1"
    });

    Ok(())
}

#[laravel::test]
async fn frontend_sign_ins_and_sign_ups_need_a_passing_captcha(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("www.google.com/recaptcha/*", |request: &client::Request| {
        let score = if request.data()["response"] == "human" {
            0.9
        } else {
            0.1
        };

        json!({ "success": true, "score": score })
    });
    configure(json!({
        "captcha": { "provider": "recaptcha_v3", "site_key": "site-key", "secret_key": "s3cr3t-value", "min_score": 0.5, "admin": false },
    }))
    .await?;
    let user = User::factory().editor().create().await?;

    app.post("/api/v1/auth/login")
        .json(json!({ "email": user.email, "password": "password", "captcha_token": "bot" }))
        .await
        .assert_invalid(&["captcha_token"]);

    app.post("/api/v1/auth/login")
        .header("x-captcha-token", "human")
        .json(json!({ "email": user.email, "password": "password" }))
        .await
        .assert_ok();

    let mut general = app::cms::settings::General::read().await?;
    general.registration_enabled = true;
    Setting::write(app::cms::settings::General::KEY, &general).await?;

    app.post("/api/v1/auth/register")
        .json(json!({
            "name": "Sam",
            "email": "sam@example.com",
            "password": "a-long-password-1",
            "password_confirmation": "a-long-password-1",
        }))
        .await
        .assert_invalid(&["captcha_token"]);

    app.get("/api/v1/site")
        .token(&content_key_for(&user).await?)
        .await
        .assert_json_path("data.captcha.provider", "recaptcha_v3")
        .assert_json_path("data.captcha.site_key", "site-key")
        .assert_dont_see("s3cr3t-value");

    app.post("/admin/login")
        .form(admin_login(&user.email, "password"))
        .await
        .assert_valid(&["captcha_token"]);

    Ok(())
}

#[laravel::test]
async fn an_unreachable_captcha_provider_fails_the_check(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("api.hcaptcha.com/*", client::failed_connection());
    configure(json!({ "captcha": { "provider": "hcaptcha", "site_key": "site-key", "secret_key": "secret" } })).await?;
    let user = create!(User::factory() { role: "administrator" }).await?;

    app.post("/admin/login")
        .form([
            ("email", user.email.as_str()),
            ("password", "password"),
            ("captcha_token", "anything"),
        ])
        .await
        .assert_invalid(&["captcha_token"]);

    Ok(())
}
