use std::io::{Cursor, Write};

use app::cms::access;
use app::models::{Media, TokenKind, User};
use app::testing::token_for;
use laravel::http::client::{self, Attachment};
use laravel::storage;
use laravel::testing::prelude::*;
use zip::write::SimpleFileOptions;

const API: &str = "/api/v1/admin";

async fn mcp_key(user: &User) -> laravel::Result<String> {
    Ok(
        access::issue_token(user, "Claude Code", TokenKind::Key, vec!["mcp".to_owned()], None)
            .await?
            .plain,
    )
}

fn tool_call(name: &str, arguments: serde_json::Value) -> serde_json::Value {
    json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } })
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image::RgbImage::new(width, height)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();

    bytes.into_inner()
}

fn zip_of(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));

    for (name, contents) in entries {
        archive.start_file(*name, SimpleFileOptions::default()).unwrap();
        archive.write_all(contents).unwrap();
    }

    archive.finish().unwrap().into_inner()
}

#[laravel::test]
async fn a_csv_handed_over_can_be_read_in_parts_over_mcp(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let admin = User::factory().administrator().create().await?;
    let key = mcp_key(&admin).await?;

    let rows: String = (1..=30).map(|row| format!("Person {row},{row}\n")).collect();
    let uploaded = app
        .post("/api/mcp/files")
        .token(&key)
        .attach("file", Attachment::from_data(format!("name,age\n{rows}"), "people.csv"))
        .await
        .assert_created()
        .assert_json_path("data.0.name", "people.csv")
        .assert_json_path("data.0.mime_type", "text/csv")
        .assert_json_path("data.0.is_text", true)
        .json();
    let id = uploaded["data"][0]["id"].as_u64().unwrap();

    app.post("/api/mcp")
        .token(&key)
        .json(tool_call("read_file", json!({ "id": id, "from_line": 30, "lines": 5 })))
        .await
        .assert_ok()
        .assert_json_path("result.isError", false)
        .assert_see("\\\"total_lines\\\":31")
        .assert_see("Person 29,29\\\\nPerson 30,30")
        .assert_dont_see("Person 28,28");

    app.post("/api/mcp")
        .token(&key)
        .json(tool_call("list_files", json!({})))
        .await
        .assert_ok()
        .assert_see("people.csv");

    Ok(())
}

