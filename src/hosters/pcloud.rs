//! pCloud public links, through the public API —
//! <https://docs.pcloud.com/methods/public_links/showpublink.html>
//!
//! pCloud asks not to create download links for files that will not be downloaded: checks only read
//! the description of the link.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use url::Url;

use super::{
    FileInfo, FolderEntry, FolderListing, Hoster, HosterError, HosterLink, host_is, query, recent::Recent, status_error,
};
use crate::{fetch::read_json, util::join_relative};

/// Accounts live in one of two regions, each with its own API and link codes.
const US: &str = "https://api.pcloud.com";
const EU: &str = "https://eapi.pcloud.com";

/// `result` of an unknown code.
const INVALID_CODE: i64 = 7001;

pub struct PCloud {
    us: String,
    eu: String,
    /// Region of a code and what it links to.
    links: Recent<(String, Value)>,
}

impl Default for PCloud {
    fn default() -> Self {
        Self { us: US.into(), eu: EU.into(), links: Recent::default() }
    }
}

/// Code of `https://u.pcloud.link/publink/show?code=<code>` and of the older
/// `https://my.pcloud.com/#page=publink&code=<code>`.
fn code(url: &Url) -> Option<String> {
    if !host_is(url, &["pcloud.link", "pcloud.com"]) {
        return None;
    }
    let from_fragment = || {
        let fragment = url.fragment().filter(|f| f.contains("page=publink"))?;
        url::form_urlencoded::parse(fragment.as_bytes()).find(|(key, _)| key == "code").map(|(_, v)| v.into_owned())
    };
    let code = if url.path().starts_with("/publink/") { query(url, "code") } else { from_fragment() }?;
    (!code.is_empty() && code.chars().all(|c| c.is_ascii_alphanumeric())).then_some(code)
}

fn file_id(url: &Url) -> Option<u64> {
    query(url, "fileid")?.parse().ok()
}

/// `{ "result": 0, ... }`, or `{ "result": <code>, "error": "..." }`.
async fn call(http: &reqwest::Client, url: String, query: &[(&str, &str)]) -> Result<Value, HosterError> {
    let response = http.get(url).query(query).send().await?;
    if !response.status().is_success() {
        return Err(status_error(response.status()));
    }
    Ok(read_json(response).await?)
}

fn check(body: Value) -> Result<Value, HosterError> {
    let message = || body["error"].as_str().unwrap_or("unknown error").to_owned();
    match body["result"].as_i64().unwrap_or(-1) {
        0 => Ok(body),
        // Unknown, deleted or expired link, or file gone from the folder.
        INVALID_CODE | 7002 | 7004 | 2009 => Err(HosterError::Offline(message())),
        // Too many requests, no server available, traffic or download limit of the link.
        4000 | 5002 | 7005 | 7006 => Err(HosterError::Temporary(message())),
        _ => Err(HosterError::Failed(format!("pCloud: {}", message()))),
    }
}

impl PCloud {
    async fn link(&self, http: &reqwest::Client, url: &Url, code: &str) -> Result<Arc<(String, Value)>, HosterError> {
        // `e.pcloud.link`, `e1.pcloud.link`: Europe.
        let european = url.host_str().is_some_and(|host| host.starts_with('e'));
        let regions = if european { [&self.eu, &self.us] } else { [&self.us, &self.eu] };
        self.links
            .get(code, async {
                let mut region = regions[0];
                let mut body = call(http, format!("{region}/showpublink"), &[("code", code)]).await?;
                if body["result"] == INVALID_CODE {
                    region = regions[1];
                    body = call(http, format!("{region}/showpublink"), &[("code", code)]).await?;
                }
                let body = check(body)?;
                if body["candownload"] == false {
                    return Err(HosterError::Failed("the owner of this link does not allow downloads".into()));
                }
                Ok((region.clone(), body["metadata"].clone()))
            })
            .await
    }
}

