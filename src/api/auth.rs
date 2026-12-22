//! Login, sessions and the authentication middleware.
//!
//! Sessions are random tokens kept in an HttpOnly cookie; only their SHA-256 is stored. Tools can
//! authenticate with the `X-Api-Key` header instead.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use axum::{
    Extension, Json,
    extract::{Query, Request, State},
    http::{HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::Semaphore;

use super::{AppState, client::Client};
use crate::{
    db,
    error::{ApiError, ApiResult},
    util::{constant_time_eq, log_name, now, random_token, sha256_hex},
};

const COOKIE: &str = "rustload_session";
const REMEMBER_TTL: i64 = 30 * 24 * 3600;
const SESSION_TTL: i64 = 24 * 3600;
const MIN_PASSWORD_LEN: usize = 8;
/// Failed logins allowed per client address and window before answering 429.
const MAX_FAILURES: u32 = 20;
const FAILURE_WINDOW: Duration = Duration::from_secs(15 * 60);
/// Slows down guessing without blocking legitimate users for long.
pub(super) const FAILURE_DELAY: Duration = Duration::from_secs(1);

/// Each Argon2 run takes 19 MiB and a CPU core: more of them wait for their turn.
static HASHING: Semaphore = Semaphore::const_new(2);
/// Hash of a password nobody has, with the parameters of [`hash_password`]: checked for unknown
/// users, so that the answer takes the same time whether the name exists or not.
const UNKNOWN_USER_HASH: &str =
    "$argon2id$v=19$m=19456,t=2,p=1$gnyBRdQpslbHUQjPPggr+g$3KvPv8xDTeSye+agmlGRnQs88jHb/t4lln9JuIy52Pg";

/// How long the desktop app's login addresses stay valid.
const HANDOFF_TTL: Duration = Duration::from_secs(60);

/// Attempts per client address since the start of their window, cleared by a success.
#[derive(Default)]
pub struct Attempts(Mutex<HashMap<IpAddr, (u32, Instant)>>);

pub struct AuthState {
    logins: Attempts,
    /// Of Sonarr and the like, apart: an outdated key they keep trying must not lock the user out.
    pub(super) apps: Attempts,
    /// Asked to create the first account from outside the local network.
    setup_code: String,
    /// SHA-256 of the single-use codes issued to the desktop app, with their creation time.
    handoffs: Mutex<Vec<(String, Instant)>>,
}

impl Default for AuthState {
    fn default() -> Self {
        Self {
            logins: Attempts::default(),
            apps: Attempts::default(),
            setup_code: new_setup_code(),
            handoffs: Mutex::default(),
        }
    }
}

impl AuthState {
    /// The code `POST /api/auth/setup` asks for, new at every start.
    pub fn setup_code(&self) -> &str {
        &self.setup_code
    }

    /// Whether `code` is the setup code, however it was typed (case, dash, spaces).
    fn is_setup_code(&self, code: &str) -> bool {
        let plain = |code: &str| -> String {
            code.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect()
        };
        constant_time_eq(plain(code).as_bytes(), plain(&self.setup_code).as_bytes())
    }

    /// A new single-use code for `/api/auth/handoff`.
    pub fn issue_handoff(&self) -> String {
        let code = random_token();
        let mut handoffs = self.handoffs.lock().expect("poisoned");
        handoffs.retain(|(_, issued)| issued.elapsed() < HANDOFF_TTL);
        handoffs.push((sha256_hex(&code), Instant::now()));
        code
    }

    /// Whether `code` was issued and not used yet; it cannot be used again.
    fn take_handoff(&self, code: &str) -> bool {
        let hash = sha256_hex(code);
        let mut handoffs = self.handoffs.lock().expect("poisoned");
        handoffs.retain(|(_, issued)| issued.elapsed() < HANDOFF_TTL);
        let before = handoffs.len();
        handoffs.retain(|(issued, _)| !constant_time_eq(issued.as_bytes(), hash.as_bytes()));
        handoffs.len() < before
    }
}

impl Attempts {
    /// Counts an attempt of `ip` before it is checked: requests sent in parallel would otherwise
    /// all pass while none has failed yet. A success clears the count (see [`Self::clear`]).
    pub(super) fn reserve(&self, ip: IpAddr) -> ApiResult<()> {
        let mut failures = self.0.lock().expect("poisoned");
        if failures.len() > 1024 {
            failures.retain(|_, (_, since)| since.elapsed() < FAILURE_WINDOW);
        }
        let entry = failures.entry(ip).or_insert((0, Instant::now()));
        if entry.1.elapsed() >= FAILURE_WINDOW {
            *entry = (0, Instant::now());
        }
        if entry.0 >= MAX_FAILURES {
            return Err(ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "TOO_MANY_ATTEMPTS",
                "too many failed attempts, try again later",
            ));
        }
        entry.0 += 1;
        Ok(())
    }

    pub(super) fn clear(&self, ip: IpAddr) {
        self.0.lock().expect("poisoned").remove(&ip);
    }
}

