//! High-Way — <https://high-way.me/threads/highway-api.201/>
//!
//! Accounts log in with their user name and password; the session is a cookie, kept with the
//! credentials and renewed when it expires. Files of some hosts are first fetched by High-Way,
//! which tells the progress at the `cache` address of the answer.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::{
    RequestBuilder,
    header::{COOKIE, HeaderMap, SET_COOKIE},
};
use serde_json::Value;

use super::{
    AccountStatus, AuthKind, DebridError, DebridService, HostMatcher, ProviderInfo, ProviderKind, Unlocked,
    lenient_i64, poll_until,
    session::{CallError, Session},
    unreadable,
};
use crate::{
    checksum::{FileHash, HashAlgo},
    fetch::read_json,
    util::now,
};

pub const ID: &str = "highway";
const SITE: &str = "https://high-way.me";
const CACHE_INTERVAL: Duration = Duration::from_secs(5);
const CACHE_TIMEOUT: Duration = Duration::from_secs(30 * 60);

pub const INFO: ProviderInfo = ProviderInfo {
    id: ID,
    name: "High-Way",
    website: "https://high-way.me",
    api_key_url: "https://high-way.me",
    device_auth: false,
    magnets: false,
    kind: ProviderKind::Debrid,
    auth: AuthKind::Credentials,
};

pub struct HighWay {
    http: reqwest::Client,
    site: String,
    session: Session,
}

impl HighWay {
    pub fn from_credentials(raw: &str, http: reqwest::Client) -> Result<Self, DebridError> {
        Ok(Self { http, site: SITE.into(), session: Session::from_credentials(raw)? })
    }

    /// Returns the cookies of the session.
    async fn login(&self) -> Result<String, DebridError> {
        let (user, pass) = self.session.login();
        let form = [("user", user.as_str()), ("pass", pass.as_str())];
        let response = self.http.post(format!("{}/apiV2.php?login", self.site)).form(&form).send().await?;
        let cookies = session_cookies(response.headers());
        answer(response).await?;
        if cookies.is_empty() {
            return Err(DebridError::Other("High-Way returned no session".into()));
        }
        Ok(cookies)
    }

    async fn call(&self, request: impl Fn() -> RequestBuilder) -> Result<Value, DebridError> {
        let send = |cookies: String| {
            let request = request().header(COOKIE, cookies);
            async move { answer(request.send().await?).await }
        };
        self.session.call(|| self.login(), send).await
    }

    /// Waits until High-Way has the whole file.
    async fn wait_for_cache(&self, status_url: &str) -> Result<(), DebridError> {
        poll_until(CACHE_INTERVAL, CACHE_TIMEOUT, || async {
            let response = self.http.get(status_url).send().await?;
            let status = response.status();
            if !status.is_success() {
                return Err(unreadable("High-Way", status));
            }
            Ok(is_ready(&read_json(response).await?).then_some(()))
        })
        .await
    }
}

/// `Cookie` header made of the cookies an answer sets. A login may replace the one it was given
/// first: the last value of each counts.
fn session_cookies(headers: &HeaderMap) -> String {
    let mut cookies: Vec<(&str, &str)> = Vec::new();
    for cookie in headers.get_all(SET_COOKIE) {
        let pair = cookie.to_str().ok().and_then(|cookie| cookie.split(';').next()?.trim().split_once('='));
        let Some((name, value)) = pair else { continue };
        cookies.retain(|(known, _)| *known != name);
        cookies.push((name, value));
    }
    cookies.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>().join("; ")
}

/// `s`: finished, `i`: downloaded straight from the host, no status: no cache for this host.
fn is_ready(answer: &Value) -> bool {
    matches!(answer["cacheStatus"].as_str(), None | Some("" | "s" | "i"))
}

/// Unwraps `{ "code": 0, ... }`, or `{ "code": <n>, "error": "..." }`.
async fn answer(response: reqwest::Response) -> Result<Value, CallError> {
    let status = response.status();
    match read_json::<Value>(response).await {
        Ok(body) if body.is_object() => check(body),
        _ => Err(CallError::Failed(unreadable("High-Way", status))),
    }
}

fn check(body: Value) -> Result<Value, CallError> {
    let code = lenient_i64(&body["code"]).unwrap_or(0);
    let error = body["error"].as_str().unwrap_or_default();
    if code == 0 && error.is_empty() {
        return Ok(body);
    }
    let detail = body["msg"].as_str().filter(|text| !text.is_empty()).unwrap_or(error);
    let message = if detail.is_empty() { format!("High-Way error {code}") } else { detail.to_owned() };
    Err(CallError::Failed(match (code, error) {
        (2, _) | (0, "NotLoggedIn") => return Err(CallError::Expired),
        (1, _) | (0, "UserOrPassInvalid") => DebridError::Auth(message),
        // Traffic of the account or of the host used up, subscription ended.
        (3 | 5 | 14 | 15, _) => DebridError::Quota(message),
        // Too many downloads, temporary error, maintenance of the host or of High-Way.
        (4 | 8 | 11 | 12, _) | (0, "ServerFailure") => DebridError::Temporary(message),
        (9, _) => DebridError::LinkDown(message),
        // Invalid link, unsupported host.
        (6 | 10, _) => DebridError::Unsupported,
        _ => DebridError::Other(message),
    }))
}