/// Files of a folder and its sub-folders, `contents` being recursive.
fn collect(folder: &Value, prefix: &str, link: &Url, entries: &mut Vec<FolderEntry>) {
    for item in folder["contents"].as_array().into_iter().flatten() {
        let Some(name) = item["name"].as_str() else { continue };
        if item["isfolder"] == true {
            collect(item, &join_relative(prefix, name), link, entries);
        } else if let Some(id) = item["fileid"].as_u64() {
            let mut url = link.clone();
            url.query_pairs_mut().append_pair("fileid", &id.to_string());
            entries.push(FolderEntry {
                url: url.into(),
                name: Some(name.to_owned()),
                size: item["size"].as_u64(),
                rel_dir: prefix.to_owned(),
            });
        }
    }
}

fn find_file(item: &Value, id: Option<u64>) -> Option<&Value> {
    if item["isfolder"] == true {
        return item["contents"].as_array()?.iter().find_map(|child| find_file(child, id));
    }
    id.is_none_or(|id| item["fileid"].as_u64() == Some(id)).then_some(item)
}

fn unrecognised() -> HosterError {
    HosterError::Failed("unrecognised pCloud link".into())
}

fn missing() -> HosterError {
    HosterError::Offline("file not found in this link".into())
}

#[async_trait]
impl Hoster for PCloud {
    fn name(&self) -> &'static str {
        "pcloud"
    }

    fn label(&self) -> &'static str {
        "pCloud"
    }

    fn matches(&self, url: &Url) -> bool {
        code(url).is_some()
    }

    async fn expand(&self, http: &reqwest::Client, url: &Url) -> Result<Option<FolderListing>, HosterError> {
        let Some(code) = code(url).filter(|_| file_id(url).is_none()) else { return Ok(None) };
        let link = self.link(http, url, &code).await?;
        let (_, root) = &*link;
        if root["isfolder"] != true {
            return Ok(None);
        }
        let mut page = url.clone();
        page.set_fragment(None);
        page.set_path("/publink/show");
        page.query_pairs_mut().clear().append_pair("code", &code);
        let mut entries = Vec::new();
        collect(root, "", &page, &mut entries);
        Ok(Some(FolderListing { name: root["name"].as_str().map(str::to_owned), entries }))
    }

    async fn info(&self, http: &reqwest::Client, url: &Url) -> Result<Option<FileInfo>, HosterError> {
        let code = code(url).ok_or_else(unrecognised)?;
        let link = self.link(http, url, &code).await?;
        let file = find_file(&link.1, file_id(url)).ok_or_else(missing)?;
        Ok(file["name"].as_str().map(|name| FileInfo { name: name.to_owned(), size: file["size"].as_u64() }))
    }

    async fn resolve(&self, http: &reqwest::Client, url: &Url) -> Result<HosterLink, HosterError> {
        let code = code(url).ok_or_else(unrecognised)?;
        let link = self.link(http, url, &code).await?;
        let (region, root) = &*link;
        let file = find_file(root, file_id(url)).ok_or_else(missing)?;
        let id = file["fileid"].as_u64().ok_or_else(missing)?.to_string();
        let query = [("code", code.as_str()), ("fileid", &id), ("forcedownload", "1")];
        let download = check(call(http, format!("{region}/getpublinkdownload"), &query).await?)?;
        let (Some(host), Some(path)) = (download["hosts"][0].as_str(), download["path"].as_str()) else {
            return Err(HosterError::Temporary("pCloud returned no download link".into()));
        };
        Ok(HosterLink {
            filename: file["name"].as_str().map(str::to_owned),
            size: file["size"].as_u64(),
            ..HosterLink::direct(format!("https://{host}{path}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use axum::{Json, Router, extract::Query, routing::get};
    use serde_json::json;

    use super::*;
    use crate::testing;

    fn url(link: &str) -> Url {
        Url::parse(link).unwrap()
    }

    #[test]
    fn reads_codes() {
        let read = |link: &str| code(&url(link));
        assert_eq!(read("https://u.pcloud.link/publink/show?code=XZabc").as_deref(), Some("XZabc"));
        assert_eq!(read("https://my.pcloud.com/#page=publink&code=XZabc").as_deref(), Some("XZabc"));
        assert_eq!(read("https://my.pcloud.com/publink/show?lang=fr&code=XZabc").as_deref(), Some("XZabc"));
        assert_eq!(read("https://my.pcloud.com/#page=filemanager"), None);
        assert_eq!(read("https://www.pcloud.com/help?code=1"), None);
        assert_eq!(read("https://example.com/publink/show?code=XZabc"), None);
    }

    type Params = Query<HashMap<String, String>>;

    /// Both regions: `folder` is a European link, `deleted` an American one.
    async fn pcloud() -> PCloud {
        let answer = |code: &str, european: bool| match (code, european) {
            ("folder", true) => json!({ "result": 0, "candownload": true, "metadata": {
                "name": "PerfectViewer", "isfolder": true, "folderid": 16071253837u64, "contents": [
                    { "name": "a.apk", "isfolder": false, "fileid": 47346859693u64, "hash": 10761901579640008214u64, "size": 1605901 },
                    { "name": "sub", "isfolder": true, "folderid": 2, "contents": [
                        { "name": "b.txt", "isfolder": false, "fileid": 7, "size": 3 }
                    ]}
                ]
            }}),
            ("private", false) => json!({ "result": 0, "candownload": false, "metadata": {} }),
            ("deleted", false) => json!({ "result": 7002, "error": "This link is deleted by the owner." }),
            _ => json!({ "result": 7001, "error": "Invalid link 'code'." }),
        };
        let region = |european: bool| {
            let show = move |Query(params): Params| async move { Json(answer(&params["code"], european)) };
            let download = |Query(params): Params| async move {
                let path = format!("/hash/{}.bin", params["fileid"]);
                Json(json!({ "result": 0, "path": path, "hosts": ["edef7.pcloud.com", "evc336.pcloud.com"] }))
            };
            Router::new().route("/showpublink", get(show)).route("/getpublinkdownload", get(download))
        };
        PCloud {
            us: testing::serve(region(false)).await,
            eu: testing::serve(region(true)).await,
            links: Recent::default(),
        }
    }

    #[tokio::test]
    async fn lists_and_resolves_in_the_right_region() {
        let (pcloud, http) = (pcloud().await, testing::client());
        let listing =
            pcloud.expand(&http, &url("https://my.pcloud.com/#page=publink&code=folder")).await.unwrap().unwrap();
        assert_eq!(listing.name.as_deref(), Some("PerfectViewer"));
        assert_eq!(
            listing.entries[1],
            FolderEntry {
                url: "https://my.pcloud.com/publink/show?code=folder&fileid=7".into(),
                name: Some("b.txt".into()),
                size: Some(3),
                rel_dir: "sub".into()
            }
        );
        let entry = url(&listing.entries[1].url);
        assert_eq!(pcloud.expand(&http, &entry).await.unwrap(), None);
        let info = pcloud.info(&http, &entry).await.unwrap();
        assert_eq!(info, Some(FileInfo { name: "b.txt".into(), size: Some(3) }));
        let link = pcloud.resolve(&http, &entry).await.unwrap();
        assert_eq!((link.url.as_str(), link.size), ("https://edef7.pcloud.com/hash/7.bin", Some(3)));
    }

    #[tokio::test]
    async fn explains_errors() {
        let (pcloud, http) = (pcloud().await, testing::client());
        let expand = async |code: &str| {
            pcloud.expand(&http, &url(&format!("https://u.pcloud.link/publink/show?code={code}"))).await
        };
        assert!(matches!(expand("deleted").await, Err(HosterError::Offline(m)) if m.contains("deleted")));
        assert!(matches!(expand("unknown").await, Err(HosterError::Offline(_))));
        assert!(matches!(expand("private").await, Err(HosterError::Failed(_))));
        assert!(matches!(check(json!({ "result": 7005 })), Err(HosterError::Temporary(_))));
    }
}
