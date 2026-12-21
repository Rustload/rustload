//! Public shares of Nextcloud and ownCloud servers, on any domain, read over WebDAV —
//! <https://docs.nextcloud.com/server/latest/user_manual/en/files/access_webdav.html>
//!
//! A link is recognised by its shape (`/s/<token>`), then by the `status.php` page every such
//! server has: when it is missing, the link is downloaded as is. People host these servers
//! themselves, often at home, so they may be on the local network.

use std::sync::OnceLock;

use async_trait::async_trait;
use base64::{Engine as _, prelude::BASE64_STANDARD};
use percent_encoding::percent_decode_str;
use regex::Regex;
use reqwest::{
    Method,
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue, LOCATION},
};
use serde_json::Value;
use url::Url;

use super::{
    FolderEntry, FolderListing, Hoster, HosterError, HosterLink, append_path, query, recent::Recent, split_path,
    status_error,
};
use crate::{
    fetch::{Reach, read_json, read_text},
    util::{decode_entities, join_relative},
};

/// Length of the tokens both servers generate.
const TOKEN_LEN: usize = 15;
/// Folders explored in a share at most.
const MAX_FOLDERS: usize = 2000;
const PROPFIND: &str = r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getcontentlength/><d:displayname/></d:prop></d:propfind>"#;

#[derive(Default)]
pub struct Nextcloud {
    /// Where the shares were found; `None` when the server is neither Nextcloud nor ownCloud.
    roots: Recent<Option<Root>>,
}

#[derive(Debug, PartialEq)]
struct Share {
    /// Address of the server, sub-path included, without a trailing slash.
    base: String,
    token: String,
    /// Path inside the share, of a folder or (`&files=`) of a file.
    path: String,
}

/// `[/index.php]/s/<token>[/download]`. Any token is accepted after `index.php`; the short form is
/// also used by other sites, so only tokens that look generated are.
fn parse(url: &Url) -> Option<Share> {
    static SHARE: OnceLock<Regex> = OnceLock::new();
    let share = SHARE.get_or_init(|| {
        Regex::new(r"^(.*?)(/index\.php)?/s/([A-Za-z0-9_-]+)(?:/download|/authenticate/\w+)?/?$").expect("valid regex")
    });
    let captures = share.captures(url.path())?;
    let token = &captures[3];
    let generated = token.len() == TOKEN_LEN && token.chars().all(|c| c.is_ascii_alphanumeric());
    if !matches!(url.scheme(), "http" | "https") || !(generated || captures.get(2).is_some()) {
        return None;
    }
    let mut base = url.clone();
    base.set_path(&captures[1]);
    base.set_query(None);
    base.set_fragment(None);
    let folder = query(url, "path").or_else(|| query(url, "dir")).unwrap_or_default();
    let path = join_relative(folder.trim_matches('/'), query(url, "files").unwrap_or_default().trim_matches('/'));
    Some(Share {
        base: base.as_str().trim_end_matches('/').to_owned(),
        token: token.to_owned(),
        path: path.trim_matches('/').to_owned(),
    })
}

impl Share {
    /// The link of the web interface that downloads the share: the file, or a ZIP of the folder.
    fn download_url(&self) -> String {
        format!("{}/index.php/s/{}/download", self.base, self.token)
    }
}

/// WebDAV address of a share.
#[derive(Debug, Clone)]
struct Root {
    url: String,
    /// Older servers take the token as a user name instead of in the address.
    auth: Option<HeaderValue>,
}

impl Root {
    /// In the order they are tried: Nextcloud 29 and later, then the older one of both.
    fn candidates(share: &Share) -> [Self; 2] {
        let Share { base, token, .. } = share;
        let auth = BASE64_STANDARD.encode(format!("{token}:"));
        [
            Self { url: format!("{base}/public.php/dav/files/{token}"), auth: None },
            Self {
                url: format!("{base}/public.php/webdav"),
                auth: HeaderValue::from_str(&format!("Basic {auth}")).ok(),
            },
        ]
    }

    fn headers(&self) -> HeaderMap {
        self.auth.iter().map(|auth| (AUTHORIZATION, auth.clone())).collect()
    }
}

/// A file or folder of a WebDAV answer.
#[derive(Debug, PartialEq)]
struct Item {
    /// Path from the root of the share, empty for the root itself.
    path: String,
    name: Option<String>,
    folder: bool,
    size: Option<u64>,
}

