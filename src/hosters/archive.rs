//! Internet Archive items (`/details/<item>`, `/download/<item>`), through the item metadata API —
//! <https://archive.org/developers/md-read.html>
//!
//! An item holds the files its author uploaded plus dozens the Archive derived from them
//! (thumbnails, spectrograms, lower qualities, indexes): only the first are listed, with the PDF
//! and EPUB versions made from scanned books. Any other file is reachable by its own link.

use async_trait::async_trait;
use percent_encoding::percent_decode_str;
use serde_json::Value;
use url::Url;

use super::{
    FolderEntry, FolderListing, Hoster, HosterError, HosterLink, append_path, recent::Recent, split_path, status_error,
};
use crate::{
    checksum::{FileHash, HashAlgo},
    fetch::read_json,
};

const SITE: &str = "https://archive.org";

pub struct InternetArchive {
    site: String,
    items: Recent<Value>,
}

impl Default for InternetArchive {
    fn default() -> Self {
        Self { site: SITE.into(), items: Recent::default() }
    }
}

impl InternetArchive {
    async fn item(&self, http: &reqwest::Client, id: &str) -> Result<std::sync::Arc<Value>, HosterError> {
        self.items
            .get(id, async {
                let response = http.get(format!("{}/metadata/{id}", self.site)).send().await?;
                if !response.status().is_success() {
                    return Err(status_error(response.status()));
                }
                let item: Value = read_json(response).await?;
                check_item(&item)?;
                Ok(item)
            })
            .await
    }

    fn file_url(&self, id: &str, path: &str) -> String {
        append_path(&format!("{}/download/{id}", self.site), path)
    }

    fn listing(&self, id: &str, item: &Value, folder: Option<&str>) -> Result<FolderListing, HosterError> {
        let mut restricted = false;
        let mut entries = Vec::new();
        for file in files(item) {
            let Some(path) = file["name"].as_str() else { continue };
            let inside = match folder {
                Some(folder) => path.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/')),
                None => is_content(file),
            };
            if !inside {
                continue;
            }
            if is_private(file) {
                restricted = true;
                continue;
            }
            let (rel_dir, name) = split_path(path);
            entries.push(FolderEntry {
                url: self.file_url(id, path),
                name: Some(name.to_owned()),
                size: size(file),
                rel_dir: rel_dir.to_owned(),
            });
        }
        if entries.is_empty() && restricted {
            return Err(HosterError::Offline("the files of this item are not public (lending library)".into()));
        }
        let title = item["metadata"]["title"].as_str().map(str::trim).filter(|title| !title.is_empty());
        Ok(FolderListing { name: Some(title.unwrap_or(id).to_owned()), entries })
    }
}

/// What a link points to.
#[derive(Debug, PartialEq)]
struct Target {
    id: String,
    /// Path inside the item.
    path: Option<String>,
    /// `/details/` links, whose path may be a position in the reader (`/page/n5/mode/2up`).
    page: bool,
}

fn parse(url: &Url) -> Option<Target> {
    if !matches!(url.host_str()?, "archive.org" | "www.archive.org") {
        return None;
    }
    let mut segments = url.path_segments()?.filter(|s| !s.is_empty());
    let page = match segments.next()? {
        "details" => true,
        "download" => false,
        _ => return None,
    };
    let id = segments.next()?;
    if !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
        return None;
    }
    let path = segments.map(|s| percent_decode_str(s).decode_utf8_lossy()).collect::<Vec<_>>().join("/");
    Some(Target { id: id.to_owned(), path: Some(path).filter(|p| !p.is_empty()), page })
}

/// Unknown items are answered with `{}`, withdrawn ones with `is_dark`.
fn check_item(item: &Value) -> Result<(), HosterError> {
    if item["is_dark"] == true {
        return Err(HosterError::Offline("this item was withdrawn from the Internet Archive".into()));
    }
    if item["metadata"].is_null() {
        return Err(HosterError::Offline("item not found".into()));
    }
    if item["metadata"]["mediatype"] == "collection" {
        return Err(HosterError::Failed("this is a collection: add the links of its items instead".into()));
    }
    Ok(())
}

fn files(item: &Value) -> impl Iterator<Item = &Value> {
    item["files"].as_array().into_iter().flatten()
}