/// `ABCD-1234`, without the letters and digits that look alike.
fn new_setup_code() -> String {
    const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    const DIGITS: &[u8] = b"23456789";
    let pick = |set: &[u8]| char::from(set[rand::random_range(0..set.len())]);
    let letters: String = (0..4).map(|_| pick(LETTERS)).collect();
    let digits: String = (0..4).map(|_| pick(DIGITS)).collect();
    format!("{letters}-{digits}")
}

/// The authenticated caller, available to handlers as an extension.
#[derive(Debug, Clone, Default)]
pub struct Caller {
    pub user_id: Option<i64>,
    pub token_hash: Option<String>,
    /// Authenticated with the API key rather than a session.
    pub api_key: bool,
}

/// Endpoints the API key cannot use: they manage credentials or run commands (hooks), which
/// requires a logged-in user.
const SESSION_ONLY: [&str; 11] = [
    "/api/settings",
    "/api/accounts",
    "/api/notifications",
    "/api/auth/",
    "/api/backup",
    "/api/files",
    "/api/integrations/",
    "/api/system/diagnostics",
    "/api/media/install",
    "/api/media/ffmpeg/install",
    "/api/extraction/",
];
/// Endpoints the API key can only read: categories say where files are written, and a file in the
/// wrong place can be run; plugins are code that sees links and settings.
const SESSION_ONLY_WRITES: [&str; 2] = ["/api/categories", "/api/plugins"];
/// Header the web interface adds to every request. Other sites cannot set it without a CORS
/// preflight, which is never granted: requests without it are refused (CSRF protection).
const CSRF_HEADER: &str = "x-rustload-request";

