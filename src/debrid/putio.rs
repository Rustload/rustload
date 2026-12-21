//! put.io — <https://api.put.io/v2/docs>, endpoints and types as in its official SDKs
//! (<https://github.com/putdotio>)
//!
//! A cloud storage that fetches magnets and torrents; it does not unlock links of file hosts. Files
//! of finished transfers are stored as `putio://<file id>` references, their links being generated
//! on demand.

use async_trait::async_trait;
use reqwest::{RequestBuilder, header::AUTHORIZATION, multipart};
use serde_json::Value;

use super::{
    AccountStatus, AuthKind, DebridError, DebridService, HostMatcher, ProviderInfo, ProviderKind, RemoteFile,
    TransferState, TransferStatus, Unlocked, api_key, temporary_status, unreadable,
};
use crate::{
    checksum::{FileHash, HashAlgo},
    fetch::read_json,
    util::join_relative,
};

pub const ID: &str = "putio";
const API: &str = "https://api.put.io/v2";
const UPLOAD: &str = "https://upload.put.io/v2";
const SCHEME: &str = "putio://";

pub const INFO: ProviderInfo = ProviderInfo {
    id: ID,
    name: "put.io",
    website: "https://put.io",
    api_key_url: "https://app.put.io/oauth",
    device_auth: false,
    magnets: true,
    kind: ProviderKind::Debrid,
    auth: AuthKind::ApiKey,
};

pub struct PutIo {
    http: reqwest::Client,
    api: String,
    upload: String,
    token: String,
}

impl PutIo {
    pub fn from_credentials(raw: &str, http: reqwest::Client) -> Result<Self, DebridError> {
        Ok(Self { http, api: API.into(), upload: UPLOAD.into(), token: api_key::decode(raw)? })
    }

    async fn send(&self, request: RequestBuilder) -> Result<Value, DebridError> {
        let response = request.header(AUTHORIZATION, format!("Token {}", self.token)).send().await?;
        let status = response.status();
        match read_json::<Value>(response).await {
            Ok(body) if status.is_success() && body["status"] != "ERROR" => Ok(body),
            Ok(body) if body.is_object() => Err(map_error(status.as_u16(), &body)),
            _ => Err(unreadable("put.io", status)),
        }
    }

    async fn get(&self, path: &str) -> Result<Value, DebridError> {
        self.send(self.http.get(format!("{}{path}", self.api))).await
    }

    async fn post(&self, path: &str, form: &[(&str, &str)]) -> Result<Value, DebridError> {
        self.send(self.http.post(format!("{}{path}", self.api)).form(form)).await
    }

    async fn transfer(&self, id: &str) -> Result<Value, DebridError> {
        Ok(self.get(&format!("/transfers/{id}")).await?["transfer"].clone())
    }

    async fn folder(&self, id: u64) -> Result<Vec<Value>, DebridError> {
        let mut page = self.get(&format!("/files/list?parent_id={id}&per_page=1000")).await?;
        let mut files = Vec::new();
        loop {
            files.extend(page["files"].as_array().cloned().unwrap_or_default());
            let Some(cursor) = page["cursor"].as_str().filter(|cursor| !cursor.is_empty()) else { return Ok(files) };
            page = self.post("/files/list/continue", &[("cursor", cursor)]).await?;
        }
    }
}

/// Errors are `{ "status": "ERROR", "status_code": <HTTP>, "error_type": "...", "error_message": "..." }`.
fn map_error(status: u16, body: &Value) -> DebridError {
    let text = |key: &str| body[key].as_str().filter(|text| !text.is_empty()).map(str::to_owned);
    let message = text("error_message")
        .or_else(|| text("error_type"))
        .unwrap_or_else(|| format!("put.io answered HTTP {status}"));
    match status {
        401 => DebridError::Auth("the token is invalid or was revoked".into()),
        402 => DebridError::Quota(message),
        404 => DebridError::LinkDown(message),
        _ if temporary_status(status) => DebridError::Temporary(message),
        _ => DebridError::Other(message),
    }
}

fn is_folder(file: &Value) -> bool {
    file["file_type"] == "FOLDER"
}

fn transfer_id(body: &Value) -> Result<String, DebridError> {
    let id = body["transfer"]["id"].as_u64();
    id.map(|id| id.to_string()).ok_or_else(|| DebridError::Other("put.io started no transfer".into()))
}

fn map_state(transfer: &Value) -> TransferState {
    match transfer["status"].as_str().unwrap_or_default() {
        "ERROR" => TransferState::Error,
        // Files are complete while a torrent seeds.
        "COMPLETED" | "SEEDING" | "PREPARING_SEED" if transfer["file_id"].is_u64() => TransferState::Ready,
        "DOWNLOADING" => TransferState::Downloading,
        "COMPLETING" | "STOPPING" | "COMPLETED" | "SEEDING" | "PREPARING_SEED" => TransferState::Processing,
        _ => TransferState::Queued,
    }
}