/// `name` is the main domain of the host, `linkwildcards` lists patterns of its links:
/// `*://uploaded.net/file/*|*://ul.to/*`.
fn host_matcher(data: &Value) -> HostMatcher {
    let mut matcher = HostMatcher::default();
    for host in data["hoster"].as_array().into_iter().flatten() {
        let wildcards = host["linkwildcards"].as_str().unwrap_or_default().split('|');
        let domains = wildcards
            .filter_map(|wildcard| wildcard.split_once("://")?.1.split('/').next())
            .map(|domain| domain.trim_start_matches(['*', '.']))
            .chain(host["name"].as_str());
        domains.filter(|domain| domain.contains('.') && !domain.contains('*')).for_each(|d| matcher.add_domain(d));
    }
    matcher
}

/// The `premium_*` fields are null or 0 for free accounts.
fn account_status(data: &Value, username: String, now: i64) -> AccountStatus {
    let user = &data["user"];
    let premium = user["premium"] == true || lenient_i64(&user["premium"]) == Some(1);
    AccountStatus {
        username: Some(username),
        premium,
        premium_until: lenient_i64(&user["premium_bis"]).filter(|end| premium && *end > now),
        traffic_left: lenient_i64(&user["premium_traffic"]).filter(|_| premium),
    }
}

/// `MD5:<hex>`.
fn file_hash(data: &Value) -> Option<FileHash> {
    let (algo, hash) = data["hash"].as_str()?.split_once(':')?;
    FileHash::new(algo.to_ascii_lowercase().parse::<HashAlgo>().ok()?, hash)
}

#[async_trait]
impl DebridService for HighWay {
    fn info(&self) -> ProviderInfo {
        INFO
    }

    async fn account_status(&self) -> Result<AccountStatus, DebridError> {
        let data = self.call(|| self.http.get(format!("{}/apiV2.php?user", self.site))).await?;
        Ok(account_status(&data, self.session.username(), now()))
    }

    async fn supported_hosts(&self) -> Result<HostMatcher, DebridError> {
        Ok(host_matcher(&self.call(|| self.http.get(format!("{}/apiV2.php?hoster", self.site))).await?))
    }

    async fn unlock(&self, link: &str, password: Option<&str>) -> Result<Unlocked, DebridError> {
        let mut query = vec![("link", link)];
        if let Some(password) = password {
            query.push(("pass", password));
        }
        let data = self.call(|| self.http.get(format!("{}/load.php?json", self.site)).query(&query)).await?;
        let url = data["download"]
            .as_str()
            .filter(|url| !url.is_empty())
            .ok_or_else(|| DebridError::Other("High-Way returned no download link".into()))?;
        if !is_ready(&data)
            && let Some(status_url) = data["cache"].as_str()
        {
            self.wait_for_cache(status_url).await?;
        }
        Ok(Unlocked {
            url: url.to_owned(),
            filename: data["name"].as_str().filter(|name| !name.is_empty()).map(str::to_owned),
            size: lenient_i64(&data["size"]).and_then(|size| u64::try_from(size).ok()).filter(|size| *size > 0),
            hash: file_hash(&data),
        })
    }

