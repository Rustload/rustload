//! Download client of Sonarr, Radarr, Lidarr and Prowlarr: the part of the qBittorrent WebUI API v2
//! they call, under `/api/v2`, while `integrations.arr.enabled` is on (see `docs/API.md`).
//!
//! The password is the API key. The session it opens is only known here: it gives no access to the
//! rest of the API. Only the packages sent this way are shown.
//!
//! The version announced is one of the 4.6 series: applications older than qBittorrent 5 do not
//! know the states it renamed (`stoppedUP`...), newer ones still know the previous names.

use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    Form, Json, Router,
    extract::{DefaultBodyLimit, FromRequest, Multipart, Query, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    AppState, MAX_AUTH_BODY,
    auth::{FAILURE_DELAY, is_api_key},
    client::Client,
    views::{self, PackageView},
};
use crate::{
    db::{
        self,
        arr::ArrPackage,
        packages::{MoveTarget, move_to},
    },
    engine::{
        arr::{self, ArrError, Content},
        naming,
    },
    error::{ApiError, ApiResult},
    models::{CategoryRow, PackageStatus},
    util::{join_relative, log_name, random_token, sha256_hex},
};

const APP_VERSION: &str = "v4.6.7";
const API_VERSION: &str = "2.9.3";
const COOKIE: &str = "SID";
const SESSION_TTL: Duration = Duration::from_secs(24 * 3600);
/// Applications keep one session each; the oldest ones make room for more.
const MAX_SESSIONS: usize = 100;
/// "Unknown", in seconds.
const NO_ETA: u64 = 8_640_000;

/// Open sessions: lost at restart, applications then log in again by themselves.
#[derive(Default)]
pub struct Sessions(Mutex<HashMap<String, Session>>);

struct Session {
    opened: Instant,
    /// Hash of the API key it was opened with: a new key closes it.
    key: String,
}

impl Sessions {
    /// Opens a session and returns its token, of which only the hash is kept.
    fn open(&self, api_key: &str) -> String {
        let token = random_token();
        let mut sessions = self.0.lock().expect("poisoned");
        sessions.retain(|_, session| session.opened.elapsed() < SESSION_TTL);
        if sessions.len() >= MAX_SESSIONS
            && let Some(oldest) = sessions.iter().min_by_key(|(_, session)| session.opened).map(|(id, _)| id.clone())
        {
            sessions.remove(&oldest);
        }
        sessions.insert(sha256_hex(&token), Session { opened: Instant::now(), key: sha256_hex(api_key) });
        token
    }

    fn is_open(&self, token: &str, api_key: &str) -> bool {
        let sessions = self.0.lock().expect("poisoned");
        sessions
            .get(&sha256_hex(token))
            .is_some_and(|session| session.opened.elapsed() < SESSION_TTL && session.key == sha256_hex(api_key))
    }

    fn close(&self, token: &str) {
        self.0.lock().expect("poisoned").remove(&sha256_hex(token));
    }
}

pub fn router(state: AppState) -> Router<AppState> {
    let protected = Router::new()
        .route("/auth/logout", post(logout))
        .route("/app/version", get(async || APP_VERSION))
        .route("/app/webapiVersion", get(async || API_VERSION))
        .route("/app/preferences", get(preferences))
        .route("/torrents/info", get(list))
        .route("/torrents/properties", get(properties))
        .route("/torrents/files", get(files))
        .route("/torrents/categories", get(categories))
        .route("/torrents/createCategory", post(create_category))
        .route("/torrents/setCategory", post(set_category))
        .route("/torrents/add", post(add))
        .route("/torrents/delete", post(delete))
        .route("/torrents/pause", post(pause))
        .route("/torrents/stop", post(pause))
        .route("/torrents/resume", post(resume))
        .route("/torrents/start", post(resume))
        .route("/torrents/topPrio", post(top_priority))
        // Nothing is seeded from here and packages have no tags.
        .route("/torrents/setShareLimits", post(ignore))
        .route("/torrents/setForceStart", post(ignore))
        .route("/torrents/addTags", post(ignore))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_session));
    Router::new()
        .route("/auth/login", post(login).layer(DefaultBodyLimit::max(MAX_AUTH_BODY)))
        .merge(protected)
        .fallback(async || ApiError::not_found("endpoint"))
        .layer(middleware::from_fn_with_state(state, require_enabled))
}

