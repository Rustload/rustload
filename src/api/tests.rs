//! The API over HTTP: who may call what, first start, limits. Requests come from 127.0.0.1.

use std::{path::Path, sync::Arc};

use reqwest::{Method, RequestBuilder, StatusCode};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use super::{AppState, bind, serve};
use crate::{config::Config, logging::LogBuffer};

pub(super) struct Api {
    pub state: AppState,
    pub http: reqwest::Client,
    stop: CancellationToken,
    dir: tempfile::TempDir,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

impl Api {
    pub async fn start(configure: impl FnOnce(&mut Config, &Path)) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut config = Config::for_tests(dir.path());
        config.auth_enabled = true;
        configure(&mut config, dir.path());
        let config = Arc::new(config);
        let stop = CancellationToken::new();
        let engine = crate::testing::engine_with(config.clone(), stop.clone()).await;
        let listener = bind(config.bind).await.unwrap();
        let state = AppState::new(engine, config, Arc::new(LogBuffer::new()), listener.local_addr().unwrap());
        tokio::spawn(serve(listener, state.clone(), stop.clone()));
        Self { state, http: reqwest::Client::new(), stop, dir }
    }

    pub fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.http.request(method, format!("http://{}{path}", self.state.address)).header("x-rustload-request", "1")
    }

    pub fn get(&self, path: &str) -> RequestBuilder {
        self.request(Method::GET, path)
    }

    pub fn post(&self, path: &str, body: &Value) -> RequestBuilder {
        self.request(Method::POST, path).json(body)
    }

    pub fn api_key(&self) -> String {
        self.state.engine.settings.get().integrations.api_key.clone()
    }

    /// Creates the administrator and returns its session cookie.
    pub async fn log_in(&self) -> String {
        let account = json!({ "username": "admin", "password": "correct horse" });
        let response = self.post("/api/auth/setup", &account).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        response.headers()["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_owned()
    }
}

pub(super) async fn answer(request: RequestBuilder) -> (u16, Value) {
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, serde_json::from_str(&response.text().await.unwrap()).unwrap_or(Value::Null))
}

#[tokio::test]
async fn api_key_reads_categories_but_does_not_change_them() {
    let api = Api::start(|_, _| {}).await;
    let key = api.api_key();
    let body = json!({ "name": "Tools", "path": "tools" });
    assert_eq!(answer(api.get("/api/categories").header("x-api-key", &key)).await.0, 200);
    for (method, path) in [
        (Method::POST, "/api/categories"),
        (Method::PUT, "/api/categories/1"),
        (Method::DELETE, "/api/categories/1"),
        (Method::POST, "/api/categories/reorder"),
    ] {
        let (status, error) = answer(api.request(method.clone(), path).header("x-api-key", &key).json(&body)).await;
        assert_eq!((status, &error["code"]), (403, &json!("SESSION_REQUIRED")), "{method} {path}");
    }
    let cookie = api.log_in().await;
    assert_eq!(answer(api.post("/api/categories", &body).header("cookie", &cookie)).await.0, 200);

    // Nobody sends files to the config folder.
    let config_dir = api.dir.path().join("config").join("bin");
    for path in [config_dir.to_str().unwrap(), "../config/bin"] {
        let body = json!({ "name": "Tools", "path": path });
        for request in [api.post("/api/categories", &body), api.request(Method::PUT, "/api/categories/1").json(&body)] {
            let (status, error) = answer(request.header("cookie", &cookie)).await;
            assert_eq!((status, &error["code"]), (400, &json!("CONFIG_FOLDER")), "{path}");
        }
    }
}

