//! The catalogue: plugins of the repository (`plugins/catalog/`) that are not built in, read from
//! GitHub so that new ones and new versions do not wait for a release of Rustload.
//!
//! `index.json` describes them with the checksum of their file, `<id>.js` beside it. A test checks it
//! and writes it again with `UPDATE_CATALOG=1`.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use url::Url;

use super::{MAX_SOURCE, PluginError, Plugins, Text, manifest::is_valid_id};
use crate::{
    fetch::{DownloadClient, Reach, read_text_up_to},
    util::sha256_hex,
};

pub const CATALOG_URL: &str = "https://raw.githubusercontent.com/Rustload/rustload/main/plugins/catalog/index.json";

const FETCH_LIMIT: Duration = Duration::from_secs(15);
const MAX_INDEX: usize = 512 * 1024;
/// How long the index is kept before it is read again.
const FRESH: Duration = Duration::from_secs(3600);

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Index {
    pub plugins: Vec<CatalogEntry>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct CatalogEntry {
    pub id: String,
    pub name: Text,
    pub description: Text,
    pub version: String,
    pub homepage: Option<String>,
    /// Oldest Rustload that runs it, when some of those with a catalogue do not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<String>,
    pub sha256: String,
}

/// The index and when it was read.
pub type Cached = Option<(Instant, Vec<CatalogEntry>)>;

impl Plugins {
    /// The plugins of the catalogue this Rustload can run, by name.
    pub async fn catalog(&self, client: &DownloadClient) -> Result<Vec<CatalogEntry>, PluginError> {
        let mut cached = self.catalog.lock().await;
        if let Some((read, entries)) = &*cached
            && read.elapsed() < FRESH
        {
            return Ok(entries.clone());
        }
        match self.read_catalog(client).await {
            Ok(entries) => {
                *cached = Some((Instant::now(), entries.clone()));
                Ok(entries)
            }
            Err(error) => match &*cached {
                Some((_, entries)) => {
                    tracing::warn!("{error}");
                    Ok(entries.clone())
                }
                None => Err(error),
            },
        }
    }

    async fn read_catalog(&self, client: &DownloadClient) -> Result<Vec<CatalogEntry>, PluginError> {
        let text = fetch(client, &self.catalog_url, MAX_INDEX).await?;
        let index: Index = serde_json::from_str(&text).map_err(|error| unavailable(error.to_string()))?;
        let usable = |entry: &CatalogEntry| {
            let runs = entry.requires.as_ref().is_none_or(|version| !is_newer(version, env!("CARGO_PKG_VERSION")));
            is_valid_id(&entry.id) && runs
        };
        let mut entries: Vec<_> = index.plugins.into_iter().filter(usable).collect();
        entries.sort_by_key(|entry| entry.name.to_string().to_lowercase());
        Ok(entries)
    }

    /// The file of a plugin of the catalogue, as the index describes it.
    pub async fn download_from_catalog(&self, client: &DownloadClient, id: &str) -> Result<String, PluginError> {
        // Read again: the file may have changed since the list was shown.
        let entries = self.read_catalog(client).await?;
        let entry = entries.iter().find(|entry| entry.id == id).cloned().ok_or(PluginError::NotFound)?;
        *self.catalog.lock().await = Some((Instant::now(), entries));
        let url = Url::parse(&self.catalog_url).and_then(|index| index.join(&format!("{id}.js")));
        let url = url.map_err(|error| unavailable(error.to_string()))?;
        let source = fetch(client, url.as_str(), MAX_SOURCE).await?;
        if sha256_hex(&source) != entry.sha256 {
            return Err(unavailable(format!("the file of {id} is not the expected one, try again in a few minutes")));
        }
        Ok(source)
    }
}

fn unavailable(error: String) -> PluginError {
    PluginError::Catalog(format!("the catalogue is unavailable: {error}"))
}

async fn fetch(client: &DownloadClient, url: &str, max: usize) -> Result<String, PluginError> {
    let (response, _) = client
        .get(url, Default::default(), Reach::Any, Some(FETCH_LIMIT))
        .await
        .map_err(|error| unavailable(error.to_string()))?;
    if !response.status().is_success() {
        return Err(unavailable(format!("HTTP {}", response.status())));
    }
    read_text_up_to(response, max).await.map_err(|error| unavailable(error.to_string()))
}

/// Compares versions such as `1.10.0`, number by number.
pub fn is_newer(version: &str, than: &str) -> bool {
    let numbers = |version: &str| -> Vec<u64> {
        let release = version.split(['-', '+']).next().unwrap_or_default();
        release.split('.').map(|part| part.parse().unwrap_or(0)).collect()
    };
    let (mut version, mut than) = (numbers(version), numbers(than));
    let len = version.len().max(than.len());
    version.resize(len, 0);
    than.resize(len, 0);
    version > than
}