async fn require_enabled(State(state): State<AppState>, request: Request, next: Next) -> Response {
    if state.engine.settings.get().integrations.arr.enabled {
        next.run(request).await
    } else {
        ApiError::not_found("endpoint").into_response()
    }
}

/// Asked even when the login of the interface is off (`RUSTLOAD_AUTH=false`): forms like these can
/// be sent by any web site.
async fn require_session(State(state): State<AppState>, jar: CookieJar, request: Request, next: Next) -> Response {
    let settings = state.engine.settings.get();
    let bearer = request.headers().get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()?.strip_prefix("Bearer "));
    let allowed = bearer.is_some_and(|key| is_api_key(&state, key.trim()))
        || jar.get(COOKIE).is_some_and(|c| state.arr_sessions.is_open(c.value(), &settings.integrations.api_key));
    if allowed {
        next.run(request).await
    } else {
        // Not 401: the applications log in when they get a 403.
        (StatusCode::FORBIDDEN, "Forbidden").into_response()
    }
}

/// Fields and files of a form. The applications send URL-encoded forms, or multipart ones as soon as
/// a value is long (a magnet with many trackers) or there is a file.
struct Fields {
    values: HashMap<String, String>,
    files: Vec<(String, Vec<u8>)>,
}

impl<S: Send + Sync> FromRequest<S> for Fields {
    type Rejection = Response;

    async fn from_request(request: Request, state: &S) -> Result<Self, Response> {
        let is_multipart = |headers: &HeaderMap| {
            let kind = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or_default();
            kind.to_ascii_lowercase().starts_with("multipart/form-data")
        };
        if !is_multipart(request.headers()) {
            let Form(values) = Form::from_request(request, state).await.map_err(IntoResponse::into_response)?;
            return Ok(Self { values, files: Vec::new() });
        }
        let mut form = Multipart::from_request(request, state).await.map_err(IntoResponse::into_response)?;
        let mut fields = Self { values: HashMap::new(), files: Vec::new() };
        while let Some(field) = form.next_field().await.map_err(IntoResponse::into_response)? {
            let name = field.name().unwrap_or_default().to_owned();
            if let Some(file_name) = field.file_name().map(str::to_owned) {
                let data = field.bytes().await.map_err(IntoResponse::into_response)?;
                fields.files.push((file_name, data.to_vec()));
            } else {
                fields.values.insert(name, field.text().await.map_err(IntoResponse::into_response)?);
            }
        }
        Ok(fields)
    }
}

impl Fields {
    fn get(&self, name: &str) -> &str {
        self.values.get(name).map(|value| value.trim()).unwrap_or_default()
    }

    /// `true`, `True`, `1`...; `None` when missing.
    fn flag(&self, name: &str) -> Option<bool> {
        self.values.get(name).map(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "1"))
    }

    /// Packages named by `hashes`, separated by `|`. Unknown ones are ignored, as they would be by
    /// qBittorrent.
    async fn packages(&self, state: &AppState) -> ApiResult<Vec<ArrPackage>> {
        let mut packages = Vec::new();
        for hash in self.get("hashes").split('|') {
            packages.extend(db::arr::find(state.db(), hash).await?);
        }
        Ok(packages)
    }
}

impl From<ArrError> for ApiError {
    fn from(error: ArrError) -> Self {
        match error {
            ArrError::InvalidMagnet | ArrError::InvalidCategory => {
                Self::new(StatusCode::CONFLICT, "INVALID", error.to_string())
            }
            ArrError::InvalidTorrent => {
                Self::new(StatusCode::UNSUPPORTED_MEDIA_TYPE, "INVALID_TORRENT", error.to_string())
            }
            ArrError::Duplicate => Self::conflict("DUPLICATE", error.to_string()),
            ArrError::Intake(error) => error.into(),
            ArrError::Internal(error) => error.into(),
        }
    }
}

async fn login(State(state): State<AppState>, client: Client, jar: CookieJar, form: Fields) -> Response {
    if state.auth.apps.reserve(client.ip).is_err() {
        return (StatusCode::FORBIDDEN, "Too many failed attempts, try again later").into_response();
    }
    let key = form.get("password");
    if !is_api_key(&state, key) {
        tracing::warn!("Sonarr/Radarr access: wrong API key from {}", client.ip);
        tokio::time::sleep(FAILURE_DELAY).await;
        return "Fails.".into_response();
    }
    state.auth.apps.clear(client.ip);
    let cookie = Cookie::build((COOKIE, state.arr_sessions.open(key)))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Strict)
        .secure(state.config.secure_cookies);
    (jar.add(cookie), "Ok.").into_response()
}

