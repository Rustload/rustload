//! Plugins: JavaScript files that react to finished packages, choose folders or handle links.
//!
//! Some are built in (`plugins/` of the repository), the user's are `.js` files of
//! `<config>/plugins`. A plugin runs in a sandbox ([`runtime`]) that only reaches the hosts it
//! declares and those the user typed in its settings ([`network`]). See `docs/plugins.md`.

mod catalog;
#[cfg(test)]
mod catalog_tests;
mod hoster;
mod manifest;
mod network;
mod runtime;
#[cfg(test)]
mod tests;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, RwLock},
    time::{Duration, SystemTime},
};

use anyhow::Context;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

use crate::{
    config::Config,
    db::{self, Db},
    engine::naming,
    events::EventBus,
    fetch::{DownloadClient, Reach, read_text_up_to},
    hosters::{Hoster, PluginHosters},
    models::{DownloadRow, PackageRow},
    settings::{NotificationEvent, SettingsStore},
    util::log_name,
};
pub use catalog::{CATALOG_URL, CatalogEntry, is_newer};
use hoster::PluginHoster;
pub use manifest::{Kind, Manifest, Setting, Text, Values};
use network::{Network, Rules};
use runtime::{Call, Script};

const BUILTIN: [(&str, &str); 3] = [
    ("jellyfin", include_str!("../../plugins/jellyfin.js")),
    ("emby", include_str!("../../plugins/emby.js")),
    ("plex", include_str!("../../plugins/plex.js")),
];

/// Largest plugin file.
const MAX_SOURCE: usize = 256 * 1024;
const RUN_LIMIT: Duration = Duration::from_secs(60);
const LOAD_LIMIT: Duration = Duration::from_secs(5);
const DOWNLOAD_LIMIT: Duration = Duration::from_secs(30);
/// The first file of a package waits for `organize`.
const ORGANIZE_LIMIT: Duration = Duration::from_secs(15);
/// Plugins running at the same time, the others wait: each may use 32 MiB.
const MAX_RUNNING: usize = 4;

/// A plugin file.
pub struct Plugin {
    pub id: String,
    pub source: Arc<str>,
    /// Or why the plugin cannot be used.
    pub manifest: Result<Manifest, String>,
    /// `None` for built-in plugins.
    file: Option<File>,
}

#[derive(Debug, Clone, PartialEq)]
struct File {
    path: PathBuf,
    size: u64,
    modified: Option<SystemTime>,
}

impl Plugin {
    async fn load(id: String, source: Arc<str>, file: Option<File>, stop: &CancellationToken) -> Self {
        let manifest = async {
            let script = Script { id: id.clone(), source: source.clone() };
            let manifest = Manifest::parse(runtime::describe(script, LOAD_LIMIT, stop.clone()).await?)?;
            if manifest.id != id {
                return Err(format!("the file of the plugin `{0}` must be named {0}.js", manifest.id));
            }
            Ok(manifest)
        };
        Self { manifest: manifest.await, id, source, file }
    }

    pub fn is_builtin(&self) -> bool {
        self.file.is_none()
    }
}

/// A plugin and what the user decided about it.
#[derive(Clone)]
pub struct Entry {
    pub plugin: Arc<Plugin>,
    pub enabled: bool,
    pub values: Values,
}

impl Entry {
    /// The manifest, if the plugin is turned on and has all it needs.
    fn active(&self) -> Option<&Manifest> {
        let manifest = self.plugin.manifest.as_ref().ok()?;
        (self.enabled && manifest.missing(&self.values).is_none()).then_some(manifest)
    }

    fn prepare(&self, manifest: &Manifest) -> Prepared {
        Prepared {
            script: Script { id: self.plugin.id.clone(), source: self.plugin.source.clone() },
            settings: Value::Object(manifest.values(&self.values)),
            rules: manifest.rules(&self.values),
            secrets: manifest.secrets(&self.values),
        }
    }
}