impl Nextcloud {
    /// Finds where the server gives access to a share.
    async fn root(&self, http: &reqwest::Client, share: &Share) -> Result<Option<Root>, HosterError> {
        let key = format!("{} {}", share.base, share.token);
        let root = self.roots.get(&key, async {
            if !is_server(http, &share.base).await? {
                return Ok(None);
            }
            for root in Root::candidates(share) {
                match list(http, &root, "", 0).await {
                    Ok(_) => return Ok(Some(root)),
                    Err(ListError::Missing) => {}
                    Err(error) => return Err(explain(http, share, error).await?),
                }
            }
            Err(gone())
        });
        Ok(root.await?.as_ref().clone())
    }

    /// The file or folder the link points to, `None` when the server is something else.
    async fn target(&self, http: &reqwest::Client, share: &Share) -> Result<Option<(Root, Item)>, HosterError> {
        let Some(root) = self.root(http, share).await? else { return Ok(None) };
        let item = list(http, &root, &share.path, 0).await?.into_iter().next();
        let item = item.ok_or_else(|| HosterError::Offline("file not found in this share".into()))?;
        Ok(Some((root, item)))
    }
}

/// Whether `base` is a Nextcloud or ownCloud server: `status.php` describes its version.
async fn is_server(http: &reqwest::Client, base: &str) -> Result<bool, HosterError> {
    let response = http.get(format!("{base}/status.php")).send().await?;
    if !response.status().is_success() {
        return Ok(false);
    }
    let status: Value = read_json(response).await.unwrap_or(Value::Null);
    if status["maintenance"] == true {
        return Err(HosterError::Temporary("the server is in maintenance".into()));
    }
    if let Some(product @ ("Infinite Scale" | "OpenCloud")) = status["product"].as_str() {
        return Err(HosterError::Failed(format!("public links of {product} servers are not supported")));
    }
    Ok(status["installed"] == true && status["versionstring"].is_string())
}

fn gone() -> HosterError {
    HosterError::Offline("this share does not exist or has expired".into())
}

/// Servers answer the same to a missing password and to an unknown share, or with a server error:
/// the page of the share tells which.
async fn explain(http: &reqwest::Client, share: &Share, error: ListError) -> Result<HosterError, HosterError> {
    let page = http.get(format!("{}/index.php/s/{}", share.base, share.token)).send().await?;
    Ok(match error {
        _ if page.status().as_u16() == 404 => gone(),
        ListError::Denied => HosterError::Failed("this share is password protected".into()),
        error => error.into(),
    })
}

enum ListError {
    Denied,
    Missing,
    Failed(HosterError),
}

impl From<ListError> for HosterError {
    fn from(error: ListError) -> Self {
        match error {
            ListError::Denied => Self::Failed("the server refuses access to this share".into()),
            ListError::Missing => Self::Offline("file not found in this share".into()),
            ListError::Failed(error) => error,
        }
    }
}

/// Describes `path` (depth 0), or `path` and what it holds (depth 1).
async fn list(http: &reqwest::Client, root: &Root, path: &str, depth: u8) -> Result<Vec<Item>, ListError> {
    let method = Method::from_bytes(b"PROPFIND").expect("valid method");
    let failed = |error: HosterError| ListError::Failed(error);
    let response = http
        .request(method, format!("{}/", append_path(&root.url, path)))
        .headers(root.headers())
        .header("Depth", u32::from(depth))
        .header("X-Requested-With", "XMLHttpRequest")
        .header(CONTENT_TYPE, "application/xml")
        .body(PROPFIND)
        .send()
        .await
        .map_err(|error| failed(error.into()))?;
    let status = response.status();
    match status.as_u16() {
        207 => {}
        401 | 403 => return Err(ListError::Denied),
        429 | 500..=599 => return Err(failed(status_error(status))),
        _ => return Err(ListError::Missing),
    }
    let body = read_text(response).await.map_err(|error| failed(error.into()))?;
    Ok(parse_items(&body, &root.url))
}

/// Reads `<d:response>` elements, whatever the prefix of the `DAV:` namespace.
fn parse_items(xml: &str, root: &str) -> Vec<Item> {
    static RESPONSE: OnceLock<[Regex; 5]> = OnceLock::new();
    let [response, href, size, name, folder] = RESPONSE.get_or_init(|| {
        [
            r"(?s)<(?:\w+:)?response[ >].*?</(?:\w+:)?response>",
            r"<(?:\w+:)?href>\s*([^<]+?)\s*</",
            r"<(?:\w+:)?getcontentlength>\s*(\d+)\s*</",
            r"<(?:\w+:)?displayname>([^<]+)</",
            r"<(?:\w+:)?collection\s*/?>",
        ]
        .map(|pattern| Regex::new(pattern).expect("valid regex"))
    });
    let decoded_path = |url: &Url| {
        let path = url.path().trim_matches('/');
        percent_decode_str(path).decode_utf8_lossy().into_owned()
    };
    let Ok(root) = Url::parse(root) else { return Vec::new() };
    let root_path = decoded_path(&root);
    let text = |regex: &Regex, element: &str| {
        regex.captures(element).map(|c| decode_entities(c.get(1).map_or("", |m| m.as_str())).into_owned())
    };
    response
        .find_iter(xml)
        .filter_map(|element| {
            let element = element.as_str();
            let path = decoded_path(&root.join(&text(href, element)?).ok()?);
            let path = path.strip_prefix(&root_path)?.trim_start_matches('/').to_owned();
            Some(Item {
                path,
                name: text(name, element),
                folder: folder.is_match(element),
                size: text(size, element).and_then(|size| size.parse().ok()),
            })
        })
        .collect()
}