#[tokio::test]
async fn refuses_public_host_names_while_the_login_is_off() {
    let api = Api::start(|config, _| {
        config.auth_enabled = false;
        config.allowed_hosts = vec!["rustload.example.com".into(), "*.example.org".into()];
    })
    .await;
    let get = |path: &str, host: &str| api.get(path).header("host", host);
    for host in ["nas:8800", "192.168.1.5:8800", "rustload.example.com", "a.example.org:443"] {
        assert_eq!(answer(get("/api/system", host)).await.0, 200, "{host}");
    }
    let (status, error) = answer(get("/api/system", "evil.example.net:8800")).await;
    assert_eq!((status, &error["code"]), (403, &json!("HOST_NOT_ALLOWED")));
    assert!(error["error"].as_str().unwrap().contains("RUSTLOAD_ALLOWED_HOSTS"));

    let page = get("/", "evil.example.net").send().await.unwrap();
    assert_eq!(page.status(), StatusCode::FORBIDDEN);
    assert!(page.headers()["content-type"].to_str().unwrap().starts_with("text/plain"));
    assert!(page.text().await.unwrap().contains("RUSTLOAD_ALLOWED_HOSTS"));
    assert_eq!(answer(get("/api/health", "evil.example.net")).await.0, 200);

    // The login protects the others.
    let api = Api::start(|_, _| {}).await;
    assert_eq!(answer(api.get("/api/auth/status").header("host", "evil.example.net")).await.0, 200);
}

#[tokio::test]
async fn first_account_needs_the_setup_code_from_outside() {
    let api = Api::start(|_, _| {}).await;
    let outside = |request: RequestBuilder| request.header("x-forwarded-for", "203.0.113.5");
    let code_required = |status: (u16, Value)| status.1["setup_code_required"].clone();
    assert_eq!(code_required(answer(api.get("/api/auth/status")).await), json!(false));
    assert_eq!(code_required(answer(outside(api.get("/api/auth/status"))).await), json!(true));
    let domain = api.get("/api/auth/status").header("host", "rustload.example.com");
    assert_eq!(code_required(answer(domain).await), json!(true));

    let code = api.state.auth.setup_code().to_owned();
    assert!(code.len() == 9 && code.as_bytes()[4] == b'-', "{code}");
    let account = |code: Value| {
        outside(api.post("/api/auth/setup", &json!({ "username": "a", "password": "12345678", "code": code })))
    };
    for wrong in [Value::Null, json!(""), json!("AAAA-0000")] {
        let (status, error) = answer(account(wrong)).await;
        assert_eq!((status, &error["code"]), (403, &json!("SETUP_CODE")));
    }
    assert_eq!(answer(account(json!(code.to_lowercase().replace('-', " ")))).await.0, 200);
    assert_eq!(code_required(answer(outside(api.get("/api/auth/status"))).await), json!(false));
    assert_eq!(answer(account(json!(code))).await.1["code"], "ALREADY_SETUP");
}

#[tokio::test]
async fn parallel_logins_do_not_exceed_the_limit() {
    let api = Api::start(|_, _| {}).await;
    api.log_in().await;
    let attempts = (0..30)
        .map(|_| answer(api.post("/api/auth/login", &json!({ "username": "admin", "password": "wrong password" }))));
    let answers = futures_util::future::join_all(attempts).await;
    let count = |status: u16| answers.iter().filter(|(s, _)| *s == status).count();
    assert_eq!((count(401), count(429)), (20, 10));
    // Even the right password waits then.
    let right = json!({ "username": "admin", "password": "correct horse" });
    assert_eq!(answer(api.post("/api/auth/login", &right)).await.0, 429);
}

#[tokio::test]
async fn limits_the_size_of_login_requests() {
    let api = Api::start(|_, _| {}).await;
    let cookie = api.log_in().await;
    let long = "x".repeat(17 * 1024);
    let body = json!({ "username": "a", "password": &long, "current_password": &long, "new_password": &long });
    for (method, path) in
        [(Method::POST, "/api/auth/login"), (Method::POST, "/api/auth/setup"), (Method::PUT, "/api/auth/password")]
    {
        let (status, error) = answer(api.request(method, path).header("cookie", &cookie).json(&body)).await;
        assert_eq!((status, &error["code"]), (413, &json!("PAYLOAD_TOO_LARGE")), "{path}");
    }
}

