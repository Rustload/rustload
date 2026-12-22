//! The MCP server over HTTP, as assistants of the current and earlier protocols call it.

use reqwest::{Method, RequestBuilder};
use serde_json::{Value, json};

use super::tests::{Api, answer};
use crate::db;

const VERSION: &str = "2026-07-28";

async fn start() -> Api {
    let api = Api::start(|_, _| {}).await;
    api.state.engine.settings.modify(|s| s.integrations.mcp = true).await.unwrap();
    api
}

/// A request without what Rustload's own interface sends.
fn post(api: &Api, body: &Value) -> RequestBuilder {
    api.http.post(format!("http://{}/mcp", api.state.address)).bearer_auth(api.api_key()).json(body)
}

fn modern(api: &Api, method: &str, mut params: Value) -> RequestBuilder {
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": VERSION,
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    let request = post(api, &json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params }))
        .header("mcp-protocol-version", VERSION)
        .header("mcp-method", method);
    match params["name"].as_str() {
        Some(name) => request.header("mcp-name", name),
        None => request,
    }
}

/// Calls a tool; `Err` holds what it refused.
async fn call(api: &Api, name: &str, arguments: Value) -> Result<Value, String> {
    let (status, body) = answer(modern(api, "tools/call", json!({ "name": name, "arguments": arguments }))).await;
    assert_eq!(status, 200, "{body}");
    let text = body["result"]["content"][0]["text"].as_str().unwrap();
    match body["result"]["isError"].as_bool().unwrap() {
        true => Err(text.to_owned()),
        false => Ok(serde_json::from_str(text).unwrap()),
    }
}

#[tokio::test]
async fn answers_only_the_key_and_only_when_enabled() {
    let api = Api::start(|_, _| {}).await;
    let ping = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" });
    assert_eq!(answer(post(&api, &ping)).await.0, 404);
    api.state.engine.settings.modify(|s| s.integrations.mcp = true).await.unwrap();
    assert_eq!(answer(post(&api, &ping)).await, (200, json!({ "jsonrpc": "2.0", "id": 1, "result": {} })));

    let url = format!("http://{}/mcp", api.state.address);
    let plain = || api.http.post(&url).json(&ping);
    assert_eq!(answer(plain().header("x-api-key", api.api_key())).await.0, 200);
    assert_eq!(answer(plain()).await.0, 401);
    assert_eq!(answer(plain().bearer_auth("wrong")).await.0, 401);
    // The session of the interface is not a key.
    let cookie = api.log_in().await;
    assert_eq!(answer(plain().header("cookie", cookie)).await.0, 401);
    // Neither streams nor sessions.
    for method in [Method::GET, Method::DELETE] {
        assert_eq!(answer(api.http.request(method, &url).bearer_auth(api.api_key())).await.0, 405);
    }
}

#[tokio::test]
async fn refuses_other_web_sites() {
    let api = Api::start(|config, _| config.auth_enabled = false).await;
    api.state.engine.settings.modify(|s| s.integrations.mcp = true).await.unwrap();
    let ping = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" });
    let url = format!("http://{}/mcp", api.state.address);
    let from = |origin: &str| api.http.post(&url).header("origin", origin).body(ping.to_string());
    assert_eq!(answer(api.http.post(&url).json(&ping)).await.0, 200);
    assert_eq!(answer(from(&format!("http://{}", api.state.address))).await.0, 200);
    for origin in ["https://evil.example", "http://127.0.0.1:1", "null"] {
        assert_eq!(answer(from(origin)).await.0, 403, "{origin}");
    }
}

#[tokio::test]
async fn follows_the_current_protocol() {
    let api = start().await;
    let (status, body) = answer(modern(&api, "server/discover", json!({}))).await;
    assert_eq!((status, &body["id"]), (200, &json!(7)));
    assert_eq!(body["result"]["resultType"], "complete");
    assert_eq!(body["result"]["supportedVersions"], json!([VERSION]));
    assert_eq!(body["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "rustload");

    let error = async |request: RequestBuilder| {
        let (status, body) = answer(request).await;
        (status, body["error"]["code"].as_i64().unwrap())
    };
    assert_eq!(error(modern(&api, "prompts/list", json!({}))).await, (404, -32601));
    // Headers that say something else than the body.
    let meta = json!({ "io.modelcontextprotocol/protocolVersion": VERSION });
    let list = |meta: &Value| {
        post(&api, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": { "_meta": meta } }))
    };
    assert_eq!(error(list(&meta)).await, (400, -32020));
    assert_eq!(error(list(&meta).header("mcp-protocol-version", VERSION)).await, (400, -32020));
    assert_eq!(error(list(&json!({})).header("mcp-protocol-version", VERSION)).await, (400, -32020));
    let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "pause", "_meta": meta } });
    let named = |name: &str| {
        post(&api, &call)
            .header("mcp-protocol-version", VERSION)
            .header("mcp-method", "tools/call")
            .header("mcp-name", name)
    };
    assert_eq!(error(named("get_status")).await, (400, -32020));
    assert_eq!(answer(named("=?base64?cGF1c2U=?=")).await.0, 200);
    // A version still to come.
    let meta = json!({ "io.modelcontextprotocol/protocolVersion": "2030-01-01" });
    let (status, body) = answer(list(&meta).header("mcp-protocol-version", "2030-01-01")).await;
    assert_eq!((status, &body["error"]["code"]), (400, &json!(-32022)));
    assert_eq!(body["error"]["data"], json!({ "supported": [VERSION], "requested": "2030-01-01" }));
}

