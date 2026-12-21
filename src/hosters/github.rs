//! Files of GitHub releases, through the REST API —
//! <https://docs.github.com/en/rest/releases/releases>
//!
//! Links of single files work without the API, which only adds their size and SHA-256: they are
//! still downloaded when its hourly limit of anonymous requests (60) is reached.

use std::sync::Arc;

use async_trait::async_trait;
use percent_encoding::percent_decode_str;
use reqwest::header::ACCEPT;
use serde_json::Value;
use url::Url;

use super::{FolderEntry, FolderListing, Hoster, HosterError, HosterLink, append_path, recent::Recent, status_error};
use crate::{
    checksum::{FileHash, HashAlgo},
    fetch::read_json,
};

const API: &str = "https://api.github.com";

pub struct GitHub {
    api: String,
    releases: Recent<Value>,
}

impl Default for GitHub {
    fn default() -> Self {
        Self { api: API.into(), releases: Recent::default() }
    }
}

/// `tag` is `None` for the latest release, `file` for the page of the release.
#[derive(Debug, PartialEq)]
struct Target {
    owner: String,
    repo: String,
    tag: Option<String>,
    file: Option<String>,
}

fn parse(url: &Url) -> Option<Target> {
    if !matches!(url.host_str()?, "github.com" | "www.github.com") {
        return None;
    }
    let segments: Vec<String> = url
        .path_segments()?
        .filter(|s| !s.is_empty())
        .map(|s| percent_decode_str(s).decode_utf8_lossy().into_owned())
        .collect();
    let [owner, repo, releases, rest @ ..] = segments.as_slice() else { return None };
    if releases != "releases" {
        return None;
    }
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    // Tags may contain slashes.
    let (tag, file) = match rest.as_slice() {
        [] | ["latest"] => (None, None),
        ["latest", "download", file] => (None, Some(*file)),
        ["tag", tag @ ..] if !tag.is_empty() => (Some(tag.join("/")), None),
        ["download", tag @ .., file] if !tag.is_empty() => (Some(tag.join("/")), Some(*file)),
        _ => return None,
    };
    Some(Target { owner: owner.clone(), repo: repo.clone(), tag, file: file.map(str::to_owned) })
}

impl GitHub {
    async fn release(&self, http: &reqwest::Client, target: &Target) -> Result<Arc<Value>, HosterError> {
        let mut url = append_path(&self.api, &format!("repos/{}/{}/releases", target.owner, target.repo));
        match &target.tag {
            Some(tag) => {
                let mut parsed = Url::parse(&url).map_err(|e| HosterError::Failed(e.to_string()))?;
                if let Ok(mut segments) = parsed.path_segments_mut() {
                    segments.push("tags").push(tag);
                }
                url = parsed.into();
            }
            None => url.push_str("/latest"),
        }
        self.releases
            .get(&url, async {
                let response = http.get(&url).header(ACCEPT, "application/vnd.github+json").send().await?;
                match response.status().as_u16() {
                    200 => Ok(read_json(response).await?),
                    404 => Err(HosterError::Offline("release not found".into())),
                    403 | 429 => Err(HosterError::Temporary(
                        "GitHub's hourly limit of anonymous requests is reached, try again later".into(),
                    )),
                    _ => Err(status_error(response.status())),
                }
            })
            .await
    }
}

fn assets(release: &Value) -> impl Iterator<Item = &Value> {
    release["assets"].as_array().into_iter().flatten().filter(|asset| asset["state"] == "uploaded")
}

fn listing(repo: &str, release: &Value) -> FolderListing {
    let entries = assets(release)
        .filter_map(|asset| {
            Some(FolderEntry {
                url: asset["browser_download_url"].as_str()?.to_owned(),
                name: asset["name"].as_str().map(str::to_owned),
                size: asset["size"].as_u64(),
                rel_dir: String::new(),
            })
        })
        .collect();
    FolderListing { name: release["tag_name"].as_str().map(|tag| format!("{repo} {tag}")), entries }
}

/// `digest` is `sha256:<hex>`, null for files uploaded before June 2025.
fn asset_link(asset: &Value, url: &str) -> HosterLink {
    let digest = asset["digest"].as_str().and_then(|digest| digest.strip_prefix("sha256:"));
    HosterLink {
        filename: asset["name"].as_str().map(str::to_owned),
        size: asset["size"].as_u64(),
        hash: digest.and_then(|hash| FileHash::new(HashAlgo::Sha256, hash)),
        ..HosterLink::direct(url)
    }
}

