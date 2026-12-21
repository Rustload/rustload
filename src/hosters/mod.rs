//! Built-in hoster plugins.
//!
//! A plugin turns a share link into a direct download (`resolve`) and can expand folder links
//! into their files (`expand`). Plugins are used when no debrid account handles the host; they
//! never touch the downloaded bytes themselves, except through an optional [`Decryptor`] applied
//! by the transfer engine (Mega files are encrypted).

mod archive;
mod dropbox;
mod gdrive;
mod github;
mod gofile;
mod kdrive;
mod mediafire;
mod mega;
mod nextcloud;
mod pcloud;
mod pixeldrain;
mod recent;
mod swisstransfer;

use std::{
    ops::Deref,
    sync::{Arc, RwLock},
};

use async_trait::async_trait;
use reqwest::header::HeaderMap;
use url::Url;

use crate::{
    checksum::FileHash,
    fetch::{BodyError, Reach},
    util::host_matches,
};

/// Decrypts file content in place; `offset` is the position of `data` in the file.
pub trait Decryptor: Send + Sync {
    fn apply(&self, offset: u64, data: &mut [u8]);
}

/// A direct download produced by a plugin.
pub struct HosterLink {
    pub url: String,
    pub filename: Option<String>,
    pub size: Option<u64>,
    pub headers: HeaderMap,
    pub decryptor: Option<Arc<dyn Decryptor>>,
    /// Addresses the download may lead to.
    pub reach: Reach,
    /// Digest of the file, when the hoster publishes one (checked after the download).
    pub hash: Option<FileHash>,
}

impl HosterLink {
    fn direct(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            filename: None,
            size: None,
            headers: HeaderMap::new(),
            decryptor: None,
            reach: Reach::Public,
            hash: None,
        }
    }

    /// The link given back as it is: the page is not one of the hoster after all.
    pub fn is_unchanged(&self, url: &Url) -> bool {
        self.url == url.as_str() && self.filename.is_none() && self.headers.is_empty() && self.decryptor.is_none()
    }
}

/// Name and size of a file, without a download link.
#[derive(Debug, Clone, PartialEq)]
pub struct FileInfo {
    pub name: String,
    pub size: Option<u64>,
}

/// Content of a folder link.
#[derive(Debug, Clone, PartialEq)]
pub struct FolderListing {
    /// Name of the shared folder, used as package name when known.
    pub name: Option<String>,
    pub entries: Vec<FolderEntry>,
}

/// A file found inside a folder link.
#[derive(Debug, Clone, PartialEq)]
pub struct FolderEntry {
    pub url: String,
    pub name: Option<String>,
    pub size: Option<u64>,
    /// Sub-folder inside the shared folder, `/`-separated, empty at the top level.
    pub rel_dir: String,
}

#[derive(Debug, thiserror::Error)]
pub enum HosterError {
    #[error("file not available: {0}")]
    Offline(String),
    #[error("{0}")]
    Temporary(String),
    #[error("{0}")]
    Failed(String),
}

impl From<reqwest::Error> for HosterError {
    fn from(error: reqwest::Error) -> Self {
        Self::Temporary(format!("network error: {}", error.without_url()))
    }
}

impl From<BodyError> for HosterError {
    fn from(error: BodyError) -> Self {
        Self::Temporary(format!("network error: {error}"))
    }
}

/// Maps a non-success HTTP status of a hoster page or API.
fn status_error(status: reqwest::StatusCode) -> HosterError {
    let status = status.as_u16();
    match status {
        404 | 410 => HosterError::Offline(format!("file not found on the server (HTTP {status})")),
        429 | 503 => HosterError::Temporary(format!("the server is busy (HTTP {status})")),
        500..=599 => HosterError::Temporary(format!("server error (HTTP {status})")),
        _ => HosterError::Failed(format!("unexpected server response (HTTP {status})")),
    }
}

#[async_trait]
pub trait Hoster: Send + Sync {
    fn name(&self) -> &str;
    /// Name shown to users, the plugin name by default.
    fn label(&self) -> &str {
        self.name()
    }
    fn matches(&self, url: &Url) -> bool;
    /// Addresses the plugin's requests may lead to: `Any` for software people host themselves,
    /// maybe on the local network.
    fn reach(&self) -> Reach {
        Reach::Public
    }
    /// `Some(files)` when `url` is a folder or collection, `None` for a single file.
    async fn expand(&self, _http: &reqwest::Client, _url: &Url) -> Result<Option<FolderListing>, HosterError> {
        Ok(None)
    }
    /// Name and size for link checks, for hosters that count or restrict the creation of download
    /// links; `None` leaves the check to `resolve`.
    async fn info(&self, _http: &reqwest::Client, _url: &Url) -> Result<Option<FileInfo>, HosterError> {
        Ok(None)
    }
    async fn resolve(&self, http: &reqwest::Client, url: &Url) -> Result<HosterLink, HosterError>;
}

/// Hosters of the user's plugins (`crate::plugins`), which change while Rustload runs.
pub type PluginHosters = Arc<RwLock<Vec<Arc<dyn Hoster>>>>;

pub struct Hosters {
    plugins: Vec<Box<dyn Hoster>>,
    /// Tried after the built-in ones that know the domain of a link.
    pub added: PluginHosters,
}