fn transfer_status(transfer: &Value) -> TransferStatus {
    let state = map_state(transfer);
    let error = transfer["error_message"].as_str().filter(|_| state == TransferState::Error);
    let status = transfer["status"].as_str().unwrap_or("unknown");
    TransferStatus {
        state,
        status_text: error.map_or_else(|| status.to_lowercase().replace('_', " "), str::to_owned),
        name: transfer["name"].as_str().map(str::to_owned),
        size: transfer["size"].as_u64(),
        progress: (transfer["percent_done"].as_f64().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0),
        speed: transfer["down_speed"].as_u64().unwrap_or(0),
        seeders: transfer["peers_sending_to_us"].as_u64().map(|peers| peers as u32),
    }
}

fn file_hash(file: &Value) -> Option<FileHash> {
    let digest = |key: &str, algo| file[key].as_str().and_then(|hash| FileHash::new(algo, hash));
    digest("sha1", HashAlgo::Sha1).or_else(|| digest("crc32", HashAlgo::Crc32))
}

#[async_trait]
impl DebridService for PutIo {
    fn info(&self) -> ProviderInfo {
        INFO
    }

    async fn account_status(&self) -> Result<AccountStatus, DebridError> {
        let body = self.get("/account/info").await?;
        let info = &body["info"];
        Ok(AccountStatus {
            username: info["username"].as_str().map(str::to_owned),
            premium: info["account_status"] == "active",
            premium_until: None,
            traffic_left: None,
        })
    }

    async fn supported_hosts(&self) -> Result<HostMatcher, DebridError> {
        Ok(HostMatcher::default())
    }

    async fn unlock(&self, link: &str, _password: Option<&str>) -> Result<Unlocked, DebridError> {
        let id = link.strip_prefix(SCHEME).ok_or(DebridError::Unsupported)?;
        let body = self.get(&format!("/files/{id}")).await?;
        let file = &body["file"];
        let link = self.get(&format!("/files/{id}/url")).await?;
        let url = link["url"].as_str().ok_or_else(|| DebridError::Other("put.io returned no download link".into()))?;
        Ok(Unlocked {
            url: url.to_owned(),
            filename: file["name"].as_str().map(str::to_owned),
            size: file["size"].as_u64(),
            hash: file_hash(file),
        })
    }

    async fn add_magnet(&self, magnet: &str) -> Result<String, DebridError> {
        transfer_id(&self.post("/transfers/add", &[("url", magnet)]).await?)
    }

    async fn add_torrent(&self, file_name: &str, data: Vec<u8>) -> Result<String, DebridError> {
        // Files are recognised as torrents by their extension.
        let file_name = if file_name.to_ascii_lowercase().ends_with(".torrent") {
            file_name.to_owned()
        } else {
            format!("{file_name}.torrent")
        };
        let form = multipart::Form::new().part("file", multipart::Part::bytes(data).file_name(file_name));
        transfer_id(&self.send(self.http.post(format!("{}/files/upload", self.upload)).multipart(form)).await?)
    }

    async fn transfer_status(&self, id: &str) -> Result<TransferStatus, DebridError> {
        Ok(transfer_status(&self.transfer(id).await?))
    }

    async fn transfer_files(&self, id: &str) -> Result<Vec<RemoteFile>, DebridError> {
        let transfer = self.transfer(id).await?;
        let root = transfer["file_id"]
            .as_u64()
            .ok_or_else(|| DebridError::Temporary("put.io has not stored the files yet".into()))?;
        let root = self.get(&format!("/files/{root}")).await?["file"].clone();
        let mut files = Vec::new();
        let mut pending = vec![(root, String::new())];
        while let Some((item, prefix)) = pending.pop() {
            let (Some(id), Some(name)) = (item["id"].as_u64(), item["name"].as_str()) else { continue };
            let path = join_relative(&prefix, name);
            if is_folder(&item) {
                pending.extend(self.folder(id).await?.into_iter().map(|child| (child, path.clone())));
            } else {
                files.push(RemoteFile { path, size: item["size"].as_u64(), link: format!("{SCHEME}{id}") });
            }
        }
        Ok(files)
    }

