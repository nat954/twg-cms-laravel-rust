use app::cms::access;
use app::models::{TokenKind, User};
use app::testing::token_for;
use laravel::testing::prelude::*;

async fn mcp_key(user: &User) -> laravel::Result<String> {
    Ok(
        access::issue_token(user, "Claude Code", TokenKind::Key, vec!["mcp".to_owned()], None)
            .await?
            .plain,
    )
}

fn request(id: u64, method: &str, params: serde_json::Value) -> serde_json::Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

fn tool_call(name: &str, arguments: serde_json::Value) -> serde_json::Value {
    request(1, "tools/call", json!({ "name": name, "arguments": arguments }))
}

#[laravel::test]
async fn a_client_that_opens_with_a_handshake_lists_and_calls_tools(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let key = mcp_key(&admin).await?;

    app.post("/api/mcp")
        .token(&key)
        .json(request(
            1,
            "initialize",
            json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }),
        ))
        .await
        .assert_ok()
        .assert_json_path("result.protocolVersion", "2025-06-18")
        .assert_json_path("result.serverInfo.name", "twg-cms");

    app.post("/api/mcp")
        .token(&key)
        .json(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
        .await
        .assert_status(202);

    let listed = app
        .post("/api/mcp")
        .token(&key)
        .json(request(2, "tools/list", json!({})))
        .await
        .assert_ok()
        .json();
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();

    assert!(names.contains(&"create_post_type"));
    assert!(names.contains(&"create_entry"));

    app.post("/api/mcp")
        .token(&key)
        .json(tool_call(
            "create_post_type",
            json!({ "slug": "project", "name": "Projects", "singular_name": "Project", "is_public": true }),
        ))
        .await
        .assert_ok()
        .assert_json_path("result.isError", false);

    let created = app
        .post("/api/mcp")
        .token(&key)
        .json(tool_call(
            "create_entry",
            json!({ "post_type": "project", "title": "Woolshed", "status": "published" }),
        ))
        .await
        .assert_ok()
        .assert_json_path("result.isError", false)
        .json();
    let entry: serde_json::Value = serde_json::from_str(created["result"]["content"][0]["text"].as_str().unwrap())?;

    app.get(format!("/api/v1/admin/entries/{}", entry["data"]["id"]))
        .token(&token_for(&admin).await?)
        .await
        .assert_ok()
        .assert_json_path("data.title", "Woolshed")
        .assert_json_path("data.author_id", admin.id);

    Ok(())
}