fn file<'a>(item: &'a Value, path: &str) -> Option<&'a Value> {
    files(item).find(|file| file["name"] == path)
}

/// `private` files (books of the lending library, streams only...) answer 403.
fn is_private(file: &Value) -> bool {
    file["private"] == "true" || file["private"] == true
}

fn is_content(file: &Value) -> bool {
    let format = file["format"].as_str().unwrap_or_default();
    match file["source"].as_str() {
        Some("original") => file["name"] != "__ia_thumb.jpg",
        Some("derivative") => format.contains("PDF") || format.contains("EPUB"),
        _ => false,
    }
}

fn size(file: &Value) -> Option<u64> {
    file["size"].as_str().and_then(|size| size.parse().ok())
}

fn file_hash(file: &Value) -> Option<FileHash> {
    let digest = |key: &str, algo| file[key].as_str().and_then(|hash| FileHash::new(algo, hash));
    digest("sha1", HashAlgo::Sha1).or_else(|| digest("md5", HashAlgo::Md5))
}

#[async_trait]
impl Hoster for InternetArchive {
    fn name(&self) -> &'static str {
        "archive"
    }

    fn label(&self) -> &'static str {
        "Internet Archive"
    }

    fn matches(&self, url: &Url) -> bool {
        parse(url).is_some()
    }

    async fn expand(&self, http: &reqwest::Client, url: &Url) -> Result<Option<FolderListing>, HosterError> {
        let Some(target) = parse(url) else { return Ok(None) };
        let item = self.item(http, &target.id).await?;
        let Some(path) = &target.path else { return self.listing(&target.id, &item, None).map(Some) };
        if file(&item, path).is_some() {
            return Ok(None);
        }
        let folder = self.listing(&target.id, &item, Some(path))?;
        if !folder.entries.is_empty() {
            return Ok(Some(folder));
        }
        if target.page { self.listing(&target.id, &item, None).map(Some) } else { Ok(None) }
    }

    async fn resolve(&self, http: &reqwest::Client, url: &Url) -> Result<HosterLink, HosterError> {
        let target = parse(url).ok_or_else(|| HosterError::Failed("unrecognised Internet Archive link".into()))?;
        let item = self.item(http, &target.id).await?;
        let path = match &target.path {
            Some(path) if !target.page || file(&item, path).is_some() => path.clone(),
            // An item link added without expansion: take its first file.
            _ => files(&item)
                .find(|file| is_content(file) && !is_private(file))
                .and_then(|file| file["name"].as_str())
                .ok_or_else(|| HosterError::Offline("this item has no public file".into()))?
                .to_owned(),
        };
        let Some(file) = file(&item, &path) else {
            // The site also serves files inside archives (`/download/<item>/<file>.zip/<path>`),
            // which the metadata does not list.
            return Ok(HosterLink::direct(url.as_str()));
        };
        if is_private(file) {
            return Err(HosterError::Offline("this file is not public (lending library)".into()));
        }
        Ok(HosterLink {
            filename: Some(split_path(&path).1.to_owned()),
            size: size(file),
            hash: file_hash(file),
            ..HosterLink::direct(self.file_url(&target.id, &path))
        })
    }
}

#[cfg(test)]
mod tests {
    use axum::{Json, Router, routing::get};
    use serde_json::json;

    use super::*;
    use crate::testing;

    /// Extract of <https://archive.org/metadata/CC_1916_05_15_TheFloorwalker>, with a folder and a
    /// private file added.
    fn item() -> Value {
        json!({
            "created": 1791564840,
            "metadata": { "identifier": "floor", "title": "Charlie Chaplin's \"The Floorwalker\"", "mediatype": "movies" },
            "files": [
                { "name": "__ia_thumb.jpg", "source": "original", "format": "Item Tile", "size": "2395" },
                { "name": "floor.gif", "source": "derivative", "format": "Animated GIF", "size": "231652" },
                { "name": "floor walker.mpg", "source": "original", "format": "MPEG1", "size": "202383364",
                  "md5": "bcb734a177620d7d7bdd360560b510e7", "sha1": "b68eaa07280345c8318599fdedab9b0bda230394" },
                { "name": "extras/poster#1.png", "source": "original", "format": "PNG", "size": "12" },
                { "name": "floor.thumbs/floor_000001.jpg", "source": "derivative", "format": "Thumbnail", "size": "5329" },
                { "name": "booklet_text.pdf", "source": "derivative", "format": "Additional Text PDF", "size": "99" },
                { "name": "locked.pdf", "source": "original", "format": "Text PDF", "size": "1", "private": "true" },
                { "name": "floor_files.xml", "source": "metadata", "format": "Metadata", "md5": "x" }
            ]
        })
    }