async fn logout(State(state): State<AppState>, jar: CookieJar) -> StatusCode {
    if let Some(cookie) = jar.get(COOKIE) {
        state.arr_sessions.close(cookie.value());
    }
    StatusCode::OK
}

async fn ignore() -> StatusCode {
    StatusCode::OK
}

/// The applications check that magnets work (`dht`), that priorities are followed
/// (`queueing_enabled`) and that finished torrents are not removed before they import them.
async fn preferences(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "save_path": state.config.download_root.to_string_lossy(),
        "dht": true,
        "queueing_enabled": true,
        "max_ratio_enabled": false,
        "max_ratio": -1,
        "max_ratio_act": 0,
        "max_seeding_time_enabled": false,
        "max_seeding_time": -1,
        "max_inactive_seeding_time_enabled": false,
        "max_inactive_seeding_time": -1,
    }))
}

#[derive(Deserialize)]
struct Filter {
    category: Option<String>,
    hashes: Option<String>,
}

async fn list(State(state): State<AppState>, Query(filter): Query<Filter>) -> ApiResult<Json<Vec<Value>>> {
    let hashes = filter.hashes.map(|hashes| hashes.to_ascii_lowercase());
    let packages = db::arr::list(state.db())
        .await?
        .into_iter()
        .filter(|p| filter.category.as_ref().is_none_or(|category| *category == p.category))
        .filter(|p| hashes.as_ref().is_none_or(|hashes| hashes.split('|').any(|hash| hash == p.hash)))
        .collect();
    let torrents = load(&state, packages).await?;
    Ok(Json(torrents.iter().map(Torrent::info).collect()))
}

#[derive(Deserialize)]
struct Hash {
    hash: String,
}

async fn find(state: &AppState, hash: &str) -> ApiResult<Torrent> {
    let package = db::arr::find(state.db(), hash).await?.ok_or_else(|| ApiError::not_found("torrent"))?;
    load(state, vec![package]).await?.pop().ok_or_else(|| ApiError::not_found("torrent"))
}

async fn properties(State(state): State<AppState>, Query(query): Query<Hash>) -> ApiResult<Json<Value>> {
    Ok(Json(find(&state, &query.hash).await?.properties()))
}

async fn files(State(state): State<AppState>, Query(query): Query<Hash>) -> ApiResult<Json<Vec<Value>>> {
    Ok(Json(find(&state, &query.hash).await?.files()))
}

/// Categories of Rustload, and those the applications created or used.
async fn categories(State(state): State<AppState>) -> ApiResult<Json<BTreeMap<String, Value>>> {
    let own = db::categories::list(state.db()).await?;
    let names = own.iter().map(|c| c.name.clone()).chain(db::arr::categories(state.db()).await?);
    let root = &state.config.download_root;
    Ok(Json(
        names
            .map(|name| {
                let path = arr::category_dir(root, &own, &name);
                (name.clone(), json!({ "name": name, "savePath": path.to_string_lossy() }))
            })
            .collect(),
    ))
}

async fn create_category(State(state): State<AppState>, form: Fields) -> ApiResult<StatusCode> {
    arr::create_category(&state.engine, form.get("category")).await?;
    Ok(StatusCode::OK)
}

async fn set_category(State(state): State<AppState>, form: Fields) -> ApiResult<StatusCode> {
    for entry in form.packages(&state).await? {
        arr::set_category(&state.engine, &entry.package, form.get("category")).await?;
    }
    Ok(StatusCode::OK)
}

/// `Fails.` tells the application to try another release; a conflict, that this one is already here.
async fn add(State(state): State<AppState>, form: Fields) -> ApiResult<&'static str> {
    let category = form.get("category").to_owned();
    // `stopped` since qBittorrent 5.
    let paused = form.flag("paused").or(form.flag("stopped"));
    // Links to `.torrent` files are not fetched: the applications send the file itself.
    let magnets = form.get("urls").lines().map(str::trim).filter(|url| !url.is_empty());
    let mut contents: Vec<Content> = magnets.map(|url| Content::Magnet(url.to_owned())).collect();
    contents.extend(form.files.into_iter().map(|(file_name, data)| Content::Torrent { file_name, data }));

    let mut added = false;
    for content in contents {
        match arr::add(&state.engine, content, &category, paused).await {
            Ok(_) => added = true,
            Err(error @ (ArrError::Duplicate | ArrError::InvalidTorrent | ArrError::InvalidCategory)) => {
                return Err(error.into());
            }
            Err(error) => {
                tracing::warn!("torrent of `{}` refused: {error:#}", log_name(&category));
            }
        }
    }
    Ok(if added { "Ok." } else { "Fails." })
}