/// A plugin ready to be called, with its settings.
struct Prepared {
    script: Script,
    settings: Value,
    rules: Rules,
    secrets: Vec<String>,
}

impl Prepared {
    fn id(&self) -> &str {
        &self.script.id
    }
}

/// Calls plugins and remembers their last error.
struct Runner {
    settings: Arc<SettingsStore>,
    events: Arc<EventBus>,
    stop: CancellationToken,
    slots: Semaphore,
    errors: Mutex<HashMap<String, String>>,
}

impl Runner {
    async fn call(
        &self,
        plugin: &Prepared,
        hook: &'static str,
        args: Vec<Value>,
        packages: Value,
        limit: Duration,
    ) -> Result<Value, String> {
        let _slot = self.slots.acquire().await.expect("never closed");
        self.call_now(plugin, hook, args, packages, limit).await
    }

    /// [`Self::call`] without waiting for other plugins to finish.
    async fn call_now(
        &self,
        plugin: &Prepared,
        hook: &'static str,
        args: Vec<Value>,
        packages: Value,
        limit: Duration,
    ) -> Result<Value, String> {
        let user_agent = self.settings.get().downloads.user_agent.clone();
        let network = Network::new(plugin.rules.clone(), user_agent, plugin.secrets.clone());
        let call = Call { hook, args, settings: plugin.settings.clone(), packages, network };
        let result = runtime::call(plugin.script.clone(), call, limit, self.stop.clone())
            .await
            .map_err(|error| network::mask(&plugin.secrets, &error));
        if let Err(error) = &result {
            tracing::warn!("plugin {}: {hook} failed: {}", plugin.id(), crate::util::escape_control(error));
        }
        self.remember(plugin.id(), result.as_ref().err());
        result
    }

    fn remember(&self, id: &str, error: Option<&String>) {
        let mut errors = self.errors.lock().expect("poisoned");
        if errors.get(id) == error {
            return;
        }
        match error {
            Some(error) => errors.insert(id.to_owned(), error.clone()),
            None => errors.remove(id),
        };
        drop(errors);
        changed(&self.events);
    }
}

/// Tells the interface to read the list again.
fn changed(events: &EventBus) {
    events.emit("plugins", json!({}));
}

#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("plugin not found")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Setting(String),
    #[error("{0} is a built-in plugin")]
    Builtin(String),
    #[error("{0}")]
    Download(String),
    #[error("{0}")]
    Catalog(String),
    #[error("{0}")]
    Test(String),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

/// Changes to a plugin; settings left out keep their value, `null` ones go back to the default.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Update {
    pub enabled: Option<bool>,
    pub settings: Values,
}

/// Where `organize` puts a package.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Placement {
    /// Name of a category.
    pub folder: Option<String>,
    /// Sub-folder of the category, as the plugin wrote it.
    pub path: Option<String>,
}

pub struct Plugins {
    db: Db,
    dir: PathBuf,
    runner: Arc<Runner>,
    entries: RwLock<Vec<Entry>>,
    /// Those of the active plugins, read by the engine.
    hosters: PluginHosters,
    /// Held while the list or the files change.
    writing: tokio::sync::Mutex<()>,
    /// Finished packages waiting for others, by plugin (see [`Manifest::batch`]).
    batches: Mutex<HashMap<String, Vec<Value>>>,
    catalog_url: String,
    catalog: tokio::sync::Mutex<catalog::Cached>,
}

impl Plugins {
    pub async fn load(
        db: Db,
        config: &Config,
        settings: Arc<SettingsStore>,
        events: Arc<EventBus>,
        stop: CancellationToken,
        hosters: PluginHosters,
    ) -> anyhow::Result<Arc<Self>> {
        let runner = Runner { settings, events, stop, slots: Semaphore::new(MAX_RUNNING), errors: Mutex::default() };
        let plugins = Self {
            db,
            dir: config.config_dir.join("plugins"),
            runner: Arc::new(runner),
            entries: RwLock::default(),
            hosters,
            writing: tokio::sync::Mutex::new(()),
            batches: Mutex::default(),
            catalog_url: config.plugin_catalog.clone(),
            catalog: Default::default(),
        };
        plugins.refresh().await?;
        Ok(Arc::new(plugins))
    }

