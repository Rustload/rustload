//! SwissTransfer links (`https://swisstransfer.infomaniak.com/dl/<id>`), through the API of its
//! open-source official apps — <https://github.com/Infomaniak/multiplatform-SwissTransfer>
//!
//! Transfers can be limited to a number of downloads: checks only read their description.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use url::Url;

use super::{
    FileInfo, FolderEntry, FolderListing, Hoster, HosterError, HosterLink, host_is, query, recent::Recent,
    segment_after, split_path, status_error,
};
use crate::fetch::read_json;

const SITE: &str = "https://swisstransfer.infomaniak.com";

pub struct SwissTransfer {
    site: String,
    transfers: Recent<Value>,
}

impl Default for SwissTransfer {
    fn default() -> Self {
        Self { site: SITE.into(), transfers: Recent::default() }
    }
}

impl SwissTransfer {
    async fn transfer(&self, http: &reqwest::Client, id: &str) -> Result<Arc<Value>, HosterError> {
        self.transfers
            .get(id, async {
                let url = format!("{}/api/1/links/{id}", self.site);
                let response = http.get(url).query(&[("with", "transfer")]).send().await?;
                let status = response.status();
                match read_json::<Value>(response).await {
                    Ok(body) if body["result"] == "success" => Ok(body["data"].clone()),
                    Ok(body) if body["error"]["code"].is_string() => Err(map_error(&body["error"])),
                    _ => Err(status_error(status)),
                }
            })
            .await
    }

    /// The file of the link (`?file=<id>`, as added by `expand`), else the first one.
    async fn file(&self, http: &reqwest::Client, url: &Url) -> Result<(String, Value), HosterError> {
        let id = link_id(url).ok_or_else(|| HosterError::Failed("unrecognised SwissTransfer link".into()))?;
        let transfer = self.transfer(http, id).await?;
        let wanted = query(url, "file");
        let file = files(&transfer)
            .find(|file| wanted.as_deref().is_none_or(|wanted| file["id"] == wanted))
            .ok_or_else(|| HosterError::Offline("file not found in this transfer".into()))?;
        Ok((id.to_owned(), file.clone()))
    }
}

fn link_id(url: &Url) -> Option<&str> {
    segment_after(url, "dl").filter(|id| id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

fn files(transfer: &Value) -> impl Iterator<Item = &Value> {
    transfer["transfer"]["files"].as_array().into_iter().flatten()
}

fn listing(id: &str, transfer: &Value) -> FolderListing {
    let entries = files(transfer)
        .filter_map(|file| {
            let (rel_dir, name) = split_path(file["path"].as_str()?);
            Some(FolderEntry {
                url: format!("{SITE}/dl/{id}?file={}", file["id"].as_str()?),
                name: Some(name.to_owned()),
                size: file["size"].as_u64(),
                rel_dir: rel_dir.to_owned(),
            })
        })
        .collect();
    let title = transfer["transfer"]["title"].as_str().map(str::trim).filter(|title| !title.is_empty());
    FolderListing { name: title.map(str::to_owned), entries }
}

fn map_error(error: &Value) -> HosterError {
    let offline = |message: &str| HosterError::Offline(message.into());
    match error["code"].as_str().unwrap_or_default() {
        "object_not_found" => offline("transfer not found"),
        "transfer_expired" => offline("this transfer has expired"),
        "transfer_cancelled" => offline("this transfer was cancelled by its sender"),
        "transfer_virus_detected" => offline("SwissTransfer found a virus in this transfer"),
        "download_limit_reached" => offline("this transfer reached its download limit"),
        "transfer_scan_virus_pending" => {
            HosterError::Temporary("SwissTransfer is still checking this transfer for viruses".into())
        }
        "access_denied" | "invalid_password" => HosterError::Failed("this transfer is password protected".into()),
        code => HosterError::Failed(format!("SwissTransfer: {}", error["description"].as_str().unwrap_or(code))),
    }
}

#[async_trait]
impl Hoster for SwissTransfer {
    fn name(&self) -> &'static str {
        "swisstransfer"
    }

    fn label(&self) -> &'static str {
        "SwissTransfer"
    }

    fn matches(&self, url: &Url) -> bool {
        host_is(url, &["swisstransfer.infomaniak.com", "swisstransfer.com"]) && link_id(url).is_some()
    }

    async fn expand(&self, http: &reqwest::Client, url: &Url) -> Result<Option<FolderListing>, HosterError> {
        let Some(id) = link_id(url).filter(|_| query(url, "file").is_none()) else { return Ok(None) };
        Ok(Some(listing(id, &*self.transfer(http, id).await?)))
    }

    async fn info(&self, http: &reqwest::Client, url: &Url) -> Result<Option<FileInfo>, HosterError> {
        let (_, file) = self.file(http, url).await?;
        let name = file["path"].as_str().map(|path| split_path(path).1.to_owned());
        Ok(name.map(|name| FileInfo { name, size: file["size"].as_u64() }))
    }

    async fn resolve(&self, http: &reqwest::Client, url: &Url) -> Result<HosterLink, HosterError> {
        let (id, file) = self.file(http, url).await?;
        let file_id = file["id"].as_str().unwrap_or_default();
        Ok(HosterLink {
            filename: file["path"].as_str().map(|path| split_path(path).1.to_owned()),
            size: file["size"].as_u64(),
            ..HosterLink::direct(format!("{}/api/1/links/{id}/files/{file_id}?redirect=true", self.site))
        })
    }
}

