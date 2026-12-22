//! Plugins: list, settings, installation.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::AppState;
use crate::{
    error::{ApiError, ApiResult},
    plugins::{CatalogEntry, Entry, Kind, Manifest, PluginError, Setting, Text, Update, is_newer},
};

impl From<PluginError> for ApiError {
    fn from(error: PluginError) -> Self {
        let message = error.to_string();
        match error {
            PluginError::NotFound => ApiError::not_found("plugin"),
            PluginError::Invalid(_) => ApiError::bad_request("INVALID_PLUGIN", message),
            PluginError::Setting(_) => ApiError::bad_request("INVALID_SETTING", message),
            PluginError::Builtin(_) => ApiError::conflict("BUILTIN_PLUGIN", message),
            PluginError::Download(_) => ApiError::bad_request("DOWNLOAD_FAILED", message),
            PluginError::Catalog(_) => ApiError::new(StatusCode::BAD_GATEWAY, "CATALOG_UNAVAILABLE", message),
            PluginError::Test(_) => ApiError::bad_request("PLUGIN_TEST_FAILED", message),
            PluginError::Internal(error) => error.into(),
        }
    }
}

#[derive(Serialize)]
pub struct PluginView {
    id: String,
    name: Text,
    description: Text,
    version: String,
    author: Option<String>,
    homepage: Option<String>,
    builtin: bool,
    enabled: bool,
    hosts: Vec<String>,
    settings: Vec<SettingView>,
    capabilities: Vec<&'static str>,
    /// Why the file cannot be used.
    error: Option<String>,
    /// Of the last run.
    last_error: Option<String>,
}

#[derive(Serialize)]
struct SettingView {
    #[serde(flatten)]
    setting: Setting,
    /// Left out for secrets.
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<Value>,
    set: bool,
}

fn view(state: &AppState, entry: Entry) -> PluginView {
    let plugin = &entry.plugin;
    let last_error = state.engine.plugins.last_error(&plugin.id);
    let (manifest, error) = match &plugin.manifest {
        Ok(manifest) => (manifest.clone(), None),
        Err(error) => (Manifest { name: Text::Plain(plugin.id.clone()), ..Manifest::default() }, Some(error.clone())),
    };
    PluginView {
        id: plugin.id.clone(),
        builtin: plugin.is_builtin(),
        enabled: entry.enabled,
        capabilities: manifest.capabilities(),
        settings: manifest
            .settings
            .iter()
            .map(|setting| SettingView {
                value: (setting.kind != Kind::Secret).then(|| setting.value(&entry.values)),
                set: setting.is_set(&entry.values),
                setting: setting.clone(),
            })
            .collect(),
        name: manifest.name,
        description: manifest.description,
        version: manifest.version,
        author: manifest.author,
        homepage: manifest.homepage,
        hosts: manifest.hosts,
        error,
        last_error,
    }
}

pub async fn list(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let plugins = &state.engine.plugins;
    plugins.refresh().await?;
    let views: Vec<PluginView> = plugins.list().into_iter().map(|entry| view(&state, entry)).collect();
    Ok(Json(json!({ "plugins": views })))
}

pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<Update>,
) -> ApiResult<Json<PluginView>> {
    let entry = state.engine.plugins.update(&id, body).await?;
    Ok(Json(view(&state, entry)))
}

#[derive(Serialize)]
struct CatalogView {
    #[serde(flatten)]
    entry: CatalogEntry,
    installed: bool,
    /// A newer version than the installed one.
    update: bool,
}

/// The plugins that can be installed from the catalogue, installed ones included.
pub async fn catalog(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let plugins = &state.engine.plugins;
    let entries = plugins.catalog(&state.engine.download_client()).await?;
    let installed = plugins.list();
    let views: Vec<CatalogView> = entries
        .into_iter()
        .map(|entry| {
            let plugin = installed.iter().map(|installed| &installed.plugin).find(|plugin| plugin.id == entry.id);
            let update = plugin.is_some_and(|plugin| match &plugin.manifest {
                Ok(manifest) => is_newer(&entry.version, &manifest.version),
                Err(_) => true,
            });
            CatalogView { installed: plugin.is_some(), update, entry }
        })
        .collect();
    Ok(Json(json!({ "plugins": views })))
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Install {
    Url(String),
    Source(String),
    /// Identifier of a plugin of the catalogue.
    Catalog(String),
}

pub async fn install(State(state): State<AppState>, Json(body): Json<Install>) -> ApiResult<Json<PluginView>> {
    let plugins = &state.engine.plugins;
    let source = match body {
        Install::Url(url) => plugins.download(&state.engine.download_client(), &url).await?,
        Install::Source(source) => source,
        Install::Catalog(id) => plugins.download_from_catalog(&state.engine.download_client(), &id).await?,
    };
    let entry = plugins.install(source).await?;
    Ok(Json(view(&state, entry)))
}

pub async fn remove(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<StatusCode> {
    state.engine.plugins.remove(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn test(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let message = state.engine.plugins.test(&id).await?;
    Ok(Json(json!({ "message": message })))
}