pub async fn require_auth(State(state): State<AppState>, jar: CookieJar, mut request: Request, next: Next) -> Response {
    // `Request` is not `Sync`: copy what is needed before awaiting.
    let api_key = request.headers().get("x-api-key").and_then(|v| v.to_str().ok()).map(str::to_owned);
    let path = request.uri().path().to_owned();
    let unsafe_method = !matches!(*request.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    let has_csrf_header = request.headers().contains_key(CSRF_HEADER);

    let caller = match authenticate(&state, &jar, api_key.as_deref()).await {
        Ok(caller) => caller,
        Err(error) => return error.into_response(),
    };
    let covers = |prefixes: &[&str]| prefixes.iter().any(|prefix| path.starts_with(prefix));
    if caller.api_key && (covers(&SESSION_ONLY) || (unsafe_method && covers(&SESSION_ONLY_WRITES))) {
        return ApiError::new(StatusCode::FORBIDDEN, "SESSION_REQUIRED", "this endpoint requires a logged-in user")
            .into_response();
    }
    if !caller.api_key && unsafe_method && !has_csrf_header {
        return ApiError::new(StatusCode::FORBIDDEN, "CSRF", "missing X-Rustload-Request header").into_response();
    }
    // The desktop app's window stays open for weeks and has no password to sign in again with:
    // its session moves forward while it is used.
    let renewed = match (&caller.token_hash, state.config.desktop) {
        (Some(token_hash), true) => {
            let now = now();
            db::users::extend_session(state.db(), token_hash, now + REMEMBER_TTL, now + REMEMBER_TTL / 2)
                .await
                .unwrap_or(false)
        }
        _ => false,
    };
    request.extensions_mut().insert(caller);
    let response = next.run(request).await;
    match jar.get(COOKIE).map(|cookie| cookie.value().to_owned()) {
        Some(token) if renewed => (jar.add(session_cookie(&state, token, true)), response).into_response(),
        _ => response,
    }
}

async fn authenticate(state: &AppState, jar: &CookieJar, api_key: Option<&str>) -> ApiResult<Caller> {
    if !state.config.auth_enabled {
        return Ok(Caller::default());
    }
    if let Some(key) = api_key {
        if is_api_key(state, key) {
            return Ok(Caller { api_key: true, ..Caller::default() });
        }
        return Err(ApiError::unauthorized());
    }
    if let Some(cookie) = jar.get(COOKIE) {
        let token_hash = sha256_hex(cookie.value());
        if let Some(user) = db::users::session_user(state.db(), &token_hash).await? {
            return Ok(Caller { user_id: Some(user.id), token_hash: Some(token_hash), api_key: false });
        }
    }
    Err(ApiError::unauthorized())
}

/// Whether `key` is the API key of the settings; never true while none is set.
pub(super) fn is_api_key(state: &AppState, key: &str) -> bool {
    let settings = state.engine.settings.get();
    let expected = &settings.integrations.api_key;
    !expected.is_empty() && constant_time_eq(key.as_bytes(), expected.as_bytes())
}

pub async fn status(
    State(state): State<AppState>,
    client: Client,
    jar: CookieJar,
) -> ApiResult<Json<serde_json::Value>> {
    let setup_required = state.config.auth_enabled && db::users::count(state.db()).await? == 0;
    let user = match jar.get(COOKIE) {
        Some(cookie) if state.config.auth_enabled => db::users::session_user(state.db(), &sha256_hex(cookie.value()))
            .await?
            .map(|u| json!({ "username": u.username })),
        _ => None,
    };
    Ok(Json(json!({
        "auth_enabled": state.config.auth_enabled,
        "setup_required": setup_required,
        "setup_code_required": setup_required && !client.local,
        "user": user,
        "desktop": state.config.desktop,
    })))
}

#[derive(Deserialize)]
pub struct Handoff {
    code: String,
    #[serde(default)]
    next: String,
}

/// Opens the desktop app's window (or a browser it launched) logged in, with a code only the app
/// knows. The interface answers on this computer only and the app's account has a random password.
pub async fn handoff(
    State(state): State<AppState>,
    jar: CookieJar,
    Query(query): Query<Handoff>,
) -> ApiResult<Response> {
    if !state.config.desktop {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "NOT_FOUND", "not found"));
    }
    if !state.auth.take_handoff(&query.code) {
        return Err(ApiError::unauthorized());
    }
    // Only paths of this site (`//host` or `/\host` would leave it) that fit in a header.
    let next = Some(query.next.as_str())
        .filter(|next| next.starts_with('/') && !next.starts_with("//") && !next.starts_with("/\\"))
        .filter(|next| HeaderValue::from_str(next).is_ok())
        .unwrap_or("/");
    let redirect = Redirect::to(next);
    // Always a fresh session, replacing the window's previous one, which may be about to expire.
    if let Some(cookie) = jar.get(COOKIE) {
        db::users::delete_session(state.db(), &sha256_hex(cookie.value())).await?;
    }
    let user = db::users::first(state.db()).await?.ok_or_else(ApiError::unauthorized)?;
    let cookie = new_session_cookie(&state, user.id, true).await?;
    Ok((jar.add(cookie), redirect).into_response())
}

#[derive(Deserialize)]
pub struct Credentials {
    username: String,
    password: String,
    #[serde(default)]
    remember: bool,
}

#[derive(Deserialize)]
pub struct Setup {
    username: String,
    password: String,
    /// The code printed in the log, needed unless the request plainly comes from the local network.
    code: Option<String>,
}

pub async fn setup(
    State(state): State<AppState>,
    client: Client,
    jar: CookieJar,
    Json(body): Json<Setup>,
) -> ApiResult<Response> {
    let already = || ApiError::conflict("ALREADY_SETUP", "an administrator account already exists");
    if db::users::count(state.db()).await? > 0 {
        return Err(already());
    }
    if !client.local {
        check_setup_code(&state, client.ip, body.code.as_deref()).await?;
    }
    let username = validate_username(&body.username)?;
    validate_password(&body.password)?;
    // Atomic: two concurrent setups cannot both create an account.
    let id = db::users::insert_first(state.db(), &username, &hash_password(body.password).await?)
        .await?
        .ok_or_else(already)?;
    tracing::info!("administrator account `{}` created from {}", log_name(&username), client.ip);
    open_session(&state, jar, id, &username, true).await
}