fn last_name(path: &str) -> Option<&str> {
    Some(split_path(path).1).filter(|name| !name.is_empty())
}

/// Link of a file listed in a folder: its WebDAV address when it works on its own.
fn entry_url(share: &Share, root: &Root, path: &str) -> String {
    if root.auth.is_none() {
        return append_path(&root.url, path);
    }
    let (folder, name) = split_path(path);
    let Ok(mut url) = Url::parse(&share.download_url()) else { return share.download_url() };
    url.query_pairs_mut().append_pair("path", &format!("/{folder}")).append_pair("files", name);
    url.into()
}

#[async_trait]
impl Hoster for Nextcloud {
    fn name(&self) -> &'static str {
        "nextcloud"
    }

    fn label(&self) -> &'static str {
        "Nextcloud / ownCloud"
    }

    fn matches(&self, url: &Url) -> bool {
        parse(url).is_some()
    }

    fn reach(&self) -> Reach {
        Reach::Any
    }

    async fn expand(&self, http: &reqwest::Client, url: &Url) -> Result<Option<FolderListing>, HosterError> {
        let Some(share) = canonical(http, url).await? else { return Ok(None) };
        let Some((root, target)) = self.target(http, &share).await? else { return Ok(None) };
        if !target.folder {
            return Ok(None);
        }
        let mut entries = Vec::new();
        let mut pending = vec![target.path.clone()];
        let mut explored = 0;
        while let Some(folder) = pending.pop() {
            explored += 1;
            if explored > MAX_FOLDERS {
                return Err(HosterError::Failed(format!("this share has more than {MAX_FOLDERS} folders")));
            }
            for item in list(http, &root, &folder, 1).await? {
                if item.path == folder {
                    continue;
                }
                if item.folder {
                    pending.push(item.path);
                    continue;
                }
                let (dir, name) = split_path(&item.path);
                entries.push(FolderEntry {
                    url: entry_url(&share, &root, &item.path),
                    name: Some(name.to_owned()),
                    size: item.size,
                    rel_dir: dir.strip_prefix(target.path.as_str()).unwrap_or(dir).trim_matches('/').to_owned(),
                });
            }
        }
        // Some servers name the root of a share after its token.
        let name = last_name(&target.path).map(str::to_owned).or(target.name).filter(|name| *name != share.token);
        Ok(Some(FolderListing { name, entries }))
    }

    async fn resolve(&self, http: &reqwest::Client, url: &Url) -> Result<HosterLink, HosterError> {
        let Some(share) = canonical(http, url).await? else { return Ok(HosterLink::direct(url.as_str())) };
        let Some((root, target)) = self.target(http, &share).await? else {
            return Ok(HosterLink::direct(url.as_str()));
        };
        if target.path.is_empty() {
            // A single file, or a folder added without expansion, which comes as a ZIP.
            let filename = target.name.filter(|_| !target.folder);
            return Ok(HosterLink {
                filename,
                size: target.size,
                reach: self.reach(),
                ..HosterLink::direct(share.download_url())
            });
        }
        if target.folder {
            return Err(HosterError::Failed("this link leads to a folder that could not be listed".into()));
        }
        Ok(HosterLink {
            filename: last_name(&target.path).map(str::to_owned),
            size: target.size,
            headers: root.headers(),
            reach: self.reach(),
            ..HosterLink::direct(append_path(&root.url, &target.path))
        })
    }
}

