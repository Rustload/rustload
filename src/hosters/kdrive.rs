//! kDrive (Infomaniak) public shares (`https://kdrive.infomaniak.com/app/share/<drive>/<uuid>`),
//! through the API of its open-source official apps — <https://github.com/Infomaniak/android-kDrive>

use async_trait::async_trait;
use serde_json::Value;
use url::Url;

use super::{FolderEntry, FolderListing, Hoster, HosterError, HosterLink, host_is, status_error};
use crate::{fetch::read_json, util::join_relative};

const SITE: &str = "https://kdrive.infomaniak.com";
/// Items per page of a folder listing.
const PAGE_SIZE: &str = "200";
/// Folders explored in a share at most.
const MAX_FOLDERS: usize = 2000;

pub struct KDrive {
    site: String,
}

impl Default for KDrive {
    fn default() -> Self {
        Self { site: SITE.into() }
    }
}

#[derive(Debug, PartialEq)]
struct Share {
    drive: u64,
    uuid: String,
    /// A file or folder of the share (`/files/<id>`), else its root.
    file: Option<u64>,
}

/// `/app/share/<drive>/<uuid>[/files/<id>]`.
fn parse(url: &Url) -> Option<Share> {
    if !host_is(url, &["kdrive.infomaniak.com", "ksuite.infomaniak.com"]) {
        return None;
    }
    let mut segments = url.path_segments()?.skip_while(|s| *s != "share").skip(1);
    let drive = segments.next()?.parse().ok()?;
    let uuid = segments.next().filter(|id| !id.is_empty())?;
    if !uuid.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
        return None;
    }
    let file = if segments.next() == Some("files") { segments.next().and_then(|id| id.parse().ok()) } else { None };
    Some(Share { drive, uuid: uuid.to_owned(), file })
}

impl KDrive {
    async fn get(&self, http: &reqwest::Client, path: &str, query: &[(&str, &str)]) -> Result<Value, HosterError> {
        let response = http.get(format!("{}{path}", self.site)).query(query).send().await?;
        let status = response.status();
        match read_json::<Value>(response).await {
            Ok(body) if body["result"] == "success" => Ok(body),
            Ok(body) if body["error"]["code"].is_string() => Err(map_error(&body["error"])),
            _ => Err(status_error(status)),
        }
    }

    /// Description of the file or folder a link points to.
    async fn file(&self, http: &reqwest::Client, share: &Share) -> Result<Value, HosterError> {
        let Share { drive, uuid, .. } = share;
        let id = match share.file {
            Some(id) => id,
            None => {
                let init = self.get(http, &format!("/2/app/{drive}/share/{uuid}/init"), &[]).await?;
                let data = &init["data"];
                if data["access_blocked"] == true || data["capabilities"]["can_download"] == false {
                    return Err(HosterError::Failed("the owner of this share does not allow downloads".into()));
                }
                data["file_id"].as_u64().ok_or_else(|| HosterError::Failed("this share holds no file".into()))?
            }
        };
        let body = self.get(http, &format!("/3/app/{drive}/share/{uuid}/files/{id}"), &[]).await?;
        Ok(body["data"].clone())
    }

    async fn children(&self, http: &reqwest::Client, share: &Share, id: u64) -> Result<Vec<Value>, HosterError> {
        let path = format!("/3/app/{}/share/{}/files/{id}/files", share.drive, share.uuid);
        let mut children = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let mut query = vec![("limit", PAGE_SIZE), ("order_by", "name"), ("order", "asc")];
            if let Some(cursor) = &cursor {
                query.push(("cursor", cursor));
            }
            let body = self.get(http, &path, &query).await?;
            children.extend(body["data"].as_array().cloned().unwrap_or_default());
            let next = body["cursor"].as_str().filter(|_| body["has_more"] == true).map(str::to_owned);
            if next.is_none() || next == cursor {
                return Ok(children);
            }
            cursor = next;
        }
    }
}

fn map_error(error: &Value) -> HosterError {
    match error["code"].as_str().unwrap_or_default() {
        "link_is_not_valid" => HosterError::Offline("this share does not exist or has expired".into()),
        "object_not_found" => HosterError::Offline("file not found".into()),
        "password_not_valid" => HosterError::Failed("this share is password protected".into()),
        code => HosterError::Failed(format!("kDrive: {}", error["description"].as_str().unwrap_or(code))),
    }
}