/// Until the administrator exists, anyone reaching the address could create it: the code proves
/// access to the logs. Wrong codes count like failed logins.
async fn check_setup_code(state: &AppState, ip: IpAddr, code: Option<&str>) -> ApiResult<()> {
    let refused = |message| Err(ApiError::new(StatusCode::FORBIDDEN, "SETUP_CODE", message));
    let Some(code) = code.map(str::trim).filter(|code| !code.is_empty()) else {
        return refused("enter the setup code printed in Rustload's log");
    };
    state.auth.logins.reserve(ip)?;
    if state.auth.is_setup_code(code) {
        state.auth.logins.clear(ip);
        return Ok(());
    }
    tracing::warn!("wrong setup code from {ip}");
    tokio::time::sleep(FAILURE_DELAY).await;
    refused("wrong setup code: use the one printed in Rustload's log when it last started")
}

pub async fn login(
    State(state): State<AppState>,
    client: Client,
    jar: CookieJar,
    Json(body): Json<Credentials>,
) -> ApiResult<Response> {
    let ip = client.ip;
    state.auth.logins.reserve(ip)?;
    let user = db::users::find_by_name(state.db(), body.username.trim()).await?;
    let hash = user.as_ref().map_or(UNKNOWN_USER_HASH, |user| user.password_hash.as_str()).to_owned();
    let valid = verify_password(body.password, hash).await;
    match user {
        Some(user) if valid => {
            state.auth.logins.clear(ip);
            tracing::info!("`{}` logged in from {ip}", log_name(&user.username));
            open_session(&state, jar, user.id, &user.username, body.remember).await
        }
        _ => {
            tracing::warn!("failed login for `{}` from {ip}", log_name(body.username.trim()));
            tokio::time::sleep(FAILURE_DELAY).await;
            Err(ApiError::new(StatusCode::UNAUTHORIZED, "INVALID_CREDENTIALS", "invalid username or password"))
        }
    }
}

async fn open_session(
    state: &AppState,
    jar: CookieJar,
    user_id: i64,
    username: &str,
    remember: bool,
) -> ApiResult<Response> {
    let cookie = new_session_cookie(state, user_id, remember).await?;
    Ok((jar.add(cookie), Json(json!({ "user": { "username": username } }))).into_response())
}

async fn new_session_cookie(state: &AppState, user_id: i64, remember: bool) -> ApiResult<Cookie<'static>> {
    let token = random_token();
    let ttl = if remember { REMEMBER_TTL } else { SESSION_TTL };
    db::users::insert_session(state.db(), &sha256_hex(&token), user_id, now() + ttl).await?;
    let _ = db::users::purge_expired_sessions(state.db()).await;
    Ok(session_cookie(state, token, remember))
}

fn session_cookie(state: &AppState, token: String, remember: bool) -> Cookie<'static> {
    let mut cookie = Cookie::build((COOKIE, token))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Strict)
        .secure(state.config.secure_cookies);
    if remember {
        cookie = cookie.max_age(time_duration(REMEMBER_TTL));
    }
    cookie.build()
}

/// Cookies use the `time` crate's duration type.
fn time_duration(seconds: i64) -> cookie::time::Duration {
    cookie::time::Duration::seconds(seconds)
}

pub async fn logout(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    jar: CookieJar,
) -> ApiResult<Response> {
    if let Some(token_hash) = &caller.token_hash {
        db::users::delete_session(state.db(), token_hash).await?;
    }
    let removal = Cookie::build((COOKIE, ""))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Strict)
        .secure(state.config.secure_cookies)
        .build();
    Ok((jar.remove(removal), StatusCode::NO_CONTENT).into_response())
}

#[derive(Deserialize)]
pub struct PasswordChange {
    /// Not asked by the desktop app, whose account starts with a random password nobody knows.
    #[serde(default)]
    current_password: String,
    new_password: String,
}