#[cfg(test)]
mod tests {
    use axum::{Json, Router, http::StatusCode, routing::get};
    use serde_json::json;

    use super::*;
    use crate::testing;

    async fn swisstransfer() -> SwissTransfer {
        let transfer = json!({ "result": "success", "data": {
            "id": "01a2-link",
            "report_url": "https://infomaniak.com/de/report_abuse",
            "transfer": {
                "id": "01a2-transfer", "sender": "", "title": "Holidays", "message": "", "language": "de",
                "total_size": 30, "created_at": 1797415017, "expires_at": 1800007200,
                "files": [
                    { "id": "f1", "path": "VID_1.mp4", "size": 10, "chunk_size": 52428800, "mime_type": "video/mp4" },
                    { "id": "f2", "path": "photos/été 1.jpg", "size": 20, "chunk_size": 52428800, "mime_type": "image/jpeg" }
                ],
                "account_id": null
            }
        }});
        let error = |code: &str| {
            let body = json!({ "result": "error", "error": { "code": code, "description": "Description" } });
            move || async move { (StatusCode::NOT_FOUND, Json(body)) }
        };
        let app = Router::new()
            .route("/api/1/links/01a2-link", get(|| async { Json(transfer) }))
            .route("/api/1/links/gone", get(error("object_not_found")))
            .route("/api/1/links/locked", get(error("access_denied")));
        SwissTransfer { site: testing::serve(app).await, transfers: Recent::default() }
    }

    fn url(link: &str) -> Url {
        Url::parse(&format!("https://swisstransfer.infomaniak.com/dl/{link}")).unwrap()
    }

    #[test]
    fn recognises_links() {
        let swisstransfer = SwissTransfer::default();
        assert!(swisstransfer.matches(&url("01a27e48-9bc9-7916-b18c-a1a30bc81b26")));
        assert!(swisstransfer.matches(&Url::parse("https://www.swisstransfer.com/dl/01a27e48").unwrap()));
        assert!(!swisstransfer.matches(&Url::parse("https://www.swisstransfer.com/en").unwrap()));
        assert!(!swisstransfer.matches(&Url::parse("https://www.infomaniak.com/dl/01a27e48").unwrap()));
    }

    #[tokio::test]
    async fn lists_and_resolves_files() {
        let (swisstransfer, http) = (swisstransfer().await, testing::client());
        let listing = swisstransfer.expand(&http, &url("01a2-link")).await.unwrap().unwrap();
        assert_eq!(listing.name.as_deref(), Some("Holidays"));
        assert_eq!(
            listing.entries[1],
            FolderEntry {
                url: url("01a2-link?file=f2").into(),
                name: Some("été 1.jpg".into()),
                size: Some(20),
                rel_dir: "photos".into()
            }
        );
        let entry = url("01a2-link?file=f2");
        assert_eq!(swisstransfer.expand(&http, &entry).await.unwrap(), None);
        let info = swisstransfer.info(&http, &entry).await.unwrap();
        assert_eq!(info, Some(FileInfo { name: "été 1.jpg".into(), size: Some(20) }));
        let link = swisstransfer.resolve(&http, &entry).await.unwrap();
        assert!(link.url.ends_with("/api/1/links/01a2-link/files/f2?redirect=true"));
        assert!(matches!(swisstransfer.resolve(&http, &url("01a2-link?file=f9")).await, Err(HosterError::Offline(_))));
    }

    #[tokio::test]
    async fn explains_errors() {
        let (swisstransfer, http) = (swisstransfer().await, testing::client());
        let gone = swisstransfer.expand(&http, &url("gone")).await;
        assert!(matches!(gone, Err(HosterError::Offline(m)) if m == "transfer not found"));
        let locked = swisstransfer.expand(&http, &url("locked")).await;
        assert!(matches!(locked, Err(HosterError::Failed(m)) if m == "this transfer is password protected"));
        let pending = map_error(&json!({ "code": "transfer_scan_virus_pending" }));
        assert!(matches!(pending, HosterError::Temporary(_)));
    }
}
