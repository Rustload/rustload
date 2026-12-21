//! Deepbrid — <https://www.deepbrid.com/api-docs>
//!
//! The torrents of the API are not used: it gives neither the names nor the sizes of their files.

use std::sync::OnceLock;

use async_trait::async_trait;
use chrono::NaiveDate;
use regex::Regex;
use reqwest::RequestBuilder;
use serde_json::Value;

use super::{
    AccountStatus, AuthKind, DebridError, DebridService, HostMatcher, ProviderInfo, ProviderKind, Unlocked, api_key,
    lenient_i64, unreadable,
};
use crate::{fetch::read_json, util::now};

pub const ID: &str = "deepbrid";
const API: &str = "https://www.deepbrid.com/api/v1";

pub const INFO: ProviderInfo = ProviderInfo {
    id: ID,
    name: "Deepbrid",
    website: "https://www.deepbrid.com",
    api_key_url: "https://www.deepbrid.com/devices",
    device_auth: false,
    magnets: false,
    kind: ProviderKind::Debrid,
    auth: AuthKind::ApiKey,
};

pub struct Deepbrid {
    http: reqwest::Client,
    api: String,
    api_key: String,
}

impl Deepbrid {
    pub fn from_credentials(raw: &str, http: reqwest::Client) -> Result<Self, DebridError> {
        Ok(Self { http, api: API.into(), api_key: api_key::decode(raw)? })
    }

    async fn send(&self, request: RequestBuilder) -> Result<Value, DebridError> {
        let response = request.bearer_auth(&self.api_key).send().await?;
        let status = response.status();
        match read_json(response).await {
            Ok(body) => check(status.as_u16(), body),
            Err(_) => Err(unreadable("Deepbrid", status)),
        }
    }
}

/// Errors are `{ "error": <code>, "message": "..." }`: the HTTP status, or a small number with
/// status 200, of which only 2 (not premium) is documented.
fn check(status: u16, body: Value) -> Result<Value, DebridError> {
    let code = lenient_i64(&body["error"]).unwrap_or(if status < 400 { 0 } else { i64::from(status) });
    if code == 0 {
        return Ok(body);
    }
    let message = body["message"].as_str().map(plain_text).filter(|text| !text.is_empty());
    let message = message.unwrap_or_else(|| format!("Deepbrid error {code}"));
    Err(match code {
        401 => DebridError::Auth(message),
        // 403: account locked, or feature reserved to premium accounts.
        2 | 403 => DebridError::Quota(message),
        429 | 500..=599 => DebridError::Temporary(message),
        _ => DebridError::Other(message),
    })
}

/// Some messages hold HTML links.
fn plain_text(message: &str) -> String {
    static TAG: OnceLock<Regex> = OnceLock::new();
    TAG.get_or_init(|| Regex::new("<[^>]*>").expect("valid regex")).replace_all(message, "").trim().to_owned()
}

/// Documented as `[{ "mega.nz": "up" }, ...]`, sent as `["mega", ...]`.
fn host_matcher(hosts: &Value) -> HostMatcher {
    let mut matcher = HostMatcher::default();
    let mut add = |host: &str| {
        if host.contains('.') {
            matcher.add_domain(host);
        } else if !host.is_empty() {
            matcher.add_pattern(&format!(r"^https?://([\w-]+\.)*{}(\.[a-z]+){{1,2}}/", regex::escape(host)));
        }
    };
    for host in hosts.as_array().into_iter().flatten() {
        match host {
            Value::String(name) => add(name),
            Value::Object(domains) => domains.keys().for_each(|domain| add(domain)),
            _ => {}
        }
    }
    matcher
}

/// `expiration` is the last day of the subscription (`YYYY-MM-DD`).
fn account_status(user: &Value, now: i64) -> AccountStatus {
    let premium = user["type"] == "premium";
    let end = user["expiration"]
        .as_str()
        .and_then(|date| NaiveDate::parse_from_str(date.get(..10)?, "%Y-%m-%d").ok())
        .and_then(|date| date.and_hms_opt(23, 59, 59))
        .map(|end| end.and_utc().timestamp());
    AccountStatus {
        username: user["username"].as_str().map(str::to_owned),
        premium,
        premium_until: end.filter(|end| premium && *end > now),
        traffic_left: None,
    }
}

#[async_trait]
impl DebridService for Deepbrid {
    fn info(&self) -> ProviderInfo {
        INFO
    }

    async fn account_status(&self) -> Result<AccountStatus, DebridError> {
        let user = self.send(self.http.get(format!("{}/user", self.api))).await?;
        Ok(account_status(&user, now()))
    }