#[laravel::test]
async fn a_tool_reports_what_the_management_api_rejects(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let key = mcp_key(&admin).await?;

    let rejected = app
        .post("/api/mcp")
        .token(&key)
        .json(tool_call(
            "create_entry",
            json!({ "post_type": "nonsense", "title": "Lost" }),
        ))
        .await
        .assert_ok()
        .assert_json_path("result.isError", true)
        .json();

    assert!(
        rejected["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("post_type")
    );

    app.post("/api/mcp")
        .token(&key)
        .json(tool_call("get_entry", json!({})))
        .await
        .assert_json_path("result.isError", true)
        .assert_json_path("result.content.0.text", "`id` is required.");

    Ok(())
}

#[laravel::test]
async fn tools_follow_the_role_of_the_key_s_user(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    app.put("/api/v1/admin/roles/editor")
        .token(&token_for(&admin).await?)
        .json(json!({ "name": "Editor", "capabilities": ["admin.access", "agent.use", "entries.view", "entries.create"] }))
        .await
        .assert_ok();

    let editor = User::factory().editor().create().await?;
    let key = mcp_key(&editor).await?;

    let listed = app
        .post("/api/mcp")
        .token(&key)
        .json(request(1, "tools/list", json!({})))
        .await
        .assert_ok()
        .json();
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();

    assert!(names.contains(&"create_entry"));
    assert!(!names.contains(&"create_post_type"));

    // A tool the list leaves out is still refused by the route it calls.
    app.post("/api/mcp")
        .token(&key)
        .json(tool_call(
            "create_post_type",
            json!({ "slug": "sneaky", "name": "Sneaky", "singular_name": "Sneaky" }),
        ))
        .await
        .assert_ok()
        .assert_json_path("result.isError", true);

    Ok(())
}

#[laravel::test]
async fn only_keys_made_for_mcp_connect(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let content_key = app::testing::content_key_for(&admin).await?;

    app.post("/api/mcp")
        .json(request(1, "tools/list", json!({})))
        .await
        .assert_status(401);
    app.post("/api/mcp")
        .token(&content_key)
        .json(request(1, "tools/list", json!({})))
        .await
        .assert_status(403);

    let subscriber = User::factory().role("subscriber").create().await?;
    app.post("/api/mcp")
        .token(&mcp_key(&subscriber).await?)
        .json(request(1, "tools/list", json!({})))
        .await
        .assert_status(403);

    // An MCP key opens the MCP server and nothing else.
    app.get("/api/v1/admin/entries")
        .token(&mcp_key(&admin).await?)
        .await
        .assert_status(403);

    Ok(())
}

#[laravel::test]
async fn a_stateless_client_names_its_version_on_every_request(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let key = mcp_key(&admin).await?;
    let meta = json!({ "io.modelcontextprotocol/protocolVersion": "2026-07-28" });

    app.post("/api/mcp")
        .token(&key)
        .header("MCP-Protocol-Version", "2026-07-28")
        .header("Mcp-Method", "server/discover")
        .json(request(1, "server/discover", json!({ "_meta": meta })))
        .await
        .assert_ok()
        .assert_json_path("result.supportedVersions.0", "2026-07-28")
        .assert_json_path("result.resultType", "complete");

    app.post("/api/mcp")
        .token(&key)
        .header("MCP-Protocol-Version", "2026-07-28")
        .header("Mcp-Method", "tools/call")
        .header("Mcp-Name", "get_dashboard")
        .json(request(
            2,
            "tools/call",
            json!({ "name": "get_dashboard", "arguments": {}, "_meta": meta }),
        ))
        .await
        .assert_ok()
        .assert_json_path("result.isError", false);

    // Headers that disagree with the body are refused.
    app.post("/api/mcp")
        .token(&key)
        .header("MCP-Protocol-Version", "2026-07-28")
        .header("Mcp-Method", "tools/call")
        .header("Mcp-Name", "delete_entry")
        .json(request(
            3,
            "tools/call",
            json!({ "name": "get_dashboard", "arguments": {}, "_meta": meta }),
        ))
        .await
        .assert_status(400)
        .assert_json_path("error.code", -32020);

    app.post("/api/mcp")
        .token(&key)
        .header("MCP-Protocol-Version", "2030-01-01")
        .header("Mcp-Method", "tools/list")
        .json(request(
            4,
            "tools/list",
            json!({ "_meta": { "io.modelcontextprotocol/protocolVersion": "2030-01-01" } }),
        ))
        .await
        .assert_status(400)
        .assert_json_path("error.code", -32022);

    Ok(())
}

#[laravel::test]
async fn forms_are_built_and_their_entries_read_over_mcp(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let key = mcp_key(&admin).await?;

    let created = app
        .post("/api/mcp")
        .token(&key)
        .json(tool_call(
            "create_form",
            json!({
                "title": "Newsletter",
                "fields": [{ "type": "email", "label": "Email", "required": true }],
            }),
        ))
        .await
        .assert_ok()
        .assert_json_path("result.isError", false)
        .json();
    let form: serde_json::Value =
        serde_json::from_str(created["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let id = form["data"]["id"].as_u64().unwrap();

    app.post("/api/v1/forms/newsletter/submissions")
        .json(json!({ "fields": { "email": "sam@example.com" } }))
        .await
        .assert_created();

    let listed = app
        .post("/api/mcp")
        .token(&key)
        .json(tool_call("list_form_entries", json!({ "form": id, "unread": true })))
        .await
        .assert_ok()
        .assert_json_path("result.isError", false)
        .json();
    assert!(
        listed["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("sam@example.com")
    );

    Ok(())
}