    pub fn list(&self) -> Vec<Entry> {
        self.entries.read().expect("poisoned").clone()
    }

    pub fn get(&self, id: &str) -> Result<Entry, PluginError> {
        let entries = self.entries.read().expect("poisoned");
        entries.iter().find(|entry| entry.plugin.id == id).cloned().ok_or(PluginError::NotFound)
    }

    pub fn last_error(&self, id: &str) -> Option<String> {
        self.runner.errors.lock().expect("poisoned").get(id).cloned()
    }

    /// Reads the files the user added, changed or removed in the plugins folder.
    pub async fn refresh(&self) -> anyhow::Result<()> {
        let _writing = self.writing.lock().await;
        self.scan().await
    }

    async fn scan(&self) -> anyhow::Result<()> {
        let files = list_files(&self.dir).await;
        let known = self.list();
        let on_disk = known.iter().filter_map(|entry| entry.plugin.file.as_ref());
        if !known.is_empty() && on_disk.eq(files.iter().map(|(_, file)| file)) {
            return Ok(());
        }

        let mut plugins = Vec::new();
        for (id, source) in BUILTIN {
            plugins.push(match known.iter().find(|entry| entry.plugin.id == id) {
                Some(entry) => entry.plugin.clone(),
                None => Arc::new(Plugin::load(id.into(), source.into(), None, &self.runner.stop).await),
            });
        }
        for (id, file) in files {
            plugins.push(match known.iter().find(|entry| entry.plugin.file.as_ref() == Some(&file)) {
                Some(entry) => entry.plugin.clone(),
                None => Arc::new(self.load_file(id, file).await),
            });
        }
        let mut states: HashMap<String, db::plugins::PluginRow> =
            db::plugins::list(&self.db).await?.into_iter().map(|row| (row.id.clone(), row)).collect();
        self.publish(
            plugins
                .into_iter()
                .map(|plugin| {
                    let state = states.remove(&plugin.id);
                    Entry {
                        enabled: state.as_ref().is_some_and(|state| state.enabled),
                        values: state.and_then(|state| serde_json::from_str(&state.settings).ok()).unwrap_or_default(),
                        plugin,
                    }
                })
                .collect(),
        );
        Ok(())
    }

    async fn load_file(&self, id: String, file: File) -> Plugin {
        let source = if file.size > MAX_SOURCE as u64 {
            Err("the file is too large".to_owned())
        } else {
            tokio::fs::read_to_string(&file.path).await.map_err(|error| format!("cannot read the file: {error}"))
        };
        let plugin = match source {
            Ok(source) => Plugin::load(id, source.into(), Some(file), &self.runner.stop).await,
            Err(error) => Plugin { id, source: "".into(), manifest: Err(error), file: Some(file) },
        };
        if let Err(error) = &plugin.manifest {
            tracing::warn!("plugin {}: {}", log_name(&plugin.id), crate::util::escape_control(error));
        }
        plugin
    }

    fn publish(&self, entries: Vec<Entry>) {
        let mut hosters: Vec<Arc<dyn Hoster>> = Vec::new();
        for entry in &entries {
            if let Some(manifest) = entry.active()
                && manifest.has("resolve")
                && let Ok(patterns) = manifest.patterns()
            {
                hosters.push(Arc::new(PluginHoster {
                    runner: self.runner.clone(),
                    plugin: entry.prepare(manifest),
                    label: manifest.name.to_string(),
                    patterns,
                    expands: manifest.has("expand"),
                }));
            }
        }
        *self.hosters.write().expect("poisoned") = hosters;
        *self.entries.write().expect("poisoned") = entries;
        changed(&self.runner.events);
    }

