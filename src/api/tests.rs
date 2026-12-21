//! The API over HTTP: who may call what, first start, limits. Requests come from 127.0.0.1.

use std::{path::Path, sync::Arc};

use reqwest::{Method, RequestBuilder, StatusCode};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use super::{AppState, bind, serve};
use crate::{config::Config, db, engine::Engine, events::EventBus, logging::LogBuffer, settings::SettingsStore};

struct Api {
    state: AppState,
    http: reqwest::Client,
    stop: CancellationToken,
    dir: tempfile::TempDir,
}

impl Drop for Api {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

impl Api {
    async fn start(configure: impl FnOnce(&mut Config, &Path)) -> Self {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let dir = tempfile::tempdir().unwrap();
        let mut config = Config::for_tests(dir.path());
        config.auth_enabled = true;
        configure(&mut config, dir.path());
        let config = Arc::new(config);
        std::fs::create_dir_all(&config.download_root).unwrap();
        let db = db::open(&config.database_path()).await.unwrap();
        db::categories::seed_defaults(&db).await.unwrap();
        let settings = Arc::new(SettingsStore::load(db.clone()).await.unwrap());
        let stop = CancellationToken::new();
        let engine = Engine::new(db, config.clone(), settings, Arc::new(EventBus::new()), stop.clone()).await.unwrap();
        let listener = bind(config.bind).await.unwrap();
        let state = AppState::new(engine, config, Arc::new(LogBuffer::new()), listener.local_addr().unwrap());
        tokio::spawn(serve(listener, state.clone(), stop.clone()));
        Self { state, http: reqwest::Client::new(), stop, dir }
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.http.request(method, format!("http://{}{path}", self.state.address)).header("x-rustload-request", "1")
    }

    fn get(&self, path: &str) -> RequestBuilder {
        self.request(Method::GET, path)
    }

    fn post(&self, path: &str, body: &Value) -> RequestBuilder {
        self.request(Method::POST, path).json(body)
    }

    fn api_key(&self) -> String {
        self.state.engine.settings.get().integrations.api_key.clone()
    }

    /// Creates the administrator and returns its session cookie.
    async fn log_in(&self) -> String {
        let account = json!({ "username": "admin", "password": "correct horse" });
        let response = self.post("/api/auth/setup", &account).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        response.headers()["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_owned()
    }
}

async fn answer(request: RequestBuilder) -> (u16, Value) {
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
