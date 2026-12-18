//! A Model Context Protocol server over Streamable HTTP, so AI tools such as
//! Claude Code can work on the site from elsewhere. A caller sends a key with
//! the `mcp` ability and gets the tools its user's role allows.
//!
//! Both protocol eras are served: clients that open with `initialize`
//! (2025-11-25 and earlier), and stateless ones that put the protocol version
//! on every request (2026-07-28).

pub mod files;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::cms::access;
use crate::cms::agent::tools::{self, Effect, Tool};
use crate::http::middleware::ManagementApi;
use crate::models::{ApiToken, User};

const STATELESS: &str = "2026-07-28";
const HANDSHAKE: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
const VERSION_META: &str = "io.modelcontextprotocol/protocolVersion";
const SERVER_META: &str = "io.modelcontextprotocol/serverInfo";

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const HEADER_MISMATCH: i64 = -32020;
const UNSUPPORTED_VERSION: i64 = -32022;

const INSTRUCTIONS: &str = "These tools manage a TWG CMS website: its entries, post types, taxonomies, custom field groups, menus, media, options, SEO, users, and settings. Call get_site_overview first to learn the site's post types and slugs. Tools that update a record say when they replace it whole; read the record first in that case. To work with files (media, CSV, zip archives), send each one as a multipart POST, field `file`, to `/api/mcp/files` on this server with the same Authorization header; a zip is unpacked on the server. Then use list_files, read_file, and add_files_to_media.";

struct Failure {
    status: StatusCode,
    code: i64,
    message: String,
    data: Option<Value>,
}

impl Failure {
    fn new(status: StatusCode, code: i64, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            data: None,
        }
    }
}

/// Lets in a key that may use MCP, held by someone who may use the assistant.
async fn admit(request: &Request, user: &User) -> laravel::Result<()> {
    let token = request.extension::<ApiToken>().or_abort(401)?;
    laravel::abort_unless(token.allows("mcp"), 403)?;

    access::authorize(user, "agent.use").await
}

pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    admit(&request, &user).await?;

    let Ok(message) = request.json::<Value>() else {
        return Ok(failed(
            &Value::Null,
            Failure::new(StatusCode::BAD_REQUEST, PARSE_ERROR, "The body is not JSON."),
        ));
    };
    let id = message.get("id").cloned().unwrap_or_default();
    let Some(method) = message["method"].as_str() else {
        return Ok(failed(
            &id,
            Failure::new(
                StatusCode::BAD_REQUEST,
                INVALID_REQUEST,
                "Send one JSON-RPC request per POST.",
            ),
        ));
    };

    if id.is_null() {
        return Ok(StatusCode::ACCEPTED.into_response());
    }

    let stateless = message["params"]["_meta"][VERSION_META].as_str();

    if let Err(failure) = check_headers(&request, &message, method, stateless) {
        return Ok(failed(&id, failure));
    }

    let result = match method {
        "initialize" => Ok(handshake(&message["params"])),
        "server/discover" => Ok(json!({
            "supportedVersions": [STATELESS],
            "capabilities": { "tools": {} },
            "instructions": INSTRUCTIONS,
            "ttlMs": 3_600_000,
            "cacheScope": "public",
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({
            "tools": tools::available_to(&user).await?.into_iter().map(described).collect::<Vec<_>>(),
            "ttlMs": 60_000,
            "cacheScope": "private",
        })),
        "tools/call" => call(&request, &user, &message["params"]).await?,
        _ => Err(Failure::new(
            if stateless.is_some() {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::OK
            },
            METHOD_NOT_FOUND,
            format!("This server has no `{method}` method."),
        )),
    };

    Ok(match result {
        Ok(mut result) => {
            result["resultType"] = json!("complete");
            result["_meta"] = json!({ SERVER_META: server_info() });

            Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })).into_response()
        }
        Err(failure) => failed(&id, failure),
    })
}

fn server_info() -> Value {
    json!({ "name": "twg-cms", "title": "TWG CMS", "version": env!("CARGO_PKG_VERSION") })
}

fn handshake(params: &Value) -> Value {
    let requested = params["protocolVersion"].as_str().unwrap_or_default();
    let version = HANDSHAKE
        .into_iter()
        .find(|version| *version == requested)
        .unwrap_or(HANDSHAKE[0]);

    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": server_info(),
        "instructions": INSTRUCTIONS,
    })
}

/// A stateless request repeats its version, method, and tool name in headers,
/// which must agree with the body so that proxies routing on them can be trusted.
fn check_headers(request: &Request, message: &Value, method: &str, stateless: Option<&str>) -> Result<(), Failure> {
    let header = request.header("mcp-protocol-version");

    let Some(version) = stateless else {
        return match header {
            Some(version) if version != STATELESS && !HANDSHAKE.contains(&version) => Err(unsupported(version)),
            _ => Ok(()),
        };
    };

    if version != STATELESS {
        return Err(unsupported(version));
    }

    let mismatch = |name: &str| {
        Failure::new(
            StatusCode::BAD_REQUEST,
            HEADER_MISMATCH,
            format!("Header mismatch: the {name} header is missing or does not match the body."),
        )
    };

    if header != Some(version) {
        return Err(mismatch("MCP-Protocol-Version"));
    }
    if request.header("mcp-method") != Some(method) {
        return Err(mismatch("Mcp-Method"));
    }
    if method == "tools/call" {
        let named = request.header("mcp-name").map(decoded);

        if named.as_deref() != message["params"]["name"].as_str() {
            return Err(mismatch("Mcp-Name"));
        }
    }

    Ok(())
}

fn unsupported(requested: &str) -> Failure {
    Failure {
        status: StatusCode::BAD_REQUEST,
        code: UNSUPPORTED_VERSION,
        message: "Unsupported protocol version".to_owned(),
        data: Some(json!({
            "supported": [STATELESS, HANDSHAKE[0], HANDSHAKE[1], HANDSHAKE[2]],
            "requested": requested,
        })),
    }
}

/// Header values that are not plain ASCII arrive as `=?base64?...?=`.
fn decoded(value: &str) -> String {
    value
        .strip_prefix("=?base64?")
        .and_then(|rest| rest.strip_suffix("?="))
        .and_then(|encoded| STANDARD.decode(encoded).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_else(|| value.to_owned())
}

fn described(tool: &Tool) -> Value {
    json!({
        "name": tool.name,
        "description": tool.description,
        "inputSchema": tool.input_schema(),
        "annotations": {
            "readOnlyHint": tool.effect == Effect::Reads,
            "destructiveHint": tool.effect == Effect::Deletes,
        },
    })
}

async fn call(request: &Request, user: &User, params: &Value) -> laravel::Result<Result<Value, Failure>> {
    let name = params["name"].as_str().unwrap_or_default();

    let Some(tool) = tools::find(name) else {
        return Ok(Err(Failure::new(
            StatusCode::OK,
            INVALID_PARAMS,
            format!("There is no `{name}` tool."),
        )));
    };

    let api = request.extension::<ManagementApi>().or_abort(500)?;
    let outcome = tool.run(api, user, &params["arguments"]).await?;

    Ok(Ok(json!({
        "content": [{ "type": "text", "text": outcome.content }],
        "isError": outcome.failed,
    })))
}

fn failed(id: &Value, failure: Failure) -> Response {
    let mut error = json!({ "code": failure.code, "message": failure.message });

    if let Some(data) = failure.data {
        error["data"] = data;
    }

    (
        failure.status,
        Json(json!({ "jsonrpc": "2.0", "id": id, "error": error })),
    )
        .into_response()
}