    // ----- changes ----------------------------------------------------------------------------

    pub async fn update(&self, id: &str, update: Update) -> Result<Entry, PluginError> {
        let _writing = self.writing.lock().await;
        let mut entry = self.get(id)?;
        let plugin = entry.plugin.clone();
        entry.enabled = update.enabled.unwrap_or(entry.enabled);
        match &plugin.manifest {
            Ok(manifest) => {
                for (key, value) in update.settings {
                    let setting = manifest.settings.iter().find(|setting| setting.key == key);
                    let setting = setting.ok_or_else(|| PluginError::Setting(format!("unknown setting `{key}`")))?;
                    if value.is_null() {
                        entry.values.remove(&key);
                    } else {
                        let value = setting
                            .accept(&value)
                            .map_err(|error| PluginError::Setting(format!("{}: {error}", setting.label)))?;
                        entry.values.insert(key, value);
                    }
                }
                if entry.enabled
                    && let Some(missing) = manifest.missing(&entry.values)
                {
                    return Err(PluginError::Setting(format!("{}: a value is required", missing.label)));
                }
            }
            // A broken plugin can only be turned off.
            Err(error) if entry.enabled || !update.settings.is_empty() => {
                return Err(PluginError::Invalid(error.clone()));
            }
            Err(_) => {}
        }
        db::plugins::save(&self.db, id, entry.enabled, &Value::Object(entry.values.clone()).to_string()).await?;
        self.runner.errors.lock().expect("poisoned").remove(id);
        let mut entries = self.list();
        if let Some(slot) = entries.iter_mut().find(|other| other.plugin.id == id) {
            *slot = entry.clone();
        }
        self.publish(entries);
        Ok(entry)
    }

    /// Reads a plugin from the address of its file.
    pub async fn download(&self, client: &DownloadClient, url: &str) -> Result<String, PluginError> {
        let failed = |error: String| PluginError::Download(format!("cannot download the plugin: {error}"));
        let answer = client.get(url.trim(), Default::default(), Reach::Any, Some(DOWNLOAD_LIMIT)).await;
        let (response, _) = answer.map_err(|error| failed(error.to_string()))?;
        if !response.status().is_success() {
            return Err(failed(format!("HTTP {}", response.status())));
        }
        let content_type = response.headers().get("content-type").and_then(|value| value.to_str().ok());
        if content_type.is_some_and(|kind| kind.starts_with("text/html")) {
            return Err(failed("this is a web page, use the address of the file itself (on GitHub: Raw)".into()));
        }
        read_text_up_to(response, MAX_SOURCE).await.map_err(|error| failed(error.to_string()))
    }

    /// Adds a plugin, turned off, or replaces the file of an installed one, which keeps its state.
    pub async fn install(&self, source: String) -> Result<Entry, PluginError> {
        if source.len() > MAX_SOURCE {
            return Err(PluginError::Invalid("the plugin is too large".into()));
        }
        // Its name is only known once it is loaded.
        let script = Script { id: "plugin".into(), source: source.as_str().into() };
        let description = runtime::describe(script, LOAD_LIMIT, self.runner.stop.clone()).await;
        let id = description.and_then(Manifest::parse).map_err(PluginError::Invalid)?.id;
        if BUILTIN.iter().any(|(builtin, _)| *builtin == id) {
            return Err(PluginError::Builtin(id));
        }

        let _writing = self.writing.lock().await;
        if self.get(&id).is_err() {
            // Left by a plugin whose file was removed by hand: another one may use its name.
            db::plugins::delete(&self.db, &id).await?;
        }
        let path = self.dir.join(format!("{id}.js"));
        let write = async {
            tokio::fs::create_dir_all(&self.dir).await?;
            let temp = path.with_extension("js.new");
            tokio::fs::write(&temp, source).await?;
            tokio::fs::rename(&temp, &path).await
        };
        write.await.with_context(|| format!("cannot write {}", path.display()))?;
        self.runner.errors.lock().expect("poisoned").remove(&id);
        self.scan().await?;
        tracing::info!("plugin {id} installed");
        self.get(&id)
    }

