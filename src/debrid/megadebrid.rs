//! Mega-Debrid — <https://www.mega-debrid.eu/index.php?page=api>
//!
//! Accounts log in with their user name and password. A login makes the token of the previous one
//! obsolete, so the token is kept with the credentials and calls are made one at a time; four
//! failed logins get the IP address banned for some minutes. The API also takes torrents, but does
//! not document how to list the files of a finished one.

use async_trait::async_trait;
use md5::{Digest, Md5};
use serde_json::Value;
use tokio::sync::Mutex;

use super::{
    AccountStatus, AuthKind, DebridError, DebridService, HostMatcher, ProviderInfo, ProviderKind, Unlocked,
    lenient_i64,
    session::{CallError, Session},
    unreadable,
};
use crate::{fetch::read_json, util::now};

pub const ID: &str = "megadebrid";
const API: &str = "https://www.mega-debrid.eu/api.php";

pub const INFO: ProviderInfo = ProviderInfo {
    id: ID,
    name: "Mega-Debrid",
    website: "https://www.mega-debrid.eu",
    api_key_url: "https://www.mega-debrid.eu/index.php?page=profil",
    device_auth: false,
    magnets: false,
    kind: ProviderKind::Debrid,
    auth: AuthKind::Credentials,
};

pub struct MegaDebrid {
    http: reqwest::Client,
    api: String,
    session: Session,
    /// Held during a call: a login would cancel the token another call is using.
    turn: Mutex<()>,
}

impl MegaDebrid {
    pub fn from_credentials(raw: &str, http: reqwest::Client) -> Result<Self, DebridError> {
        Ok(Self { http, api: API.into(), session: Session::from_credentials(raw)?, turn: Mutex::new(()) })
    }

    /// Logs in: `{ "response_code": "ok", "token": ..., "vip_end": ..., "email": ... }`.
    async fn connect(&self) -> Result<Value, DebridError> {
        let (login, password) = self.session.login();
        let query = [("action", "connectUser"), ("login", login.as_str()), ("password", password.as_str())];
        Ok(answer(self.http.get(&self.api).query(&query).send().await?).await?)
    }

    async fn login(&self) -> Result<String, DebridError> {
        token(&self.connect().await?)
    }

    async fn get_link(&self, token: &str, form: &[(&str, &str)]) -> Result<Value, CallError> {
        let request = self.http.post(&self.api).query(&[("action", "getLink"), ("token", token)]).form(form);
        answer(request.send().await?).await
    }
}

fn token(data: &Value) -> Result<String, DebridError> {
    data["token"].as_str().map(str::to_owned).ok_or_else(|| DebridError::Other("Mega-Debrid returned no token".into()))
}

/// Unwraps `{ "response_code": "ok", ... }`, or `{ "response_code": "<ERROR>", "response_text": "..." }`.
async fn answer(response: reqwest::Response) -> Result<Value, CallError> {
    let status = response.status();
    match read_json::<Value>(response).await {
        Ok(body) if body["response_code"].is_string() => check(body),
        _ => Err(CallError::Failed(unreadable("Mega-Debrid", status))),
    }
}

/// The error codes are not documented: only the ones seen are told apart.
fn check(body: Value) -> Result<Value, CallError> {
    let code = body["response_code"].as_str().unwrap_or_default();
    let message = body["response_text"].as_str().filter(|text| !text.is_empty()).unwrap_or(code).to_owned();
    match code {
        "ok" => Ok(body),
        "TOKEN_ERROR" => Err(CallError::Expired),
        "UNKNOWN_USER" => Err(CallError::Failed(DebridError::Auth(message))),
        _ => Err(CallError::Failed(DebridError::Other(message))),
    }
}

/// `vip_end` is the end of the premium access, past or 0 for free accounts.
fn account_status(data: &Value, username: String, now: i64) -> AccountStatus {
    let premium_until = lenient_i64(&data["vip_end"]).filter(|end| *end > now);
    AccountStatus { username: Some(username), premium: premium_until.is_some(), premium_until, traffic_left: None }
}

fn host_matcher(data: &Value) -> HostMatcher {
    let mut matcher = HostMatcher::default();
    for host in data["hosters"].as_array().into_iter().flatten() {
        for domain in host["domains"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            matcher.add_domain(domain);
        }
    }
    matcher
}

#[async_trait]
impl DebridService for MegaDebrid {
    fn info(&self) -> ProviderInfo {
        INFO
    }

    async fn account_status(&self) -> Result<AccountStatus, DebridError> {
        // Only a login tells when the premium access ends.
        let _turn = self.turn.lock().await;
        let data = self.connect().await?;
        self.session.renew(token(&data)?);
        Ok(account_status(&data, self.session.username(), now()))
    }

    async fn supported_hosts(&self) -> Result<HostMatcher, DebridError> {
        let data = answer(self.http.get(&self.api).query(&[("action", "getHostersList")]).send().await?).await?;
        Ok(host_matcher(&data))
    }

