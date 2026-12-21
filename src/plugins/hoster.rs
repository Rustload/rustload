//! A plugin with `matches` and `resolve`, as the engine sees any other hoster.

use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;
use regex::Regex;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use url::Url;

use super::{Prepared, RUN_LIMIT, Runner, network::header_map};
use crate::{
    fetch::Reach,
    hosters::{FolderEntry, FolderListing, Hoster, HosterError, HosterLink},
};

pub struct PluginHoster {
    pub runner: Arc<Runner>,
    pub plugin: Prepared,
    pub label: String,
    pub patterns: Vec<Regex>,
    pub expands: bool,
}

#[derive(Deserialize)]
struct Link {
    url: String,
    filename: Option<String>,
    size: Option<u64>,
    #[serde(default)]
    headers: HashMap<String, String>,
}

#[derive(Deserialize)]
struct Folder {
    name: Option<String>,
    files: Vec<File>,
}

#[derive(Deserialize)]
struct File {
    url: String,
    name: Option<String>,
    size: Option<u64>,
    #[serde(default)]
    dir: String,
}

impl PluginHoster {
    /// Calls `hook` with the link; `None` when it returns nothing.
    async fn ask<T: DeserializeOwned>(&self, hook: &'static str, url: &Url) -> Result<Option<T>, HosterError> {
        let answer = self.runner.call(&self.plugin, hook, vec![json!(url.as_str())], Value::Null, RUN_LIMIT).await;
        // Sites have bad days: errors are tried again.
        let answer = answer.map_err(HosterError::Temporary)?;
        serde_json::from_value(answer).map_err(|error| {
            HosterError::Failed(format!("`{hook}` of the plugin {} returned {error}", self.plugin.id()))
        })
    }

    /// What a link of the plugin may lead to. A plugin reads pages of the internet: they must not
    /// send Rustload to the local network.
    fn check(&self, url: &str) -> Result<Reach, HosterError> {
        self.plugin.rules.reach(url).ok_or_else(|| {
            HosterError::Failed(format!("the plugin {} returned an address that is not public", self.plugin.id()))
        })
    }
}

#[async_trait]
impl Hoster for PluginHoster {
    fn name(&self) -> &str {
        self.plugin.id()
    }

    fn label(&self) -> &str {
        &self.label
    }

    fn matches(&self, url: &Url) -> bool {
        self.patterns.iter().any(|pattern| pattern.is_match(url.as_str()))
    }

    async fn expand(&self, _http: &reqwest::Client, url: &Url) -> Result<Option<FolderListing>, HosterError> {
        if !self.expands {
            return Ok(None);
        }
        let Some(folder) = self.ask::<Folder>("expand", url).await? else { return Ok(None) };
        let mut entries = Vec::with_capacity(folder.files.len());
        for File { url, name, size, dir } in folder.files {
            self.check(&url)?;
            entries.push(FolderEntry { url, name, size, rel_dir: dir });
        }
        Ok(Some(FolderListing { name: folder.name, entries }))
    }

    async fn resolve(&self, _http: &reqwest::Client, url: &Url) -> Result<HosterLink, HosterError> {
        let Some(link) = self.ask::<Link>("resolve", url).await? else {
            return Err(HosterError::Offline(format!("not found by the plugin {}", self.plugin.id())));
        };
        let reach = self.check(&link.url)?;
        Ok(HosterLink {
            url: link.url,
            filename: link.filename,
            size: link.size,
            headers: header_map(&link.headers).map_err(HosterError::Failed)?,
            decryptor: None,
            reach,
            hash: None,
        })
    }
}