    /// Deletes a plugin and its settings. A built-in one is turned off and forgets its settings.
    pub async fn remove(&self, id: &str) -> Result<(), PluginError> {
        let _writing = self.writing.lock().await;
        let entry = self.get(id)?;
        if let Some(file) = &entry.plugin.file
            && let Err(error) = tokio::fs::remove_file(&file.path).await
            && error.kind() != std::io::ErrorKind::NotFound
        {
            let error = anyhow::Error::from(error).context(format!("cannot delete {}", file.path.display()));
            return Err(error.into());
        }
        db::plugins::delete(&self.db, id).await?;
        self.runner.errors.lock().expect("poisoned").remove(id);
        if entry.plugin.is_builtin() {
            let mut entries = self.list();
            if let Some(slot) = entries.iter_mut().find(|other| other.plugin.id == id) {
                *slot = Entry { plugin: slot.plugin.clone(), enabled: false, values: Values::new() };
            }
            self.publish(entries);
        } else {
            self.scan().await?;
        }
        tracing::info!("plugin {} removed", log_name(id));
        Ok(())
    }

    // ----- hooks ------------------------------------------------------------------------------

    /// Runs `test` with the saved settings, whether the plugin is turned on or not.
    pub async fn test(&self, id: &str) -> Result<String, PluginError> {
        let entry = self.get(id)?;
        let manifest = entry.plugin.manifest.as_ref().map_err(|error| PluginError::Invalid(error.clone()))?;
        if !manifest.has("test") {
            return Err(PluginError::Test("this plugin has no test".into()));
        }
        if let Some(missing) = manifest.missing(&entry.values) {
            return Err(PluginError::Setting(format!("{}: a value is required", missing.label)));
        }
        let plugin = entry.prepare(manifest);
        let answer = self.runner.call(&plugin, "test", Vec::new(), Value::Null, RUN_LIMIT).await;
        let answer = answer.map_err(PluginError::Test)?;
        let text = answer.as_str().unwrap_or("OK");
        Ok(network::mask(&plugin.secrets, text).chars().take(500).collect())
    }

