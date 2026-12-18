use app::models::User;
use app::testing::token_for;
use laravel::http::client;
use laravel::testing::prelude::*;

const API: &str = "/api/v1/admin";

async fn admin_with_claude(app: &Application) -> laravel::Result<String> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;

    app.put(format!("{API}/agent/settings"))
        .token(&token)
        .json(json!({ "settings": {
            "provider": "anthropic",
            "connections": { "anthropic": { "api_key": "sk-ant-test" } },
        } }))
        .await
        .assert_ok();

    Ok(token)
}

async fn conversation(app: &Application, token: &str) -> u64 {
    app.post(format!("{API}/agent/conversations"))
        .token(token)
        .await
        .assert_created()
        .json()["data"]["id"]
        .as_u64()
        .unwrap()
}

fn claude_calls(name: &str, input: serde_json::Value) -> serde_json::Value {
    json!({
        "stop_reason": "tool_use",
        "content": [
            { "type": "thinking", "thinking": "", "signature": "sig" },
            { "type": "tool_use", "id": "toolu_1", "name": name, "input": input },
        ],
    })
}

fn claude_says(text: &str) -> serde_json::Value {
    json!({ "stop_reason": "end_turn", "content": [{ "type": "text", "text": text }] })
}

#[laravel::test]
async fn provider_keys_are_stored_and_never_shown(app: Application) -> laravel::Result<()> {
    let token = admin_with_claude(&app).await?;

    let shown = app
        .get(format!("{API}/agent/settings"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.provider", "anthropic")
        .assert_json_path("data.providers.0.has_key", true)
        .assert_json_path("data.problem", serde_json::Value::Null)
        .text();
    assert!(!shown.contains("sk-ant-test"));

    app.get(format!("{API}/agent"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.ready", true)
        .assert_json_path("data.model", "claude-opus-5-5");

    // Saving again without a key keeps the one already stored.
    app.put(format!("{API}/agent/settings"))
        .token(&token)
        .json(json!({ "settings": { "provider": "anthropic", "model": "claude-sonnet-5-5" } }))
        .await
        .assert_ok()
        .assert_json_path("data.providers.0.has_key", true);

    Ok(())
}

#[laravel::test]
async fn the_assistant_does_what_it_is_asked_with_tools(app: Application) -> laravel::Result<()> {
    let token = admin_with_claude(&app).await?;
    let id = conversation(&app, &token).await;

    let http = client::fake().with(
        "api.anthropic.com/v1/messages",
        client::sequence()
            .push(claude_calls(
                "create_post_type",
                json!({ "slug": "project", "name": "Projects", "singular_name": "Project" }),
            ))
            .push(claude_says("I created the Projects post type.")),
    );

    app.post(format!("{API}/agent/conversations/{id}/messages"))
        .token(&token)
        .json(json!({ "text": "Make a post type for our projects" }))
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "event: calling",
            "event: called",
            "event: said",
            "I created the Projects post type.",
            "event: finished",
        ]);

    http.assert_sent(|request| {
        request.has_header("x-api-key", "sk-ant-test")
            && request.data()["model"] == "claude-opus-5-5"
            && request.data()["tools"].as_array().is_some_and(|tools| tools.len() > 50)
    });
    // The second request hands the tool's result back, with the model's own blocks untouched.
    http.assert_sent(|request| {
        let messages = &request.data()["messages"];

        messages[1]["content"][0]["signature"] == "sig"
            && messages[2]["content"][0]["type"] == "tool_result"
            && messages[2]["content"][0]["is_error"] == false
    });

    app.get(format!("{API}/post-types"))
        .token(&token)
        .await
        .assert_see("\"slug\":\"project\"");

    app.get(format!("{API}/agent/conversations/{id}"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.title", "Make a post type for our projects")
        .assert_json_count_at("data.messages", 4)
        .assert_json_path("data.messages.1.calls.0.name", "create_post_type");

    Ok(())
}

#[laravel::test]
async fn deleting_waits_for_the_person_to_allow_it(app: Application) -> laravel::Result<()> {
    let token = admin_with_claude(&app).await?;
    let id = conversation(&app, &token).await;
    let entry = app
        .post(format!("{API}/entries"))
        .token(&token)
        .json(json!({ "post_type": "page", "title": "Old news" }))
        .await
        .assert_created()
        .json()["data"]["id"]
        .as_u64()
        .unwrap();

    let _http = client::fake().with(
        "api.anthropic.com/v1/messages",
        client::sequence()
            .push(claude_calls("delete_entry", json!({ "id": entry, "force": true })))
            .push(claude_says("Left it alone."))
            .push(claude_calls("delete_entry", json!({ "id": entry, "force": true })))
            .push(claude_says("Deleted.")),
    );

    app.post(format!("{API}/agent/conversations/{id}/messages"))
        .token(&token)
        .json(json!({ "text": "Delete the old news page" }))
        .await
        .assert_ok()
        .assert_see("event: asked");
    app.get(format!("{API}/entries/{entry}"))
        .token(&token)
        .await
        .assert_ok();

    app.post(format!("{API}/agent/conversations/{id}/approvals"))
        .token(&token)
        .json(json!({ "allowed": false }))
        .await
        .assert_ok()
        .assert_see("Left it alone.");
    app.get(format!("{API}/entries/{entry}"))
        .token(&token)
        .await
        .assert_ok();

    app.post(format!("{API}/agent/conversations/{id}/messages"))
        .token(&token)
        .json(json!({ "text": "Actually yes, delete it" }))
        .await
        .assert_see("event: asked");
    app.post(format!("{API}/agent/conversations/{id}/approvals"))
        .token(&token)
        .json(json!({ "allowed": true }))
        .await
        .assert_ok()
        .assert_see("Deleted.");
    app.get(format!("{API}/entries/{entry}"))
        .token(&token)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_local_ollama_model_can_drive_the_assistant(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    app.put(format!("{API}/agent/settings"))
        .token(&token)
        .json(json!({ "settings": {
            "provider": "ollama",
            "model": "qwen3",
            "connections": { "ollama": { "base_url": "http://ollama.internal:11434/" } },
        } }))
        .await
        .assert_ok();
    let id = conversation(&app, &token).await;

    let http = client::fake().with(
        "ollama.internal:11434/api/chat",
        client::sequence()
            .push(json!({ "message": { "role": "assistant", "content": "", "tool_calls": [
                { "function": { "name": "create_entry", "arguments": { "post_type": "page", "title": "About us" } } },
            ] } }))
            .push(json!({ "message": { "role": "assistant", "content": "The About us page is ready as a draft." } })),
    );

    app.post(format!("{API}/agent/conversations/{id}/messages"))
        .token(&token)
        .json(json!({ "text": "Add an about page" }))
        .await
        .assert_ok()
        .assert_see("The About us page is ready as a draft.");

    http.assert_sent(|request| {
        let messages = &request.data()["messages"];

        request.data()["model"] == "qwen3"
            && messages[0]["role"] == "system"
            && messages[3]["role"] == "tool"
            && messages[3]["tool_name"] == "create_entry"
    });
    app.get(format!("{API}/entries?post_type=page&search=About"))
        .token(&token)
        .await
        .assert_json_path("data.0.title", "About us");

    Ok(())
}

#[laravel::test]
async fn an_openai_compatible_vendor_can_drive_the_assistant(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    app.put(format!("{API}/agent/settings"))
        .token(&token)
        .json(json!({ "settings": {
            "provider": "openai",
            "model": "gpt-test",
            "connections": { "openai": { "api_key": "sk-openai" } },
        } }))
        .await
        .assert_ok();
    let id = conversation(&app, &token).await;

    let http = client::fake().with(
        "api.openai.com/v1/chat/completions",
        client::sequence()
            .push(json!({ "choices": [{ "message": { "role": "assistant", "content": null, "tool_calls": [
                { "id": "call_a", "type": "function", "function": { "name": "create_redirect", "arguments": "{\"source\":\"/old\",\"destination\":\"/new\"}" } },
            ] } }] }))
            .push(json!({ "choices": [{ "message": { "role": "assistant", "content": "Redirect added." } }] })),
    );

    app.post(format!("{API}/agent/conversations/{id}/messages"))
        .token(&token)
        .json(json!({ "text": "Redirect /old to /new" }))
        .await
        .assert_ok()
        .assert_see("Redirect added.");

    http.assert_sent(|request| {
        let messages = &request.data()["messages"];

        request.has_header("authorization", "Bearer sk-openai")
            && messages[2]["tool_calls"][0]["id"] == "call_a"
            && messages[3]["tool_call_id"] == "call_a"
    });
    app.get(format!("{API}/seo/redirects"))
        .token(&token)
        .await
        .assert_json_path("data.0.source", "/old");

    Ok(())
}

#[laravel::test]
async fn a_provider_s_refusal_is_told_to_the_person(app: Application) -> laravel::Result<()> {
    let token = admin_with_claude(&app).await?;
    let id = conversation(&app, &token).await;

    let _http = client::fake().with(
        "api.anthropic.com/*",
        client::response()
            .status(401)
            .json(json!({ "error": { "message": "invalid x-api-key" } })),
    );

    app.post(format!("{API}/agent/conversations/{id}/messages"))
        .token(&token)
        .json(json!({ "text": "Hello" }))
        .await
        .assert_ok()
        .assert_see("event: failed")
        .assert_see("Anthropic (Claude) answered 401: invalid x-api-key");

    Ok(())
}

#[laravel::test]
async fn conversations_are_private_and_the_assistant_needs_its_capability(app: Application) -> laravel::Result<()> {
    let token = admin_with_claude(&app).await?;
    let id = conversation(&app, &token).await;

    let other = token_for(&User::factory().administrator().create().await?).await?;
    app.get(format!("{API}/agent/conversations/{id}"))
        .token(&other)
        .await
        .assert_not_found();

    let editor = token_for(&User::factory().editor().create().await?).await?;
    app.get(format!("{API}/agent")).token(&editor).await.assert_forbidden();
    app.get(format!("{API}/agent/settings"))
        .token(&editor)
        .await
        .assert_forbidden();

    Ok(())
}