    async fn archive() -> InternetArchive {
        let app = Router::new()
            .route("/metadata/floor", get(|| async { Json(item()) }))
            .route("/metadata/dark", get(|| async { Json(json!({ "is_dark": true, "created": 1 })) }))
            .route("/metadata/none", get(|| async { Json(json!({})) }));
        InternetArchive { site: testing::serve(app).await, items: Recent::default() }
    }

    #[test]
    fn parses_links() {
        let parsed = |url: &str| parse(&Url::parse(url).unwrap());
        let target =
            |path: Option<&str>, page| Some(Target { id: "a_b-1.2".into(), path: path.map(str::to_owned), page });
        assert_eq!(parsed("https://archive.org/details/a_b-1.2"), target(None, true));
        assert_eq!(
            parsed("https://www.archive.org/details/a_b-1.2/page/n5/mode/2up"),
            target(Some("page/n5/mode/2up"), true)
        );
        assert_eq!(
            parsed("https://archive.org/download/a_b-1.2/Disc%201/01.flac"),
            target(Some("Disc 1/01.flac"), false)
        );
        assert_eq!(parsed("https://archive.org/details/@someone"), None);
        assert_eq!(parsed("https://archive.org/search?query=x"), None);
        assert_eq!(parsed("https://web.archive.org/web/2020/https://example.com/"), None);
    }

    #[tokio::test]
    async fn lists_the_original_files_of_an_item() {
        let (archive, http) = (archive().await, testing::client());
        let expand = async |url: &str| archive.expand(&http, &Url::parse(url).unwrap()).await;
        let listing = expand("https://archive.org/details/floor").await.unwrap().unwrap();
        assert_eq!(listing.name.as_deref(), Some("Charlie Chaplin's \"The Floorwalker\""));
        let entries: Vec<_> =
            listing.entries.iter().map(|e| (e.rel_dir.as_str(), e.name.as_deref().unwrap(), e.size)).collect();
        assert_eq!(
            entries,
            [
                ("", "floor walker.mpg", Some(202_383_364)),
                ("extras", "poster#1.png", Some(12)),
                ("", "booklet_text.pdf", Some(99))
            ]
        );
        assert!(listing.entries[0].url.ends_with("/download/floor/floor%20walker.mpg"));
        assert!(listing.entries[1].url.ends_with("/download/floor/extras/poster%231.png"));

        // A position in the reader is not a file, a folder is.
        assert_eq!(expand("https://archive.org/details/floor/page/n5").await.unwrap().unwrap().entries.len(), 3);
        assert_eq!(expand("https://archive.org/download/floor/floor.thumbs").await.unwrap().unwrap().entries.len(), 1);
        assert_eq!(expand("https://archive.org/download/floor/floor.gif").await.unwrap(), None);
        assert!(matches!(expand("https://archive.org/details/dark").await, Err(HosterError::Offline(_))));
        assert!(
            matches!(expand("https://archive.org/details/none").await, Err(HosterError::Offline(m)) if m == "item not found")
        );
    }

    #[tokio::test]
    async fn resolves_files_with_their_hash() {
        let (archive, http) = (archive().await, testing::client());
        let resolve = async |url: &str| archive.resolve(&http, &Url::parse(url).unwrap()).await;
        let link = resolve("https://archive.org/download/floor/floor%20walker.mpg").await.unwrap();
        assert_eq!(link.filename.as_deref(), Some("floor walker.mpg"));
        assert_eq!(link.hash.unwrap().to_string(), "sha1:b68eaa07280345c8318599fdedab9b0bda230394");
        let first = resolve("https://archive.org/details/floor").await.unwrap();
        assert_eq!(first.filename.as_deref(), Some("floor walker.mpg"));
        let inside = "https://archive.org/download/floor/pack.zip/readme.txt";
        assert_eq!(resolve(inside).await.unwrap().url, inside);
        assert!(matches!(resolve("https://archive.org/download/floor/locked.pdf").await, Err(HosterError::Offline(_))));
    }
}