async fn delete(State(state): State<AppState>, form: Fields) -> ApiResult<StatusCode> {
    let files = form.flag("deleteFiles").unwrap_or(false);
    for entry in form.packages(&state).await? {
        arr::delete(&state.engine, &entry.package, files).await?;
    }
    Ok(StatusCode::OK)
}

async fn pause(State(state): State<AppState>, form: Fields) -> ApiResult<StatusCode> {
    for entry in unfinished(form.packages(&state).await?) {
        state.engine.pause_package(entry.package.id).await?;
    }
    Ok(StatusCode::OK)
}

async fn resume(State(state): State<AppState>, form: Fields) -> ApiResult<StatusCode> {
    for entry in unfinished(form.packages(&state).await?) {
        state.engine.resume_package(entry.package.id).await?;
    }
    Ok(StatusCode::OK)
}

async fn top_priority(State(state): State<AppState>, form: Fields) -> ApiResult<StatusCode> {
    for entry in unfinished(form.packages(&state).await?) {
        move_to(state.db(), entry.package.id, MoveTarget::Top).await?;
    }
    state.engine.events.queue_changed();
    state.engine.wake();
    Ok(StatusCode::OK)
}

fn unfinished(packages: Vec<ArrPackage>) -> impl Iterator<Item = ArrPackage> {
    packages.into_iter().filter(|entry| entry.package.finished_at.is_none())
}

/// A package as qBittorrent would describe it.
struct Torrent {
    hash: String,
    category: String,
    /// Folder of the category.
    save_path: String,
    /// Folder of the package, in `save_path`; where it would be until it is created.
    content_path: String,
    view: PackageView,
}

async fn load(state: &AppState, packages: Vec<ArrPackage>) -> ApiResult<Vec<Torrent>> {
    let categories = db::categories::list(state.db()).await?;
    let (links, rows): (Vec<_>, Vec<_>) = packages
        .into_iter()
        .map(|entry| ((entry.hash, entry.category, entry.package.category_id), entry.package))
        .unzip();
    let views = views::package_views(&state.engine, state.db(), rows).await?;
    Ok(links
        .into_iter()
        .zip(views)
        .map(|((hash, category, category_id), view)| {
            let (save_path, content_path) = paths(state, &categories, &category, category_id, &view);
            Torrent { hash, category, save_path, content_path, view }
        })
        .collect())
}

fn paths(
    state: &AppState,
    categories: &[CategoryRow],
    category: &str,
    category_id: Option<i64>,
    view: &PackageView,
) -> (String, String) {
    let text = |path: &Path| path.to_string_lossy().into_owned();
    if let Some(dir) = &view.dest_dir {
        let parent = Path::new(dir).parent().unwrap_or(Path::new(dir));
        return (text(parent), dir.clone());
    }
    let chosen = category_id.and_then(|id| categories.iter().find(|c| c.id == id));
    let name = chosen.map_or(category, |c| c.name.as_str());
    let base = arr::category_dir(&state.config.download_root, categories, name);
    (text(&base), text(&base.join(naming::sanitize(&view.name))))
}