    /// Tells the plugins that a package finished or failed, in the background.
    pub async fn package_event(
        self: &Arc<Self>,
        package: &PackageRow,
        files: &[DownloadRow],
        event: NotificationEvent,
        error: Option<&str>,
    ) {
        let (hook, status) = match event {
            NotificationEvent::PackageFinished => ("onFinished", "completed"),
            NotificationEvent::PackageFailed | NotificationEvent::ExtractFailed => ("onFailed", "failed"),
            _ => return,
        };
        let interested = |entry: &Entry| entry.active().is_some_and(|manifest| manifest.has(hook));
        let entries: Vec<Entry> = self.list().into_iter().filter(interested).collect();
        if entries.is_empty() {
            return;
        }
        let folder = match package.category_id {
            Some(id) => db::categories::get(&self.db, id).await.ok().flatten().map(|category| category.name),
            None => None,
        };
        let external = db::arr::category_of(&self.db, package.id).await.ok().flatten().is_some();
        let package = describe_package(package, files, status, folder, external, error);
        for entry in entries {
            let batch = entry.active().map_or(0, |manifest| if hook == "onFinished" { manifest.batch } else { 0 });
            if batch > 0 && !self.join_batch(&entry.plugin.id, &package) {
                continue;
            }
            let (plugins, package, id) = (self.clone(), package.clone(), entry.plugin.id.clone());
            tokio::spawn(async move {
                let mut packages = vec![package];
                if batch > 0 {
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(batch)) => {}
                        _ = plugins.runner.stop.cancelled() => return,
                    }
                    packages = plugins.batches.lock().expect("poisoned").remove(&id).unwrap_or_default();
                }
                // Read again: the user may have changed the plugin meanwhile.
                if let Ok(entry) = plugins.get(&id)
                    && let Some(manifest) = entry.active()
                    && let Some(first) = packages.first().cloned()
                {
                    let plugin = entry.prepare(manifest);
                    // An error is logged and kept by the runner.
                    let _ = plugins.runner.call(&plugin, hook, vec![first], packages.into(), RUN_LIMIT).await;
                }
            });
        }
    }

    /// Adds a package to those a plugin will hear about together; `true` for the first one.
    fn join_batch(&self, id: &str, package: &Value) -> bool {
        let mut batches = self.batches.lock().expect("poisoned");
        let waiting = batches.entry(id.to_owned()).or_default();
        waiting.push(package.clone());
        waiting.len() == 1
    }

    /// Asks the plugins where a package goes: the first answer wins. Errors are logged and never
    /// hold up the download.
    pub async fn organize(&self, package: &PackageRow, files: &[DownloadRow]) -> Option<Placement> {
        for entry in self.list() {
            let Some(manifest) = entry.active().filter(|manifest| manifest.has("organize")) else { continue };
            let plugin = entry.prepare(manifest);
            let package = describe_package(package, files, "downloading", None, false, None);
            // Asked for one package at a time, and other packages wait for the answer.
            let call = self.runner.call_now(&plugin, "organize", vec![package], Value::Null, ORGANIZE_LIMIT);
            let Ok(answer) = call.await else { continue };
            match serde_json::from_value(answer) {
                Ok(Some(placement)) => return Some(placement),
                Ok(None) => {}
                Err(error) => tracing::warn!("plugin {}: organize returned {error}", plugin.id()),
            }
        }
        None
    }
}

/// `pkg` of the plugins.
fn describe_package(
    package: &PackageRow,
    files: &[DownloadRow],
    status: &str,
    folder: Option<String>,
    external: bool,
    error: Option<&str>,
) -> Value {
    let name = |file: &DownloadRow| file.filename.clone().or_else(|| naming::from_url(&file.url));
    json!({
        "id": package.id,
        "name": package.name,
        "status": status,
        "dir": package.dest_dir,
        "folder": folder,
        "external": external,
        "size": files.iter().filter_map(|file| file.size).sum::<i64>(),
        "error": error,
        "files": files
            .iter()
            .map(|file| json!({ "name": name(file), "path": file.completed_path(), "size": file.size }))
            .collect::<Vec<_>>(),
        "links": package
            .source
            .as_deref()
            .into_iter()
            .chain(files.iter().map(|file| file.url.as_str()))
            .collect::<Vec<_>>(),
    })
}

/// The plugins of the user, by name of file.
async fn list_files(dir: &Path) -> Vec<(String, File)> {
    let Ok(mut folder) = tokio::fs::read_dir(dir).await else { return Vec::new() };
    let mut files = Vec::new();
    while let Ok(Some(entry)) = folder.next_entry().await {
        let path = entry.path();
        let Some(id) = path.file_stem().and_then(|stem| stem.to_str()).map(str::to_owned) else { continue };
        if path.extension().is_none_or(|extension| extension != "js") {
            continue;
        }
        if BUILTIN.iter().any(|(builtin, _)| *builtin == id) {
            tracing::warn!("{} is ignored: {id} is a built-in plugin", path.display());
            continue;
        }
        let Ok(metadata) = tokio::fs::metadata(&path).await else { continue };
        if metadata.is_file() {
            files.push((id, File { path, size: metadata.len(), modified: metadata.modified().ok() }));
        }
    }
    files.sort_by(|(a, _), (b, _)| a.cmp(b));
    files
}