    async fn unlock(&self, link: &str, password: Option<&str>) -> Result<Unlocked, DebridError> {
        let password = password.map(|password| hex::encode(Md5::digest(password.as_bytes())));
        let mut form = vec![("link", link)];
        if let Some(password) = &password {
            form.push(("password", password));
        }
        let form = &form;
        let _turn = self.turn.lock().await;
        let data = self.session.call(|| self.login(), |token| async move { self.get_link(&token, form).await }).await?;
        let url = data["debridLink"]
            .as_str()
            .ok_or_else(|| DebridError::Other("Mega-Debrid returned no download link".into()))?;
        Ok(Unlocked {
            url: url.to_owned(),
            filename: data["filename"].as_str().filter(|name| !name.is_empty()).map(str::to_owned),
            size: None,
            hash: None,
        })
    }

    fn take_updated_credentials(&self) -> Option<String> {
        self.session.take_updated()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        sync::{
            Arc,
            atomic::{AtomicU32, Ordering},
        },
    };

    use axum::{Form, Json, Router, extract::Query, routing::get};
    use serde_json::json;

    use super::*;
    use crate::{debrid::session, testing};

    type Params = HashMap<String, String>;

    /// Follows the documentation; the errors are the ones the service answers.
    async fn megadebrid(password: &str) -> MegaDebrid {
        let logins = Arc::new(AtomicU32::new(0));
        let current = logins.clone();
        let user = move |Query(query): Query<Params>| async move {
            Json(match query["action"].as_str() {
                "getHostersList" => json!({ "response_code": "ok", "response_text": "", "hosters": [
                    { "name": "1fichier", "url": "1fichier", "domains": ["1fichier.com", "alterupload.com"], "status": "down",
                      "regexps": ["#http[s]*?://[www\\.]*?1fichier\\.com/(.*?)$#msi"], "type": "hoster" }
                ]}),
                "connectUser" if query["password"] == "p&ss" => {
                    let token = format!("token{}", logins.fetch_add(1, Ordering::Relaxed) + 1);
                    json!({ "response_code": "ok", "response_text": "User logged", "token": token,
                            "vip_end": "4102444800", "email": "me@example.com" })
                }
                _ => {
                    json!({ "response_code": "UNKNOWN_USER", "response_text": "User and password doesn't match", "retry": "1" })
                }
            })
        };
        let link = move |Query(query): Query<Params>, Form(form): Form<Params>| async move {
            if query["token"] != format!("token{}", current.load(Ordering::Relaxed)) {
                return Json(json!({ "response_code": "TOKEN_ERROR", "response_text": "Token error, please log-in" }));
            }
            assert_eq!(form["password"], "5ebe2294ecd0e0f08eab7690d2a6ee69");
            Json(json!({ "response_code": "ok", "debridLink": "https://dl.example/x", "filename": "x.zip" }))
        };
        let base = testing::serve(Router::new().route("/api.php", get(user).post(link))).await;
        let raw = session::credentials("me", password);
        let service = MegaDebrid::from_credentials(&raw, testing::client()).unwrap();
        MegaDebrid { api: format!("{base}/api.php"), ..service }
    }

    #[tokio::test]
    async fn unlocks_and_logs_in_again_when_the_token_is_obsolete() {
        let service = megadebrid("p&ss").await;
        let unlock = async || service.unlock("https://1fichier.com/?abc12345", Some("secret")).await;
        let unlocked = unlock().await.unwrap();
        assert_eq!((unlocked.url.as_str(), unlocked.filename.as_deref()), ("https://dl.example/x", Some("x.zip")));
        assert!(service.take_updated_credentials().unwrap().contains("token1"));

        let status = service.account_status().await.unwrap();
        assert_eq!((status.premium, status.premium_until), (true, Some(4_102_444_800)));
        assert!(service.take_updated_credentials().unwrap().contains("token2"));
        // Another login elsewhere cancels the token.
        service.connect().await.unwrap();
        unlock().await.unwrap();
        assert!(service.take_updated_credentials().unwrap().contains("token4"));

        let hosts = service.supported_hosts().await.unwrap();
        assert!(hosts.matches("https://alterupload.com/?abc12345"));
        assert!(!hosts.matches("https://example.com/"));
    }

    #[tokio::test]
    async fn reports_refused_logins() {
        let service = megadebrid("wrong").await;
        let error = service.account_status().await.unwrap_err();
        assert!(matches!(error, DebridError::Auth(m) if m == "User and password doesn't match"));
        assert!(service.take_updated_credentials().is_none());
    }

    #[test]
    fn reads_free_accounts() {
        assert!(!account_status(&json!({ "vip_end": "1600000000" }), "me".into(), 1_700_000_000).premium);
        assert!(!account_status(&json!({ "vip_end": 0 }), "me".into(), 1_700_000_000).premium);
        assert!(matches!(
            check(json!({ "response_code": "NEW_ERROR", "response_text": "" })),
            Err(CallError::Failed(DebridError::Other(m))) if m == "NEW_ERROR"
        ));
    }
}