#[tokio::test]
async fn follows_earlier_protocols() {
    let api = start().await;
    let send = |method: &str, params: Value| {
        post(&api, &json!({ "jsonrpc": "2.0", "id": "a", "method": method, "params": params }))
    };
    for (asked, given) in [("2025-06-18", "2025-06-18"), ("2024-11-05", "2025-11-25")] {
        let (status, body) = answer(send("initialize", json!({ "protocolVersion": asked }))).await;
        assert_eq!((status, &body["result"]["protocolVersion"]), (200, &json!(given)));
        assert_eq!(body["result"]["serverInfo"]["name"], "rustload");
    }
    let notice = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    assert_eq!(answer(post(&api, &notice)).await, (202, Value::Null));
    let request = send("tools/list", json!({})).header("mcp-protocol-version", "2025-11-25");
    assert!(answer(request).await.1["result"]["tools"].as_array().unwrap().len() > 5);
    let (_, body) = answer(send("tools/call", json!({ "name": "nothing" }))).await;
    assert_eq!(body["error"]["code"], -32602);

    for (body, code) in [("{", -32700), ("[]", -32600), (r#"{"id":1,"method":"ping"}"#, -32600)] {
        let request = post(&api, &Value::Null).body(body);
        assert_eq!(answer(request).await.1["error"]["code"], code, "{body}");
    }
    let request = post(&api, &json!({ "jsonrpc": "2.0", "id": 1, "method": "ping", "params": "x".repeat(1 << 20) }));
    assert_eq!(answer(request).await.0, 413);
}

#[tokio::test]
async fn every_tool_answers_and_none_deletes() {
    let api = start().await;
    let (_, body) = answer(modern(&api, "tools/list", json!({}))).await;
    for tool in body["result"]["tools"].as_array().unwrap() {
        let name = tool["name"].as_str().unwrap();
        assert!(!name.contains("delete") && !name.contains("remove"), "{name}");
        assert_eq!(tool["annotations"]["destructiveHint"], false);
        // Known to the server, whatever it thinks of the argument.
        let refused = call(&api, name, json!({ "surprise": 1 })).await.unwrap_err();
        assert!(refused.contains("surprise"), "{name}: {refused}");
    }
}

#[tokio::test]
async fn adds_follows_and_renames() {
    let api = start().await;
    let added = call(
        &api,
        "add_download",
        json!({ "links": ["https://files.example/secret-token/a.bin"], "name": "Holiday", "paused": true }),
    )
    .await
    .unwrap();
    let download = &added["added"][0];
    let id = download["id"].as_i64().unwrap();
    assert_eq!((&download["name"], &download["status"]), (&json!("Holiday"), &json!("paused")));
    assert!(!added.to_string().contains("secret-token"));

    let list = call(&api, "list_downloads", json!({ "limit": 5 })).await.unwrap();
    assert_eq!((&list["total"], &list["downloads"][0]["id"]), (&json!(1), &json!(id)));
    let renamed = call(&api, "rename_download", json!({ "id": id, "name": "Summer" })).await.unwrap();
    assert_eq!(renamed["name"], "Summer");
    assert_eq!(call(&api, "pause", json!({})).await.unwrap(), json!({ "queue_paused": true }));
    assert!(api.state.engine.is_paused());
    assert_eq!(call(&api, "get_status", json!({})).await.unwrap()["paused"], true);
    let resumed = call(&api, "resume", json!({ "id": id })).await.unwrap();
    assert_eq!(resumed["status"], "queued");

    // What is refused is explained.
    let error = call(&api, "add_download", json!({ "links": ["nothing"] })).await.unwrap_err();
    assert_eq!(error, "no link found");
    let error =
        call(&api, "add_download", json!({ "links": ["https://a.example/a"], "folder": "Nope" })).await.unwrap_err();
    let folder = db::categories::list(api.state.db()).await.unwrap().remove(0).name;
    assert!(error.contains(&folder), "{error}");
    assert_eq!(call(&api, "get_download", json!({ "id": 999 })).await.unwrap_err(), "download not found");
    let error = call(&api, "move_download", json!({ "id": id, "folder": folder })).await.unwrap_err();
    assert!(!error.is_empty());
}