#[async_trait]
impl Hoster for GitHub {
    fn name(&self) -> &'static str {
        "github"
    }

    fn label(&self) -> &'static str {
        "GitHub"
    }

    fn matches(&self, url: &Url) -> bool {
        parse(url).is_some()
    }

    async fn expand(&self, http: &reqwest::Client, url: &Url) -> Result<Option<FolderListing>, HosterError> {
        let Some(target) = parse(url).filter(|target| target.file.is_none()) else { return Ok(None) };
        let listing = listing(&target.repo, &*self.release(http, &target).await?);
        if listing.entries.is_empty() {
            return Err(HosterError::Offline("no file is attached to this release".into()));
        }
        Ok(Some(listing))
    }

    async fn resolve(&self, http: &reqwest::Client, url: &Url) -> Result<HosterLink, HosterError> {
        let target = parse(url).ok_or_else(|| HosterError::Failed("unrecognised GitHub link".into()))?;
        let release = self.release(http, &target).await;
        let Some(file) = &target.file else {
            // A release page added without expansion: take its first file.
            let release = release?;
            let asset = assets(&release).next();
            return asset
                .and_then(|asset| Some(asset_link(asset, asset["browser_download_url"].as_str()?)))
                .ok_or_else(|| HosterError::Offline("no file is attached to this release".into()));
        };
        let asset = release.as_ref().ok().and_then(|release| assets(release).find(|asset| asset["name"] == **file));
        Ok(asset.map_or_else(|| HosterLink::direct(url.as_str()), |asset| asset_link(asset, url.as_str())))
    }
}

#[cfg(test)]
mod tests {
    use axum::{Json, Router, http::StatusCode, routing::get};
    use serde_json::json;

    use super::*;
    use crate::testing;

    const SHA256: &str = "5c7f6f4e4a3be743b9e3bbf13f46a281e8441b8d921a4c4a55d639c0849b4949";

    fn target(tag: Option<&str>, file: Option<&str>) -> Option<Target> {
        let owned = |text: Option<&str>| text.map(str::to_owned);
        Some(Target { owner: "o".into(), repo: "r".into(), tag: owned(tag), file: owned(file) })
    }

    #[test]
    fn parses_release_links() {
        let parsed = |path: &str| parse(&Url::parse(&format!("https://github.com/{path}")).unwrap());
        assert_eq!(parsed("o/r/releases"), target(None, None));
        assert_eq!(parsed("o/r/releases/latest"), target(None, None));
        assert_eq!(parsed("o/r/releases/tag/v1.0"), target(Some("v1.0"), None));
        assert_eq!(parsed("o/r/releases/tag/app%2Fv1"), target(Some("app/v1"), None));
        assert_eq!(parsed("o/r/releases/download/app/v1/a%2Bb.zip"), target(Some("app/v1"), Some("a+b.zip")));
        assert_eq!(parsed("o/r/releases/latest/download/a.zip"), target(None, Some("a.zip")));
        assert_eq!(parsed("o/r/releases/new"), None);
        assert_eq!(parsed("o/r/archive/refs/tags/v1.zip"), None);
        assert_eq!(parse(&Url::parse("https://gist.github.com/o/r/releases").unwrap()), None);
    }

    /// Extract of <https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest>.
    async fn github() -> GitHub {
        let release = json!({
            "tag_name": "app/v1",
            "name": "App 1",
            "assets": [
                { "name": "SHA2-256SUMS", "size": 1595, "state": "uploaded", "digest": format!("sha256:{SHA256}"),
                  "browser_download_url": "https://github.com/o/r/releases/download/app/v1/SHA2-256SUMS" },
                { "name": "old.zip", "size": 7, "state": "uploaded", "digest": null,
                  "browser_download_url": "https://github.com/o/r/releases/download/app/v1/old.zip" },
                { "name": "broken.zip", "size": 0, "state": "starter", "digest": null,
                  "browser_download_url": "https://github.com/o/r/releases/download/app/v1/broken.zip" }
            ]
        });
        let app = Router::new()
            .route("/repos/o/r/releases/tags/{tag}", get(move || async move { Json(release) }))
            .route("/repos/o/busy/releases/latest", get(|| async { StatusCode::FORBIDDEN }))
            .route("/repos/o/empty/releases/latest", get(|| async { Json(json!({ "tag_name": "v1", "assets": [] })) }));
        GitHub { api: testing::serve(app).await, releases: Recent::default() }
    }

    #[tokio::test]
    async fn lists_and_resolves_release_files() {
        let (github, http) = (github().await, testing::client());
        let url = |path: &str| Url::parse(&format!("https://github.com/{path}")).unwrap();
        let listing = github.expand(&http, &url("o/r/releases/tag/app/v1")).await.unwrap().unwrap();
        assert_eq!(listing.name.as_deref(), Some("r app/v1"));
        let names: Vec<_> = listing.entries.iter().map(|e| (e.name.as_deref().unwrap(), e.size)).collect();
        assert_eq!(names, [("SHA2-256SUMS", Some(1595)), ("old.zip", Some(7))]);

        let link = github.resolve(&http, &Url::parse(&listing.entries[0].url).unwrap()).await.unwrap();
        assert_eq!((link.url.as_str(), link.size), (listing.entries[0].url.as_str(), Some(1595)));
        assert_eq!(link.hash.unwrap().to_string(), format!("sha256:{SHA256}"));

        // Files are downloaded without the API too.
        let file = url("o/busy/releases/latest/download/a.zip");
        assert_eq!(github.resolve(&http, &file).await.unwrap().url, file.as_str());
        assert!(matches!(github.expand(&http, &url("o/busy/releases")).await, Err(HosterError::Temporary(_))));
        assert!(matches!(github.expand(&http, &url("o/empty/releases")).await, Err(HosterError::Offline(_))));
        assert!(matches!(github.expand(&http, &url("o/gone/releases")).await, Err(HosterError::Offline(_))));
    }
}