impl Torrent {
    fn state(&self) -> &'static str {
        let view = &self.view;
        match view.status {
            PackageStatus::Failed => "error",
            // Imported, then removed, by the application.
            PackageStatus::Completed if view.finished_at.is_some() => "pausedUP",
            // Downloaded, not ready: archives are extracted first.
            PackageStatus::Completed | PackageStatus::Verifying | PackageStatus::Extracting => "checkingUP",
            PackageStatus::Paused => "pausedDL",
            PackageStatus::Queued => "queuedDL",
            PackageStatus::Downloading => "downloading",
            PackageStatus::Debrid if view.paused => "pausedDL",
            PackageStatus::Debrid => match &view.debrid {
                Some(debrid) if debrid.speed > 0 || debrid.progress >= 1.0 => "downloading",
                Some(debrid) if debrid.seeders == Some(0) => "stalledDL",
                Some(debrid) if debrid.progress > 0.0 => "downloading",
                _ => "metaDL",
            },
        }
    }

    fn size(&self) -> u64 {
        match self.view.total_size {
            size if size > 0 => size as u64,
            _ => self.view.debrid.as_ref().and_then(|debrid| debrid.size).unwrap_or(0),
        }
    }

    /// The data is downloaded twice, by the debrid service then from it: half of the way each.
    fn progress(&self) -> f64 {
        match self.state() {
            "pausedUP" | "checkingUP" => 1.0,
            _ if self.view.files.is_empty() => {
                self.view.debrid.as_ref().map_or(0.0, |debrid| debrid.progress.clamp(0.0, 1.0) / 2.0)
            }
            _ => {
                let done = self.view.downloaded.max(0) as f64 / self.view.total_size.max(1) as f64;
                0.5 + done.clamp(0.0, 1.0) / 2.0
            }
        }
    }

    /// Bytes per second, and the time left at that speed.
    fn speed(&self) -> (u64, u64) {
        let (speed, left) = if self.view.files.is_empty() {
            let debrid = self.view.debrid.as_ref();
            let left = debrid.map_or(0.0, |debrid| self.size() as f64 * (1.0 - debrid.progress.clamp(0.0, 1.0)));
            (debrid.map_or(0, |debrid| debrid.speed), left as u64)
        } else {
            let left = self.view.total_size.saturating_sub(self.view.downloaded).max(0);
            (self.view.files.iter().map(|file| file.speed).sum(), left as u64)
        };
        if self.state() != "downloading" {
            return (0, NO_ETA);
        }
        (speed, left.checked_div(speed).unwrap_or(NO_ETA).min(NO_ETA))
    }

    /// Nothing is seeded: the limit is a ratio of 0, reached at once, which lets the application
    /// remove the download as soon as it is imported.
    fn info(&self) -> Value {
        let (size, progress, (speed, eta)) = (self.size(), self.progress(), self.speed());
        let left = (size as f64 * (1.0 - progress)) as u64;
        json!({
            "hash": self.hash,
            "infohash_v1": self.hash,
            "name": self.view.name,
            "category": self.category,
            "tags": "",
            "state": self.state(),
            "save_path": self.save_path,
            "content_path": self.content_path,
            "size": size,
            "total_size": size,
            "progress": progress,
            "amount_left": left,
            "completed": size - left,
            "downloaded": size - left,
            "dlspeed": speed,
            "eta": eta,
            "num_seeds": self.view.debrid.as_ref().and_then(|debrid| debrid.seeders).unwrap_or(0),
            "uploaded": 0,
            "upspeed": 0,
            "ratio": 0,
            "ratio_limit": 0,
            "seeding_time": 0,
            "seeding_time_limit": -1,
            "inactive_seeding_time_limit": -1,
            "added_on": self.view.created_at,
            "completion_on": self.view.finished_at.unwrap_or(-1),
            "last_activity": self.view.finished_at.unwrap_or(self.view.created_at),
        })
    }

    fn properties(&self) -> Value {
        let (speed, eta) = self.speed();
        json!({
            "hash": self.hash,
            "infohash_v1": self.hash,
            "name": self.view.name,
            "save_path": self.save_path,
            "total_size": self.size(),
            "dl_speed": speed,
            "up_speed": 0,
            "eta": eta,
            "share_ratio": 0,
            "seeding_time": 0,
            "total_uploaded": 0,
            "addition_date": self.view.created_at,
            "completion_date": self.view.finished_at.unwrap_or(-1),
        })
    }

    /// Files of the torrent relative to `save_path`, archives included even once extracted.
    fn files(&self) -> Vec<Value> {
        let folder = Path::new(&self.content_path).file_name().unwrap_or_default().to_string_lossy().into_owned();
        let name = |path: Option<&str>, filename: Option<&str>| {
            let relative = path.and_then(|path| Path::new(path).strip_prefix(&self.save_path).ok());
            match relative {
                Some(relative) => relative.to_string_lossy().replace('\\', "/"),
                None => join_relative(&folder, filename.unwrap_or_default()),
            }
        };
        self.view
            .files
            .iter()
            .enumerate()
            .map(|(index, file)| {
                let size = file.size.unwrap_or(0);
                json!({
                    "index": index,
                    "name": name(file.path.as_deref(), file.filename.as_deref()),
                    "size": size,
                    "progress": if size > 0 { (file.downloaded as f64 / size as f64).clamp(0.0, 1.0) } else { 0.0 },
                    "priority": 1,
                    "is_seed": false,
                })
            })
            .collect()
    }
}