#[laravel::test]
async fn a_zip_is_unpacked_and_its_media_added_to_the_library(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let public = storage::fake("public")?;
    let admin = User::factory().administrator().create().await?;
    let key = mcp_key(&admin).await?;

    let archive = zip_of(&[
        ("photos/barn.png", png(40, 20)),
        ("photos/notes.txt", b"Taken in March".to_vec()),
        ("__MACOSX/photos/._barn.png", b"clutter".to_vec()),
        (".DS_Store", b"clutter".to_vec()),
        ("../../escape.png", png(4, 4)),
    ]);

    app.post("/api/mcp/files")
        .token(&key)
        .attach("file", Attachment::from_data(archive, "farm.zip"))
        .await
        .assert_created()
        .assert_json_path("meta.total", 2)
        .assert_json_path("meta.archive", "farm.zip")
        .assert_json_path("data.0.name", "photos/barn.png")
        .assert_json_path("data.0.can_be_media", true)
        .assert_json_path("data.1.name", "photos/notes.txt")
        .assert_json_path("data.1.can_be_media", false);

    let added = app
        .post("/api/mcp")
        .token(&key)
        .json(tool_call("add_files_to_media", json!({ "archive": "farm.zip" })))
        .await
        .assert_ok()
        .assert_json_path("result.isError", false)
        .assert_see("barn.png")
        .assert_see("This type of file cannot be added to the media library.")
        .json();
    assert!(
        added["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("media_id")
    );

    let media = Media::query().first().await?.expect("the image is in the library");
    assert_eq!(media.filename, "barn.png");
    assert_eq!(media.mime_type.as_deref(), Some("image/png"));
    assert_eq!((media.width, media.height), (Some(40), Some(20)));
    assert_eq!(media.uploaded_by, Some(admin.id));
    public.assert_exists(&media.path).await;

    // What went into the library leaves the list; what was refused stays.
    app.get(format!("{API}/agent/files"))
        .token(token_for(&admin).await?)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.name", "photos/notes.txt");

    Ok(())
}

#[laravel::test]
async fn a_small_file_can_be_written_into_a_tool_call(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let admin = User::factory().administrator().create().await?;
    let key = mcp_key(&admin).await?;

    app.post("/api/mcp")
        .token(&key)
        .json(tool_call(
            "upload_file",
            json!({ "name": "greeting.md", "content": "IyBIZWxsbw==", "encoding": "base64" }),
        ))
        .await
        .assert_ok()
        .assert_json_path("result.isError", false)
        .assert_see("greeting.md")
        .assert_see("text/markdown");

    Ok(())
}

#[laravel::test]
async fn files_belong_to_whoever_handed_them_over(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let owner = token_for(&User::factory().administrator().create().await?).await?;
    let other = token_for(&User::factory().administrator().create().await?).await?;
    let editor = User::factory().create().await?;

    let id = app
        .post(format!("{API}/agent/files"))
        .token(&owner)
        .attach("file", Attachment::from_data("a,b\n1,2\n", "table.csv"))
        .await
        .assert_created()
        .json()["data"][0]["id"]
        .as_u64()
        .unwrap();

    app.get(format!("{API}/agent/files/{id}"))
        .token(&other)
        .await
        .assert_not_found();
    app.get(format!("{API}/agent/files"))
        .token(&other)
        .await
        .assert_json_count_at("data", 0);
    app.post(format!("{API}/agent/files/media"))
        .token(&other)
        .json(json!({ "files": [id] }))
        .await
        .assert_ok()
        .assert_json_count_at("data.added", 0)
        .assert_json_count_at("data.refused", 0);
    app.post("/api/mcp/files")
        .token(token_for(&editor).await?)
        .attach("file", Attachment::from_data("a", "a.txt"))
        .await
        .assert_forbidden();

    app.delete(format!("{API}/agent/files/{id}"))
        .token(&owner)
        .await
        .assert_no_content();
    app.get(format!("{API}/agent/files/{id}"))
        .token(&owner)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_assistant_is_told_about_files_sent_with_a_message(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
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
    let conversation = app
        .post(format!("{API}/agent/conversations"))
        .token(&token)
        .await
        .json()["data"]["id"]
        .as_u64()
        .unwrap();
    let file = app
        .post(format!("{API}/agent/files"))
        .token(&token)
        .attach("file", Attachment::from_data("name\nAnna\n", "people.csv"))
        .await
        .json()["data"][0]["id"]
        .as_u64()
        .unwrap();
    app.post(format!("{API}/agent/files"))
        .token(&token)
        .attach(
            "file",
            Attachment::from_data(zip_of(&[("a.png", png(2, 2)), ("b.png", png(2, 2))]), "pair.zip"),
        )
        .await
        .assert_created();

    let http = client::fake().with(
        "api.anthropic.com/v1/messages",
        json!({ "stop_reason": "end_turn", "content": [{ "type": "text", "text": "Got them." }] }),
    );

    app.post(format!("{API}/agent/conversations/{conversation}/messages"))
        .token(&token)
        .json(json!({ "text": "Import these", "files": [file], "archives": ["pair.zip"] }))
        .await
        .assert_ok()
        .assert_see("Got them.");

    http.assert_sent(|request| {
        let data = request.data();
        let said = data["messages"][0]["content"].as_str().unwrap_or_default();

        said.starts_with("Import these")
            && said.contains(&format!("people.csv (file {file}, text/csv, 10 bytes)"))
            && said.contains("pair.zip (zip archive, unpacked into 2 files)")
    });

    app.get(format!("{API}/agent/conversations/{conversation}"))
        .token(&token)
        .await
        .assert_json_path("data.messages.0.text", "Import these")
        .assert_json_count_at("data.messages.0.files", 2);

    Ok(())
}
