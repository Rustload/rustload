//! Destination categories.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{AppState, Ids};
use crate::{
    config::Config,
    db::{
        self, Table,
        categories::{CategoryInput, normalize_extensions},
    },
    engine::storage::{
        self, category_path, check_rules, config_folder_error, folder_path, in_config_dir, missing_mount,
    },
    error::{ApiError, ApiResult, OrNotFound},
    models::CategoryRow,
};

#[derive(Serialize)]
pub struct CategoryView {
    id: i64,
    name: String,
    path: String,
    resolved_path: String,
    extensions: Vec<String>,
    is_default: bool,
    position: i64,
    pattern: String,
    kind: String,
    layout: String,
    /// The folder is outside the download root and does not exist (see [`missing_mount`]).
    missing: bool,
}

async fn view(state: &AppState, row: CategoryRow) -> CategoryView {
    let root = &state.config.download_root;
    CategoryView {
        resolved_path: category_path(root, &row).to_string_lossy().into_owned(),
        missing: missing_mount(root, &row).await.is_some(),
        extensions: row.extension_list(),
        id: row.id,
        name: row.name,
        path: row.path,
        is_default: row.is_default,
        position: row.position,
        pattern: row.pattern,
        kind: row.kind,
        layout: row.layout,
    }
}

pub async fn list(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let mut categories = Vec::new();
    for row in db::categories::list(state.db()).await? {
        categories.push(view(&state, row).await);
    }
    Ok(Json(json!({
        "categories": categories,
        "download_root": state.config.download_root.to_string_lossy(),
    })))
}

#[derive(Deserialize)]
pub struct CategoryBody {
    name: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    extensions: Vec<String>,
    #[serde(default)]
    is_default: bool,
    #[serde(default)]
    pattern: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    layout: String,
}

impl CategoryBody {
    async fn validate(self, config: &Config) -> ApiResult<CategoryInput> {
        let name = self.name.trim().to_owned();
        if name.is_empty() {
            return Err(ApiError::bad_request("INVALID_CATEGORY", "the category name is required"));
        }
        let folder = folder_path(&config.download_root, &self.path);
        if in_config_dir(config, &folder).await {
            return Err(ApiError::bad_request("CONFIG_FOLDER", config_folder_error(&folder)));
        }
        let input = CategoryInput {
            name,
            path: self.path.trim().to_owned(),
            extensions: normalize_extensions(&self.extensions),
            is_default: self.is_default,
            pattern: self.pattern.trim().to_owned(),
            kind: self.kind,
            layout: self.layout.trim().to_owned(),
        };
        check_rules(&input).map_err(|error| ApiError::bad_request(error.code, error.message))?;
        Ok(input)
    }
}

#[derive(Deserialize)]
pub struct PreviewQuery {
    name: String,
}

/// Where a download with this name would go.
pub async fn preview(State(state): State<AppState>, Query(query): Query<PreviewQuery>) -> ApiResult<Json<Value>> {
    let categories = db::categories::list(state.db()).await?;
    let subject = storage::Subject { name: query.name.trim(), texts: Vec::new(), files: vec![query.name.trim()] };
    let subfolder = state.engine.settings.get().storage.create_subfolder;
    let (category, dir) =
        storage::destination(&state.config.download_root, &categories, None, &subject, subfolder).await;
    Ok(Json(json!({ "category_id": category.map(|c| c.id), "path": dir.to_string_lossy() })))
}

pub async fn create(State(state): State<AppState>, Json(body): Json<CategoryBody>) -> ApiResult<Json<CategoryView>> {
    let id = db::categories::insert(state.db(), &body.validate(&state.config).await?).await?;
    let row = db::categories::get(state.db(), id).await?.or_not_found("category")?;
    Ok(Json(view(&state, row).await))
}

pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<CategoryBody>,
) -> ApiResult<Json<CategoryView>> {
    db::categories::get(state.db(), id).await?.or_not_found("category")?;
    db::categories::update(state.db(), id, &body.validate(&state.config).await?).await?;
    let row = db::categories::get(state.db(), id).await?.or_not_found("category")?;
    Ok(Json(view(&state, row).await))
}

pub async fn remove(State(state): State<AppState>, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    let category = db::categories::get(state.db(), id).await?.or_not_found("category")?;
    if category.is_default {
        return Err(ApiError::conflict("DEFAULT_CATEGORY", "the default category cannot be deleted"));
    }
    db::categories::delete(state.db(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn reorder(State(state): State<AppState>, Json(body): Json<Ids>) -> ApiResult<StatusCode> {
    db::reorder(state.db(), Table::Categories, &body.ids).await?;
    Ok(StatusCode::NO_CONTENT)
}