#[async_trait]
impl Hoster for KDrive {
    fn name(&self) -> &'static str {
        "kdrive"
    }

    fn label(&self) -> &'static str {
        "kDrive"
    }

    fn matches(&self, url: &Url) -> bool {
        parse(url).is_some()
    }

    async fn expand(&self, http: &reqwest::Client, url: &Url) -> Result<Option<FolderListing>, HosterError> {
        let Some(share) = parse(url) else { return Ok(None) };
        let root = self.file(http, &share).await?;
        let Some(root_id) = root["id"].as_u64().filter(|_| root["type"] == "dir") else { return Ok(None) };
        let mut entries = Vec::new();
        let mut pending = vec![(root_id, String::new())];
        let mut explored = 0;
        while let Some((folder, prefix)) = pending.pop() {
            explored += 1;
            if explored > MAX_FOLDERS {
                return Err(HosterError::Failed(format!("this share has more than {MAX_FOLDERS} folders")));
            }
            for item in self.children(http, &share, folder).await? {
                let (Some(id), Some(name)) = (item["id"].as_u64(), item["name"].as_str()) else { continue };
                if item["type"] == "dir" {
                    pending.push((id, join_relative(&prefix, name)));
                } else {
                    entries.push(FolderEntry {
                        url: format!("{SITE}/app/share/{}/{}/files/{id}", share.drive, share.uuid),
                        name: Some(name.to_owned()),
                        size: item["size"].as_u64(),
                        rel_dir: prefix.clone(),
                    });
                }
            }
        }
        Ok(Some(FolderListing { name: root["name"].as_str().map(str::to_owned), entries }))
    }

    async fn resolve(&self, http: &reqwest::Client, url: &Url) -> Result<HosterLink, HosterError> {
        let share = parse(url).ok_or_else(|| HosterError::Failed("unrecognised kDrive link".into()))?;
        let file = self.file(http, &share).await?;
        let id = file["id"].as_u64().filter(|_| file["type"] != "dir");
        let id =
            id.ok_or_else(|| HosterError::Failed("this link leads to a folder that could not be listed".into()))?;
        Ok(HosterLink {
            filename: file["name"].as_str().map(str::to_owned),
            size: file["size"].as_u64(),
            ..HosterLink::direct(format!(
                "{}/2/app/{}/share/{}/files/{id}/download",
                self.site, share.drive, share.uuid
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use axum::{Json, Router, extract::RawQuery, http::StatusCode, routing::get};
    use serde_json::json;

    use super::*;
    use crate::testing;

    fn url(path: &str) -> Url {
        Url::parse(&format!("https://kdrive.infomaniak.com/app/share/{path}")).unwrap()
    }

    #[test]
    fn parses_links() {
        let share = |file| Some(Share { drive: 12, uuid: "ab-cd".into(), file });
        assert_eq!(parse(&url("12/ab-cd")), share(None));
        assert_eq!(parse(&url("12/ab-cd/files/34")), share(Some(34)));
        let suite = Url::parse("https://ksuite.infomaniak.com/all/kdrive/app/share/12/ab-cd").unwrap();
        assert_eq!(parse(&suite), share(None));
        assert_eq!(parse(&Url::parse("https://kdrive.infomaniak.com/app/drive/12/files/3").unwrap()), None);
        assert_eq!(parse(&Url::parse("https://example.com/app/share/12/ab-cd").unwrap()), None);
    }

    /// Answers with the fields of the real ones that matter, and some that do not.
    async fn kdrive() -> KDrive {
        let ok = |data: Value| Json(json!({ "result": "success", "data": data, "cursor": null, "has_more": false }));
        let init = |file_id: u64, can_download: bool| {
            json!({ "url": "https://kdrive.infomaniak.com/app/share/12/ab-cd", "file_id": file_id, "right": "public",
                    "valid_until": null, "capabilities": { "can_download": can_download }, "access_blocked": false })
        };
        let root = json!({ "id": 50, "name": "SVT-VP9", "type": "dir", "status": "ok" });
        let video = json!({ "id": 51, "name": "vid.mp4", "type": "file", "size": 273720740 });
        let page = move |RawQuery(query): RawQuery| async move {
            // Two pages.
            if query.unwrap().contains("cursor=next") {
                ok(json!([{ "id": 60, "name": "sub", "type": "dir", "color": null }]))
            } else {
                Json(json!({ "result": "success", "cursor": "next", "has_more": true,
                             "data": [{ "id": 51, "name": "vid.mp4", "type": "file", "size": 273720740 }] }))
            }
        };
        let invalid =
            Json(json!({ "result": "error", "error": { "code": "link_is_not_valid", "description": "..." } }));
        let app = Router::new()
            .route("/2/app/12/share/ab-cd/init", get(move || async move { ok(init(50, true)) }))
            .route("/2/app/12/share/view-only/init", get(move || async move { ok(init(50, false)) }))
            .route("/2/app/12/share/gone/init", get(move || async move { (StatusCode::NOT_FOUND, invalid) }))
            .route("/3/app/12/share/ab-cd/files/50", get(move || async move { ok(root) }))
            .route("/3/app/12/share/ab-cd/files/51", get(move || async move { ok(video) }))
            .route("/3/app/12/share/ab-cd/files/50/files", get(page))
            .route(
                "/3/app/12/share/ab-cd/files/60/files",
                get(move || async move { ok(json!([{ "id": 61, "name": "a.txt", "type": "file", "size": 3 }])) }),
            );
        KDrive { site: testing::serve(app).await }
    }

    #[tokio::test]
    async fn lists_folders_and_resolves_files() {
        let (kdrive, http) = (kdrive().await, testing::client());
        let listing = kdrive.expand(&http, &url("12/ab-cd")).await.unwrap().unwrap();
        assert_eq!(listing.name.as_deref(), Some("SVT-VP9"));
        let entries: Vec<_> =
            listing.entries.iter().map(|e| (e.rel_dir.as_str(), e.name.as_deref().unwrap(), e.size)).collect();
        assert_eq!(entries, [("", "vid.mp4", Some(273_720_740)), ("sub", "a.txt", Some(3))]);

        let entry = Url::parse(&listing.entries[0].url).unwrap();
        assert_eq!(kdrive.expand(&http, &entry).await.unwrap(), None);
        let link = kdrive.resolve(&http, &entry).await.unwrap();
        assert_eq!((link.filename.as_deref(), link.size), (Some("vid.mp4"), Some(273_720_740)));
        assert!(link.url.ends_with("/2/app/12/share/ab-cd/files/51/download"));
    }

    #[tokio::test]
    async fn explains_refused_shares() {
        let (kdrive, http) = (kdrive().await, testing::client());
        assert!(matches!(kdrive.expand(&http, &url("12/gone")).await, Err(HosterError::Offline(_))));
        assert!(matches!(kdrive.expand(&http, &url("12/view-only")).await, Err(HosterError::Failed(_))));
        assert!(
            matches!(map_error(&json!({ "code": "password_not_valid" })), HosterError::Failed(m) if m.contains("password"))
        );
    }
}