#[tokio::test]
async fn api_key_reads_plugins_but_does_not_change_them() {
    let api = Api::start(|_, _| {}).await;
    let key = api.api_key();
    assert_eq!(answer(api.get("/api/plugins")).await.0, 401);
    let (status, list) = answer(api.get("/api/plugins").header("x-api-key", &key)).await;
    assert_eq!((status, &list["plugins"][0]["id"]), (200, &json!("jellyfin")));
    for (method, path) in [
        (Method::POST, "/api/plugins"),
        (Method::PUT, "/api/plugins/jellyfin"),
        (Method::DELETE, "/api/plugins/jellyfin"),
        (Method::POST, "/api/plugins/jellyfin/test"),
    ] {
        let body = json!({ "source": "export default { id: 'x', name: 'X' }" });
        let (status, error) = answer(api.request(method.clone(), path).header("x-api-key", &key).json(&body)).await;
        assert_eq!((status, &error["code"]), (403, &json!("SESSION_REQUIRED")), "{method} {path}");
    }
}

#[tokio::test]
async fn plugin_settings_keep_their_secrets() {
    let api = Api::start(|_, _| {}).await;
    let cookie = api.log_in().await;
    let put = async |body: Value| {
        answer(api.request(Method::PUT, "/api/plugins/jellyfin").header("cookie", &cookie).json(&body)).await
    };
    let (status, error) = put(json!({ "enabled": true })).await;
    assert_eq!((status, &error["code"]), (400, &json!("INVALID_SETTING")));
    assert_eq!(put(json!({ "settings": { "url": "nas:8096" } })).await.1["code"], "INVALID_SETTING");
    assert_eq!(put(json!({ "settings": { "nope": "x" } })).await.1["code"], "INVALID_SETTING");

    let (status, plugin) = put(json!({ "settings": { "url": "http://127.0.0.1:1/", "key": "s3cret-key" } })).await;
    assert_eq!((status, &plugin["enabled"], &plugin["settings"][1]["set"]), (200, &json!(false), &json!(true)));
    // The address alone: the key stays.
    let (status, plugin) = put(json!({ "enabled": true, "settings": { "url": "http://127.0.0.1:2/" } })).await;
    assert_eq!((status, &plugin["enabled"]), (200, &json!(true)));
    let settings = &plugin["settings"];
    assert_eq!((&settings[0]["value"], &settings[0]["set"]), (&json!("http://127.0.0.1:2/"), &json!(true)));
    assert_eq!((settings[1].get("value"), &settings[1]["set"]), (None, &json!(true)));
    assert!(!plugin.to_string().contains("s3cret-key"));
    assert_eq!(plugin["capabilities"], json!(["finished", "test"]));

    let test = api.post("/api/plugins/jellyfin/test", &json!({})).header("cookie", &cookie);
    let (status, error) = answer(test).await;
    assert_eq!((status, &error["code"]), (400, &json!("PLUGIN_TEST_FAILED")), "{error}");
    let (_, list) = answer(api.get("/api/plugins").header("cookie", &cookie)).await;
    assert_eq!(list["plugins"][0]["last_error"], error["error"]);

    // A required secret cannot be emptied while the plugin runs.
    assert_eq!(put(json!({ "settings": { "key": "" } })).await.0, 400);
    let (status, plugin) = put(json!({ "enabled": false, "settings": { "key": null } })).await;
    assert_eq!((status, &plugin["settings"][1]["set"]), (200, &json!(false)));
}