    /// Removes the transfer, not the files: they stay in the user's storage.
    async fn delete_transfer(&self, id: &str) -> Result<(), DebridError> {
        self.post("/transfers/remove", &[("transfer_ids", id)]).await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use axum::{
        Form, Json, Router,
        extract::{Multipart, Query},
        http::{HeaderMap, StatusCode},
        response::{IntoResponse, Response},
        routing::{get, post},
    };
    use serde_json::json;

    use super::*;
    use crate::testing;

    type Params = HashMap<String, String>;

    async fn putio(token: &str) -> PutIo {
        let info = |headers: HeaderMap| async move {
            if headers["authorization"] != "Token tok" {
                let error = json!({ "error_message": "The server could not verify...", "error_type": "Unauthorized",
                                    "status": "ERROR", "status_code": 401 });
                return (StatusCode::UNAUTHORIZED, Json(error)).into_response();
            }
            Json(json!({ "status": "OK", "info": { "username": "me", "account_status": "active" } })).into_response()
        };
        let add = |Form(form): Form<Params>| async move {
            assert!(form["url"].starts_with("magnet:"));
            Json(json!({ "status": "OK", "transfer": { "id": 12, "status": "IN_QUEUE" } }))
        };
        let upload = |mut form: Multipart| async move {
            let part = form.next_field().await.unwrap().unwrap();
            assert_eq!((part.name(), part.file_name()), (Some("file"), Some("Show.torrent")));
            Json(json!({ "status": "OK", "transfer": { "id": 13, "status": "IN_QUEUE" } }))
        };
        let file = |id: u64, name: &str, kind: &str| json!({ "id": id, "name": name, "file_type": kind, "size": 5, "crc32": "cbf43926" });
        let folder = json!({ "status": "OK", "file": file(100, "Show", "FOLDER") });
        let video = json!({ "status": "OK", "file": file(101, "S01E01.mkv", "VIDEO") });
        let first = json!({ "status": "OK", "cursor": "next",
                            "files": [file(101, "S01E01.mkv", "VIDEO"), file(102, "Subs", "FOLDER")] });
        let second = json!({ "status": "OK", "cursor": null, "files": [file(103, "poster.jpg", "IMAGE")] });
        let subs = json!({ "status": "OK", "cursor": null, "files": [file(104, "en.srt", "TEXT")] });
        let list =
            |Query(query): Query<Params>| async move { Json(if query["parent_id"] == "100" { first } else { subs }) };
        let missing = || async {
            (StatusCode::NOT_FOUND, Json(json!({ "status": "ERROR", "error_message": "Not found" }))).into_response()
        };
        let transfer = json!({ "status": "OK", "transfer": { "id": 12, "status": "SEEDING", "file_id": 100 } });
        let app = Router::new()
            .route("/account/info", get(info))
            .route("/transfers/add", post(add))
            .route("/transfers/12", get(|| async { Json(transfer) }))
            .route("/transfers/99", get(missing))
            .route("/files/upload", post(upload))
            .route("/files/100", get(|| async { Json(folder) }))
            .route("/files/101", get(|| async { Json(video) }))
            .route("/files/101/url", get(|| async { Json(json!({ "status": "OK", "url": "https://s1.put.io/x" })) }))
            .route("/files/list", get(list))
            .route("/files/list/continue", post(|| async { Json::<Value>(second).into_response() as Response }));
        let base = testing::serve(app).await;
        let raw = api_key::encode(token);
        PutIo { api: base.clone(), upload: base, ..PutIo::from_credentials(&raw, testing::client()).unwrap() }
    }

    #[tokio::test]
    async fn follows_a_transfer_from_magnet_to_files() {
        let service = putio("tok").await;
        assert!(service.account_status().await.unwrap().premium);
        assert_eq!(service.add_magnet("magnet:?xt=urn:btih:abc").await.unwrap(), "12");
        assert_eq!(service.add_torrent("Show", vec![1]).await.unwrap(), "13");
        assert_eq!(service.transfer_status("12").await.unwrap().state, TransferState::Ready);

        let mut files = service.transfer_files("12").await.unwrap();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        let paths: Vec<_> = files.iter().map(|f| (f.path.as_str(), f.link.as_str())).collect();
        assert_eq!(
            paths,
            [
                ("Show/S01E01.mkv", "putio://101"),
                ("Show/Subs/en.srt", "putio://104"),
                ("Show/poster.jpg", "putio://103")
            ]
        );
        let unlocked = service.unlock("putio://101", None).await.unwrap();
        assert_eq!((unlocked.url.as_str(), unlocked.size), ("https://s1.put.io/x", Some(5)));
        assert_eq!(unlocked.hash.unwrap().to_string(), "crc32:cbf43926");

        assert!(matches!(service.unlock("https://1fichier.com/?abc", None).await, Err(DebridError::Unsupported)));
        assert!(matches!(service.transfer_status("99").await, Err(DebridError::LinkDown(_))));
        assert!(matches!(putio("bad").await.account_status().await, Err(DebridError::Auth(_))));
    }

    #[test]
    fn maps_states() {
        let state = |status: &str, file: Value| map_state(&json!({ "status": status, "file_id": file }));
        assert_eq!(state("COMPLETED", json!(1)), TransferState::Ready);
        assert_eq!(state("COMPLETED", json!(null)), TransferState::Processing);
        assert_eq!(state("DOWNLOADING", json!(null)), TransferState::Downloading);
        assert_eq!(state("WAITING_FOR_DOWNLOADER", json!(null)), TransferState::Queued);
        let failed = json!({ "status": "ERROR", "error_message": "No seeds", "percent_done": 42, "size": 10 });
        let status = transfer_status(&failed);
        assert_eq!(
            (status.state, status.status_text.as_str(), status.progress),
            (TransferState::Error, "No seeds", 0.42)
        );
        let waiting = transfer_status(&json!({ "status": "IN_QUEUE" }));
        assert_eq!(waiting.status_text, "in queue");
    }
}