/// A hoster handling a link.
pub enum Found<'a> {
    Builtin(&'a dyn Hoster),
    Added(Arc<dyn Hoster>),
}

impl<'a> Deref for Found<'a> {
    type Target = dyn Hoster + 'a;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Builtin(hoster) => *hoster,
            Self::Added(hoster) => hoster.as_ref(),
        }
    }
}

impl Default for Hosters {
    fn default() -> Self {
        Self {
            plugins: vec![
                Box::new(mega::Mega),
                Box::new(gdrive::GoogleDrive),
                Box::new(dropbox::Dropbox),
                Box::new(mediafire::MediaFire),
                Box::new(pixeldrain::Pixeldrain),
                Box::new(gofile::Gofile::default()),
                Box::new(swisstransfer::SwissTransfer::default()),
                Box::new(kdrive::KDrive::default()),
                Box::new(pcloud::PCloud::default()),
                Box::new(archive::InternetArchive::default()),
                Box::new(github::GitHub::default()),
                // Recognised by the shape of the link, on any domain: last.
                Box::new(nextcloud::Nextcloud::default()),
            ],
            added: PluginHosters::default(),
        }
    }
}

impl Hosters {
    pub fn find(&self, url: &str) -> Option<Found<'_>> {
        let url = Url::parse(url).ok()?;
        let builtin = self.plugins.iter().find(|p| p.matches(&url)).map(|p| p.as_ref());
        // One matching the shape of links on any domain leaves its turn to the user's plugins.
        if let Some(hoster) = builtin.filter(|hoster| hoster.reach() == Reach::Public) {
            return Some(Found::Builtin(hoster));
        }
        let added = self.added.read().expect("poisoned").iter().find(|p| p.matches(&url)).cloned();
        added.map(Found::Added).or(builtin.map(Found::Builtin))
    }
}

/// `true` if `url`'s host is one of `domains` or one of their sub-domains.
fn host_is(url: &Url, domains: &[&str]) -> bool {
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    domains.iter().any(|domain| host_matches(&host, domain))
}

/// First path segment after `prefix`, e.g. `/file/d/<id>/view` with prefix `d` → `<id>`.
fn segment_after<'a>(url: &'a Url, prefix: &str) -> Option<&'a str> {
    let mut segments = url.path_segments()?;
    segments.by_ref().find(|s| *s == prefix)?;
    segments.next().filter(|s| !s.is_empty())
}

/// Value of a query parameter.
fn query(url: &Url, name: &str) -> Option<String> {
    url.query_pairs().find(|(key, _)| key == name).map(|(_, value)| value.into_owned()).filter(|v| !v.is_empty())
}

/// `base` followed by a decoded, `/`-separated path.
fn append_path(base: &str, path: &str) -> String {
    let Ok(mut url) = Url::parse(base) else { return base.to_owned() };
    if let Ok(mut segments) = url.path_segments_mut() {
        segments.pop_if_empty().extend(path.split('/').filter(|part| !part.is_empty()));
    }
    url.into()
}

/// `dir/sub/name` → (`dir/sub`, `name`).
fn split_path(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_plugins_by_url() {
        let hosters = Hosters::default();
        let name = |url: &str| hosters.find(url).map(|h| &*h.name().to_owned().leak());
        assert_eq!(name("https://mega.nz/file/abc#key"), Some("mega"));
        assert_eq!(name("https://drive.google.com/file/d/xyz/view"), Some("gdrive"));
        assert_eq!(name("https://www.dropbox.com/s/abc/file.zip?dl=0"), Some("dropbox"));
        assert_eq!(name("https://www.mediafire.com/file/abc/file.zip/file"), Some("mediafire"));
        assert_eq!(name("https://pixeldrain.com/u/abc"), Some("pixeldrain"));
        assert_eq!(name("https://gofile.io/d/abc"), Some("gofile"));
        assert_eq!(name("https://swisstransfer.infomaniak.com/dl/01a27e48-9bc9"), Some("swisstransfer"));
        assert_eq!(name("https://kdrive.infomaniak.com/app/share/12/ab-cd"), Some("kdrive"));
        assert_eq!(name("https://u.pcloud.link/publink/show?code=XZabc"), Some("pcloud"));
        assert_eq!(name("https://archive.org/details/some_item"), Some("archive"));
        assert_eq!(name("https://github.com/o/r/releases/tag/v1"), Some("github"));
        assert_eq!(name("https://cloud.example.com/s/kFy9Lek5sm928xP"), Some("nextcloud"));
        assert_eq!(name("https://www.dropbox.com/s/kFy9Lek5sm928xP"), Some("dropbox"));
        assert_eq!(name("https://github.com/o/r"), None);
        assert_eq!(name("https://example.com/file.zip"), None);
    }

    #[test]
    fn reads_path_segments() {
        let url = Url::parse("https://drive.google.com/file/d/ID123/view?usp=sharing").unwrap();
        assert_eq!(segment_after(&url, "d"), Some("ID123"));
        assert!(host_is(&url, &["google.com"]));
        assert_eq!(query(&url, "usp").as_deref(), Some("sharing"));
        assert_eq!(append_path("https://a.b/c/", "d e/f#.txt"), "https://a.b/c/d%20e/f%23.txt");
        assert_eq!(split_path("a/b/c.txt"), ("a/b", "c.txt"));
        assert_eq!(split_path("c.txt"), ("", "c.txt"));
    }
}
