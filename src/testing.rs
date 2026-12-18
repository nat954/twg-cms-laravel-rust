use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
        .seed_once(crate::seeders::defaults)
}

/// A bearer token like the one a login issues, for requests made as `user`.
pub async fn token_for(user: &crate::models::User) -> laravel::Result<String> {
    issue(user, crate::models::TokenKind::User, &["*"]).await
}

/// A frontend's API key: it reads content as `user` and nothing else.
pub async fn content_key_for(user: &crate::models::User) -> laravel::Result<String> {
    issue(user, crate::models::TokenKind::Key, &["content:read"]).await
}

async fn issue(
    user: &crate::models::User,
    kind: crate::models::TokenKind,
    abilities: &[&str],
) -> laravel::Result<String> {
    let abilities = abilities.iter().map(|ability| (*ability).to_owned()).collect();

    Ok(crate::cms::access::issue_token(user, "test", kind, abilities, None)
        .await?
        .plain)
}

/// A field group giving entries of `post_type` a rich text `body`, the way a
/// site's own field groups carry its writing.
pub async fn add_body_field(post_type: &str) -> laravel::Result<crate::models::FieldGroup> {
    use laravel::db::Json;
    use serde_json::json;

    let fields =
        serde_json::from_value(json!([{ "key": "field_body", "label": "Body", "name": "body", "type": "wysiwyg" }]))?;
    let location = serde_json::from_value(json!([[{ "param": "post_type", "operator": "==", "value": post_type }]]))?;

    laravel::model::create!(crate::models::FieldGroup {
        key: format!("group_body_{post_type}"),
        title: "Body",
        fields: Json(fields),
        location: Json(location),
        position: "normal",
        active: true,
        show_in_api: true,
    })
    .await
}
