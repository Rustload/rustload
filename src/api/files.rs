//! The user's folders and what they contain. Logged-in users only: a file in the wrong place can be
//! run.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::AppState;
use crate::{
    engine::files::FilesError,
    error::{ApiError, ApiResult, OrNotFound},
};

impl From<FilesError> for ApiError {
    fn from(error: FilesError) -> Self {
        let message = error.to_string();
        match error {
            FilesError::NotFound(_) => ApiError::new(StatusCode::NOT_FOUND, "NOT_FOUND", message),
            FilesError::Outside(_) => ApiError::bad_request("OUTSIDE_FOLDERS", message),
            FilesError::InvalidName => ApiError::bad_request("INVALID_NAME", message),
            FilesError::IntoItself => ApiError::bad_request("INTO_ITSELF", message),
            FilesError::Taken(_) => ApiError::conflict("NAME_TAKEN", message),
            FilesError::Busy(_) => ApiError::conflict("FILE_BUSY", message),
            FilesError::Followed => ApiError::conflict("FILE_FOLLOWED", message),
            FilesError::ArchivePart => ApiError::conflict("ARCHIVE_PART", message),
            FilesError::Root => ApiError::conflict("ROOT_FOLDER", message),
            FilesError::Disk(_) => ApiError::conflict("DISK_ERROR", message),
            FilesError::Internal(error) => ApiError::internal(format!("{error:#}")),
        }
    }
}

#[derive(Deserialize)]
pub struct BrowseQuery {
    path: Option<String>,
}

/// The content of a folder, the user's folders without one, and the moves in progress.
pub async fn browse(State(state): State<AppState>, Query(query): Query<BrowseQuery>) -> ApiResult<Json<Value>> {
    let engine = &state.engine;
    let (path, entries) = match query.path.filter(|path| !path.is_empty()) {
        Some(path) => engine.browse(&path).await.map(|(path, entries)| (Some(path), entries))?,
        None => (None, Vec::new()),
    };
    let roots = engine.file_roots().await?;
    Ok(Json(json!({ "roots": roots, "path": path, "entries": entries, "moves": engine.moves.list() })))
}

#[derive(Deserialize)]
pub struct NameRequest {
    path: String,
    name: String,
}

pub async fn create_folder(State(state): State<AppState>, Json(body): Json<NameRequest>) -> ApiResult<Json<Value>> {
    let path = state.engine.create_folder(&body.path, &body.name).await?;
    Ok(Json(json!({ "path": path })))
}

pub async fn rename(State(state): State<AppState>, Json(body): Json<NameRequest>) -> ApiResult<Json<Value>> {
    let path = state.engine.rename_path(&body.path, &body.name).await?;
    Ok(Json(json!({ "path": path })))
}

#[derive(Deserialize)]
pub struct MoveRequest {
    paths: Vec<String>,
    to: String,
}

/// Done at once on the same disk; otherwise `moves` lists the copy.
pub async fn move_to(State(state): State<AppState>, Json(body): Json<MoveRequest>) -> ApiResult<Json<Value>> {
    state.engine.move_paths(&body.paths, &body.to).await?;
    Ok(Json(json!({ "moves": state.engine.moves.list() })))
}

pub async fn cancel_move(State(state): State<AppState>, Path(id): Path<u64>) -> ApiResult<StatusCode> {
    state.engine.moves.cancel(id).then_some(StatusCode::NO_CONTENT).or_not_found("move")
}

#[derive(Deserialize)]
pub struct DeleteRequest {
    paths: Vec<String>,
}

pub async fn remove(State(state): State<AppState>, Json(body): Json<DeleteRequest>) -> ApiResult<StatusCode> {
    state.engine.delete_paths(&body.paths).await?;
    Ok(StatusCode::NO_CONTENT)
}