#[tokio::test]
async fn installs_updates_and_removes_plugins() {
    let api = Api::start(|_, _| {}).await;
    let cookie = api.log_in().await;
    let source = |id: &str, version: &str| {
        format!("export default {{ id: '{id}', name: 'Mine', version: '{version}', test: () => 'hello' }}")
    };
    let script = source("mine", "2");
    let app = axum::Router::new()
        .route("/mine.js", axum::routing::get(move || async move { script }))
        .route("/page", axum::routing::get(|| async { axum::response::Html("<html></html>") }));
    let server = crate::testing::spawn(app).await;

    let install = async |body: Value| answer(api.post("/api/plugins", &body).header("cookie", &cookie)).await;
    for (body, code) in [
        (json!({ "source": "nonsense" }), "INVALID_PLUGIN"),
        (json!({ "source": source("../x", "1") }), "INVALID_PLUGIN"),
        (json!({ "source": format!("{}//{}", source("big", "1"), "x".repeat(300_000)) }), "INVALID_PLUGIN"),
        (json!({ "source": source("plex", "1") }), "BUILTIN_PLUGIN"),
        (json!({ "url": format!("http://{server}/page") }), "DOWNLOAD_FAILED"),
        (json!({ "url": format!("http://{server}/none") }), "DOWNLOAD_FAILED"),
    ] {
        assert_eq!(install(body).await.1["code"], code);
    }

    let (status, plugin) = install(json!({ "source": source("mine", "1") })).await;
    assert_eq!((status, &plugin["version"], &plugin["enabled"]), (200, &json!("1"), &json!(false)));
    let enabled = api.request(Method::PUT, "/api/plugins/mine").header("cookie", &cookie);
    assert_eq!(answer(enabled.json(&json!({ "enabled": true }))).await.1["enabled"], true);
    let (_, plugin) = install(json!({ "url": format!("http://{server}/mine.js") })).await;
    assert_eq!(
        (&plugin["version"], &plugin["enabled"], &plugin["builtin"]),
        (&json!("2"), &json!(true), &json!(false))
    );

    let test = api.post("/api/plugins/mine/test", &json!({})).header("cookie", &cookie);
    assert_eq!(answer(test).await, (200, json!({ "message": "hello" })));

    let delete = |id: &str| api.request(Method::DELETE, &format!("/api/plugins/{id}")).header("cookie", &cookie);
    // A built-in one only forgets its settings.
    assert_eq!(answer(delete("jellyfin")).await.0, 204);
    let (_, list) = answer(api.get("/api/plugins").header("cookie", &cookie)).await;
    assert!(list["plugins"].as_array().unwrap().iter().any(|plugin| plugin["id"] == "jellyfin"));
    assert_eq!((answer(delete("mine")).await.0, answer(delete("mine")).await.0), (204, 404));
    assert!(!api.dir.path().join("config/plugins/mine.js").exists());
    // Another plugin of that name starts turned off.
    assert_eq!(install(json!({ "source": source("mine", "3") })).await.1["enabled"], false);
}

#[tokio::test]
async fn only_users_see_the_files() {
    let api = Api::start(|_, _| {}).await;
    let key = api.api_key();
    for (method, path) in [
        (Method::GET, "/api/files"),
        (Method::POST, "/api/files/folder"),
        (Method::POST, "/api/files/rename"),
        (Method::POST, "/api/files/move"),
        (Method::POST, "/api/files/delete"),
        (Method::DELETE, "/api/files/moves/1"),
    ] {
        let (status, error) = answer(api.request(method.clone(), path).header("x-api-key", &key)).await;
        assert_eq!((status, &error["code"]), (403, &json!("SESSION_REQUIRED")), "{method} {path}");
    }
    let cookie = api.log_in().await;
    let (status, body) = answer(api.get("/api/files").header("cookie", &cookie)).await;
    assert_eq!((status, &body["roots"][0]["name"], &body["path"]), (200, &json!("Downloads"), &Value::Null));
    let root = body["roots"][0]["path"].as_str().unwrap().to_owned();

    let post = async |path: &str, body: Value| answer(api.post(path, &body).header("cookie", &cookie)).await;
    assert_eq!(post("/api/files/folder", json!({ "path": root, "name": "New" })).await.0, 200);
    let (_, body) = answer(api.get("/api/files").query(&[("path", &root)]).header("cookie", &cookie)).await;
    assert_eq!((&body["entries"][0]["name"], &body["entries"][0]["kind"]), (&json!("New"), &json!("folder")));
    let (status, error) = post("/api/files/delete", json!({ "paths": [root] })).await;
    assert_eq!((status, &error["code"]), (409, &json!("ROOT_FOLDER")));
    let (status, error) = post("/api/files/delete", json!({ "paths": ["/etc"] })).await;
    assert_eq!((status, &error["code"]), (400, &json!("OUTSIDE_FOLDERS")));
}