/// The share of a link, at the address its server redirects to: many answer `http://` links with
/// their `https://` address, which the client leaves to follow.
async fn canonical(http: &reqwest::Client, url: &Url) -> Result<Option<Share>, HosterError> {
    let Some(mut share) = parse(url) else { return Ok(None) };
    if url.scheme() == "http" {
        let status = format!("{}/status.php", share.base);
        let response = http.get(&status).send().await?;
        let location = response.headers().get(LOCATION).and_then(|location| location.to_str().ok());
        if let Some(target) = location.and_then(|location| Url::parse(location).ok())
            && target.scheme() == "https"
            && target.host_str() == url.host_str()
            && let Some(base) = target.as_str().strip_suffix("/status.php")
        {
            share.base = base.to_owned();
        }
    }
    Ok(Some(share))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::{
        Json, Router,
        extract::{Request, State},
        http::StatusCode,
        response::{IntoResponse, Response},
    };
    use serde_json::json;

    use super::*;
    use crate::testing;

    const TOKEN: &str = "YggdBLfdninEJX9";

    fn share(base: &str, token: &str, path: &str) -> Option<Share> {
        Some(Share { base: base.into(), token: token.into(), path: path.into() })
    }

    #[test]
    fn recognises_shares_by_their_shape() {
        let parsed = |url: &str| parse(&Url::parse(url).unwrap());
        assert_eq!(parsed("https://a.org/s/YggdBLfdninEJX9"), share("https://a.org", TOKEN, ""));
        assert_eq!(parsed("https://a.org/s/YggdBLfdninEJX9/download"), share("https://a.org", TOKEN, ""));
        assert_eq!(
            parsed("https://a.org:8443/cloud/index.php/s/holidays?path=%2FAlbum%201&files=b.jpg"),
            share("https://a.org:8443/cloud", "holidays", "Album 1/b.jpg")
        );
        assert_eq!(parsed("https://a.org/s/YggdBLfdninEJX9?dir=/2023"), share("https://a.org", TOKEN, "2023"));
        assert_eq!(parsed("https://a.org/s/holidays"), None);
        assert_eq!(parsed("https://a.org/s/YggdBLfdninEJX9/other"), None);
        assert_eq!(parsed("https://a.org/files/YggdBLfdninEJX9"), None);
    }

    /// Extract of the answer of a Nextcloud 31 server.
    #[test]
    fn parses_webdav_answers() {
        let xml = r#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:" xmlns:s="http://sabredav.org/ns" xmlns:oc="http://owncloud.org/ns"><d:response><d:href>/public.php/dav/files/YggdBLfdninEJX9/2023-05/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype><d:displayname>2023-05</d:displayname></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat><d:propstat><d:prop><d:getcontentlength/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat></d:response><d:response><d:href>/public.php/dav/files/YggdBLfdninEJX9/2023-05/A%20%26%20B%c3%a9.zip</d:href><d:propstat><d:prop><d:resourcetype/><d:getcontentlength>22078</d:getcontentlength><d:displayname>A &amp; Bé.zip</d:displayname></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#;
        let items = parse_items(xml, "https://a.org/public.php/dav/files/YggdBLfdninEJX9");
        let folder = Item { path: "2023-05".into(), name: Some("2023-05".into()), folder: true, size: None };
        let name = "A & Bé.zip".to_owned();
        let file = Item { path: format!("2023-05/{name}"), name: Some(name), folder: false, size: Some(22078) };
        assert_eq!(items, [folder, file]);

        // Another prefix, absolute addresses.
        let xml = "<D:response><D:href>http://b.org/dav/x.txt</D:href><D:getcontentlength>3</D:getcontentlength></D:response>";
        assert_eq!(parse_items(xml, "http://b.org/dav")[0].path, "x.txt");
    }

    /// A share holding `a.txt` and `sub/b c.txt`, at the WebDAV address `dav`.
    struct Fake {
        dav: &'static str,
        authorization: Option<&'static str>,
    }

    async fn answer(State(server): State<Arc<Fake>>, request: Request) -> Response {
        let path = request.uri().path().trim_end_matches('/').to_owned();
        if path == "/status.php" {
            return Json(json!({ "installed": true, "maintenance": false, "versionstring": "31.0.4" })).into_response();
        }
        if path.ends_with("/index.php/s/LockedLockedLoc") {
            return StatusCode::SEE_OTHER.into_response();
        }
        let Some(inside) = path.strip_prefix(server.dav).filter(|_| request.method() == "PROPFIND") else {
            return StatusCode::NOT_FOUND.into_response();
        };
        if request.headers().get("authorization").map(|v| v.to_str().unwrap()) != server.authorization {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        let folder = |path: &str| {
            format!(
                "<d:response><d:href>{}{path}/</d:href><d:resourcetype><d:collection/></d:resourcetype></d:response>",
                server.dav
            )
        };
        let file = |path: &str| {
            format!(
                "<d:response><d:href>{}{path}</d:href><d:resourcetype/><d:getcontentlength>5</d:getcontentlength></d:response>",
                server.dav
            )
        };
        let deep = request.headers()["depth"] == "1";
        let items = match inside {
            "" if deep => vec![folder(""), file("/a.txt"), folder("/sub")],
            "" => vec![folder("")],
            "/sub" if deep => vec![folder("/sub"), file("/sub/b%20c.txt")],
            "/sub" => vec![folder("/sub")],
            "/sub/b%20c.txt" => vec![file("/sub/b%20c.txt")],
            _ => return StatusCode::NOT_FOUND.into_response(),
        };
        (StatusCode::MULTI_STATUS, format!("<d:multistatus>{}</d:multistatus>", items.concat())).into_response()
    }

    async fn serve(dav: &'static str, authorization: Option<&'static str>) -> String {
        let state = Arc::new(Fake { dav, authorization });
        testing::serve(Router::new().fallback(answer).with_state(state)).await
    }

    #[tokio::test]
    async fn lists_shares_over_the_current_address() {
        let base = serve("/public.php/dav/files/YggdBLfdninEJX9", None).await;
        let (nextcloud, http) = (Nextcloud::default(), testing::client());
        let expand = async |link: String| nextcloud.expand(&http, &Url::parse(&link).unwrap()).await;
        let listing = expand(format!("{base}/s/{TOKEN}")).await.unwrap().unwrap();
        let entry = |url: &str, name: &str, dir: &str| FolderEntry {
            url: format!("{base}/public.php/dav/files/{TOKEN}/{url}"),
            name: Some(name.into()),
            size: Some(5),
            rel_dir: dir.into(),
        };
        assert_eq!(listing.entries, [entry("a.txt", "a.txt", ""), entry("sub/b%20c.txt", "b c.txt", "sub")]);

        let sub = expand(format!("{base}/s/{TOKEN}?dir=/sub")).await.unwrap().unwrap();
        assert_eq!((sub.name.as_deref(), sub.entries.len()), (Some("sub"), 1));
        assert_eq!(sub.entries[0].rel_dir, "");
        assert!(matches!(expand(format!("{base}/s/{TOKEN}?dir=/gone")).await, Err(HosterError::Offline(_))));
        assert!(matches!(expand(format!("{base}/s/AAAAAAAAAAAAAAA")).await, Err(HosterError::Offline(_))));
    }

    #[tokio::test]
    async fn uses_the_token_as_user_on_older_servers() {
        let authorization = "Basic WWdnZEJMZmRuaW5FSlg5Og==";
        let base = serve("/public.php/webdav", Some(authorization)).await;
        let (nextcloud, http) = (Nextcloud::default(), testing::client());
        let share = Url::parse(&format!("{base}/s/{TOKEN}")).unwrap();
        let listing = nextcloud.expand(&http, &share).await.unwrap().unwrap();
        let entry = Url::parse(&listing.entries[1].url).unwrap();
        assert_eq!(entry.as_str(), format!("{base}/index.php/s/{TOKEN}/download?path=%2Fsub&files=b+c.txt"));

        assert_eq!(nextcloud.expand(&http, &entry).await.unwrap(), None);
        let link = nextcloud.resolve(&http, &entry).await.unwrap();
        assert_eq!(link.url, format!("{base}/public.php/webdav/sub/b%20c.txt"));
        assert_eq!((link.filename.as_deref(), link.size), (Some("b c.txt"), Some(5)));
        assert_eq!(link.headers[AUTHORIZATION], authorization);
    }

    #[tokio::test]
    async fn tells_protected_shares_and_other_sites() {
        let http = testing::client();
        let base = serve("/public.php/dav/files/YggdBLfdninEJX9", Some("Basic password")).await;
        let link = Url::parse(&format!("{base}/s/{TOKEN}")).unwrap();
        // The page of the share is missing: it does not exist.
        assert!(matches!(Nextcloud::default().expand(&http, &link).await, Err(HosterError::Offline(_))));
        let base = serve("/public.php/dav/files/LockedLockedLoc", Some("Basic password")).await;
        let link = Url::parse(&format!("{base}/s/LockedLockedLoc")).unwrap();
        let error = Nextcloud::default().expand(&http, &link).await;
        assert!(matches!(error, Err(HosterError::Failed(m)) if m.contains("password")));

        let site = testing::serve(Router::new().route("/s/{id}", axum::routing::get(|| async { "file" }))).await;
        let link = Url::parse(&format!("{site}/s/{TOKEN}")).unwrap();
        assert_eq!(Nextcloud::default().expand(&http, &link).await.unwrap(), None);
        assert_eq!(Nextcloud::default().resolve(&http, &link).await.unwrap().url, link.as_str());
    }
}