pub async fn change_password(
    State(state): State<AppState>,
    Extension(caller): Extension<Caller>,
    Json(body): Json<PasswordChange>,
) -> ApiResult<StatusCode> {
    let user_id = caller
        .user_id
        .ok_or_else(|| ApiError::bad_request("NO_USER", "log in with a user account to change the password"))?;
    let user = db::users::get(state.db(), user_id).await?.ok_or_else(ApiError::unauthorized)?;
    if !state.config.desktop && !verify_password(body.current_password, user.password_hash).await {
        return Err(ApiError::bad_request("INVALID_CREDENTIALS", "the current password is incorrect"));
    }
    validate_password(&body.new_password)?;
    db::users::set_password(state.db(), user_id, &hash_password(body.new_password).await?).await?;
    if let Some(token_hash) = &caller.token_hash {
        db::users::delete_other_sessions(state.db(), user_id, token_hash).await?;
    }
    tracing::info!("password of `{}` changed", log_name(&user.username));
    Ok(StatusCode::NO_CONTENT)
}

fn validate_username(username: &str) -> ApiResult<String> {
    let username = username.trim();
    if username.is_empty() || username.len() > 64 {
        return Err(ApiError::bad_request("INVALID_USERNAME", "the username must contain 1 to 64 characters"));
    }
    Ok(username.to_owned())
}

fn validate_password(password: &str) -> ApiResult<()> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(ApiError::bad_request(
            "WEAK_PASSWORD",
            format!("the password must contain at least {MIN_PASSWORD_LEN} characters"),
        ));
    }
    Ok(())
}

pub async fn hash_password(password: String) -> ApiResult<String> {
    argon2(move || Argon2::default().hash_password(password.as_bytes()).map(|h| h.to_string()))
        .await?
        .map_err(ApiError::internal)
}

async fn verify_password(password: String, hash: String) -> bool {
    argon2(move || Argon2::default().verify_password(password.as_bytes(), hash.as_str()).is_ok()).await.unwrap_or(false)
}

/// Runs a hash off the async workers (it is deliberately slow), at most two at a time. The permit
/// goes with it: a client that hangs up does not free its slot while the hash still runs.
async fn argon2<T: Send + 'static>(hash: impl FnOnce() -> T + Send + 'static) -> ApiResult<T> {
    let permit = HASHING.acquire().await.map_err(ApiError::internal)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        hash()
    })
    .await
    .map_err(ApiError::internal)
}

/// Creates the administrator from `RUSTLOAD_ADMIN_USER`/`RUSTLOAD_ADMIN_PASSWORD` on first start.
pub async fn bootstrap_admin(db: &db::Db, username: Option<&str>, password: Option<&str>) -> anyhow::Result<()> {
    let (Some(username), Some(password)) = (username, password) else { return Ok(()) };
    if db::users::count(db).await? > 0 {
        return Ok(());
    }
    let username = validate_username(username).map_err(|_| anyhow::anyhow!("invalid RUSTLOAD_ADMIN_USER"))?;
    validate_password(password).map_err(|_| anyhow::anyhow!("RUSTLOAD_ADMIN_PASSWORD is too short"))?;
    let hash =
        hash_password(password.to_owned()).await.map_err(|_| anyhow::anyhow!("cannot hash the admin password"))?;
    db::users::insert(db, &username, &hash).await?;
    tracing::info!("administrator account `{}` created", log_name(&username));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hashes_and_verifies_passwords() {
        let hash = hash_password("correct horse".into()).await.unwrap();
        assert!(hash.starts_with("$argon2"));
        assert!(verify_password("correct horse".into(), hash.clone()).await);
        assert!(!verify_password("wrong".into(), hash).await);
    }

    #[tokio::test]
    async fn unknown_users_cost_the_same_hash() {
        let parameters = |hash: &str| hash.rsplitn(3, '$').last().unwrap().to_owned();
        let hash = hash_password("anything".into()).await.unwrap();
        assert_eq!(parameters(UNKNOWN_USER_HASH), parameters(&hash));
        assert_eq!(UNKNOWN_USER_HASH.len(), hash.len());
    }

    #[test]
    fn accepts_the_setup_code_however_it_is_typed() {
        let auth = AuthState { setup_code: "ABCD-2345".into(), ..AuthState::default() };
        assert!(auth.is_setup_code("ABCD-2345") && auth.is_setup_code(" abcd2345 "));
        assert!(!auth.is_setup_code("") && !auth.is_setup_code("ABCD-2346") && !auth.is_setup_code("ABCD"));
    }
}