    fn take_updated_credentials(&self) -> Option<String> {
        self.session.take_updated()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use axum::{
        Form, Json, Router,
        extract::{Query, State},
        response::{IntoResponse, Response},
        routing::get,
    };
    use serde_json::json;

    use super::*;
    use crate::{debrid::session, testing};

    type Params = HashMap<String, String>;

    async fn login(Form(form): Form<Params>) -> Response {
        if form["pass"] != "p&ss" {
            let error = "Username oder Passwort ungültig";
            return Json(json!({ "code": 1, "error": error, "loggedin": false })).into_response();
        }
        let cookie = [("set-cookie", "PHPSESSID=abc; path=/; secure; HttpOnly")];
        (cookie, Json(json!({ "code": 0, "loggedin": true }))).into_response()
    }

    /// The examples of the documentation.
    async fn user(Query(query): Query<Params>, headers: HeaderMap) -> Json<Value> {
        Json(if headers["cookie"] != "PHPSESSID=abc" {
            json!({ "code": 2, "error": "Nicht eingeloggt", "loggedin": false })
        } else if query.contains_key("user") {
            json!({ "code": 0, "loggedin": true, "premium": true, "user": {
                "id": "2", "premium_traffic": 892183021483u64, "premium_max": 900000000000u64, "premium_bis": 4102444800u64,
                "type": "Premium", "premium": true
            }})
        } else {
            json!({ "code": 0, "loggedin": true, "hoster": [
                { "name": "beta", "active": 1, "linkwildcards": "" },
                { "name": "1fichier.com", "active": 0, "linkwildcards": "" },
                { "name": "uploaded.net", "active": "1", "linkwildcards": "*://uploaded.net/file/*|*://*.ul.to/*" }
            ]})
        })
    }

    async fn load(State(cache): State<String>, Query(query): Query<Params>) -> Json<Value> {
        assert!(query.contains_key("json"));
        if query["link"].contains("gone") {
            let error = "Die angegebene Datei wurde nicht gefunden.";
            return Json(json!({ "code": 9, "error": error, "retry_in_seconds": 36000 }));
        }
        Json(json!({
            "code": "0", "id": "rp4t", "size": "73964572", "sizeCa": "73966551", "name": "ubuntu.rar",
            "link": query["link"], "download": "https://srv15.dwld.link/dl2/rp4t/",
            "hash": "MD5:e59fa3fcac6abd954c42562dbd83d421", "cache": cache, "cacheStatus": "d", "loggerID": "0"
        }))
    }

    async fn highway(password: &str) -> HighWay {
        let ready =
            json!({ "status": "success", "cacheStatus": "s", "retry_in_seconds": 0, "percentage_Complete": 100 });
        let cache = testing::serve(Router::new().route("/", get(|| async { Json(ready) }))).await;
        let app =
            Router::new().route("/apiV2.php", get(user).post(login)).route("/load.php", get(load)).with_state(cache);
        let raw = session::credentials("me", password);
        HighWay { site: testing::serve(app).await, ..HighWay::from_credentials(&raw, testing::client()).unwrap() }
    }

    #[tokio::test]
    async fn logs_in_and_unlocks() {
        let service = highway("p&ss").await;
        let status = service.account_status().await.unwrap();
        assert_eq!((status.premium, status.premium_until), (true, Some(4_102_444_800)));
        assert_eq!(status.traffic_left, Some(892_183_021_483));
        assert!(service.take_updated_credentials().unwrap().contains("PHPSESSID=abc"));

        let hosts = service.supported_hosts().await.unwrap();
        assert!(hosts.matches("https://1fichier.com/?abc"));
        assert!(hosts.matches("http://ul.to/abc"));
        assert!(!hosts.matches("https://beta/"));

        let unlocked = service.unlock("https://rapidgator.net/file/b9c2", None).await.unwrap();
        assert_eq!(unlocked.url, "https://srv15.dwld.link/dl2/rp4t/");
        assert_eq!((unlocked.filename.as_deref(), unlocked.size), (Some("ubuntu.rar"), Some(73_964_572)));
        assert_eq!(unlocked.hash.unwrap().to_string(), "md5:e59fa3fcac6abd954c42562dbd83d421");
        assert!(matches!(service.unlock("https://a.com/gone", None).await, Err(DebridError::LinkDown(_))));

        assert!(matches!(highway("wrong").await.account_status().await, Err(DebridError::Auth(_))));
    }

    #[test]
    fn maps_documented_errors() {
        let error = |body: Value| match check(body) {
            Err(CallError::Failed(error)) => error,
            Err(CallError::Expired) => panic!("unexpected session error"),
            Ok(_) => panic!("unexpected success"),
        };
        assert!(matches!(check(json!({ "code": "2", "error": "Login" })), Err(CallError::Expired)));
        assert!(matches!(check(json!({ "error": "NotLoggedIn", "loggedin": false })), Err(CallError::Expired)));
        assert!(matches!(error(json!({ "error": "UserOrPassInvalid" })), DebridError::Auth(_)));
        assert!(matches!(error(json!({ "code": 14, "error": "Limit" })), DebridError::Quota(m) if m == "Limit"));
        assert!(matches!(error(json!({ "code": "10", "error": "x" })), DebridError::Unsupported));
        let failure = json!({ "error": "ServerFailure", "msg": "Datenbank nicht erreichbar" });
        assert!(matches!(error(failure), DebridError::Temporary(m) if m == "Datenbank nicht erreichbar"));
        assert!(!is_ready(&json!({ "cacheStatus": "qn" })));
        assert!(is_ready(&json!({})));
    }

    #[test]
    fn keeps_the_last_value_of_each_cookie() {
        let set = ["PHPSESSID=old; path=/", "xf_user=1; secure", "PHPSESSID=new; path=/"];
        let headers = set.iter().map(|cookie| (SET_COOKIE, cookie.parse().unwrap())).collect();
        assert_eq!(session_cookies(&headers), "xf_user=1; PHPSESSID=new");
    }

    #[test]
    fn reads_free_accounts() {
        let free = json!({ "user": { "premium_traffic": null, "premium_bis": 0, "premium": 0 } });
        let status = account_status(&free, "me".into(), 1_700_000_000);
        assert!(!status.premium);
        assert_eq!((status.premium_until, status.traffic_left), (None, None));
    }
}