    async fn supported_hosts(&self) -> Result<HostMatcher, DebridError> {
        Ok(host_matcher(&self.send(self.http.get(format!("{}/hosts", self.api))).await?))
    }

    async fn unlock(&self, link: &str, password: Option<&str>) -> Result<Unlocked, DebridError> {
        let mut form = vec![("link", link)];
        if let Some(password) = password {
            form.push(("pass", password));
        }
        let data = self.send(self.http.post(format!("{}/generate/link", self.api)).form(&form)).await?;
        let url =
            data["link"].as_str().ok_or_else(|| DebridError::Other("Deepbrid returned no download link".into()))?;
        // `size` is rounded for display ("1.50 GB"): the download tells the real one.
        Ok(Unlocked {
            url: url.to_owned(),
            filename: data["filename"].as_str().map(str::to_owned),
            size: None,
            hash: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use axum::{
        Form, Json, Router,
        http::{HeaderMap, StatusCode},
        response::{IntoResponse, Response},
        routing::{get, post},
    };
    use serde_json::json;

    use super::*;
    use crate::testing;

    fn authenticated(headers: &HeaderMap, answer: Value) -> Response {
        if headers["authorization"] == "Bearer key" {
            return Json(answer).into_response();
        }
        let message = "Authentication required. Use apikey parameter or Authorization: Bearer header.";
        (StatusCode::UNAUTHORIZED, Json(json!({ "error": 401, "message": message }))).into_response()
    }

    /// The answers of the documentation.
    async fn deepbrid(key: &str) -> Deepbrid {
        let user = |headers: HeaderMap| async move {
            authenticated(
                &headers,
                json!({ "username": "john", "email": "j@example.com", "type": "premium", "fidelity_points": 0,
                        "expiration": "2099-06-15", "maxDownloads": 5, "maxConnections": 1 }),
            )
        };
        let link = |headers: HeaderMap, Form(form): Form<HashMap<String, String>>| async move {
            authenticated(
                &headers,
                json!({ "error": 0, "message": "OK", "original_link": form["link"], "hoster": "mega",
                        "filename": "my_file.zip", "link": "https://premium-dl.deepbrid.com/d/x", "size": "1.50 GB" }),
            )
        };
        let app = Router::new()
            .route("/user", get(user))
            .route("/generate/link", post(link))
            .route("/hosts", get(|| async { Json(json!(["1fichier", "mega"])) }));
        let raw = api_key::encode(key);
        Deepbrid { api: testing::serve(app).await, ..Deepbrid::from_credentials(&raw, testing::client()).unwrap() }
    }

    #[tokio::test]
    async fn reads_accounts_and_unlocks() {
        let service = deepbrid("key").await;
        let status = service.account_status().await.unwrap();
        assert_eq!(status.username.as_deref(), Some("john"));
        assert!(status.premium);
        assert_eq!(status.premium_until, Some(4_085_251_199));
        let unlocked = service.unlock("https://mega.nz/file/abc123", None).await.unwrap();
        assert_eq!(unlocked.url, "https://premium-dl.deepbrid.com/d/x");
        assert_eq!(unlocked.filename.as_deref(), Some("my_file.zip"));
        assert!(service.supported_hosts().await.unwrap().matches("https://1fichier.com/?abc"));
        assert!(matches!(deepbrid("bad").await.account_status().await, Err(DebridError::Auth(_))));
    }

    #[test]
    fn reads_both_host_lists() {
        for hosts in
            [json!([{ "mega.nz": "up" }, { "1fichier.com": "down (2026-03-01)" }]), json!(["mega", "1fichier"])]
        {
            let matcher = host_matcher(&hosts);
            assert!(matcher.matches("https://mega.nz/file/abc#key"));
            assert!(matcher.matches("https://www.1fichier.com/?abc"));
            assert!(!matcher.matches("https://omega.nz/file/abc"));
            assert!(!matcher.matches("https://example.com/mega.nz/"));
        }
    }

    #[test]
    fn maps_errors() {
        let error = |status, body| check(status, body).unwrap_err();
        assert!(matches!(error(200, json!({ "error": 2, "message": "Premium only" })), DebridError::Quota(_)));
        assert!(matches!(
            error(503, json!({ "error": 503, "message": "Under maintenance" })),
            DebridError::Temporary(_)
        ));
        assert!(matches!(error(403, json!({ "message": "Locked" })), DebridError::Quota(_)));
        let html = json!({ "error": 16, "message": "Wrong captcha, <u><a href=\"../signup\">upgrade</a></u> now" });
        assert!(matches!(error(200, html), DebridError::Other(m) if m == "Wrong captcha, upgrade now"));
    }
}
