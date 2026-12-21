//! Finished packages.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};

use super::{
    AppState,
    packages::{DeleteQuery, PackageList, delete_package, packages_response},
    views,
};
use crate::{
    db,
    engine::intake::{self, AddOptions, Source},
    error::{ApiResult, OrNotFound},
};

#[derive(Deserialize)]
pub struct HistoryQuery {
    #[serde(default)]
    q: String,
    #[serde(default = "default_limit")]
    limit: i64,
    #[serde(default)]
    offset: i64,
    category_id: Option<i64>,
}

fn default_limit() -> i64 {
    50
}

#[derive(Serialize)]
pub struct HistoryPage {
    items: Vec<views::PackageView>,
    total: i64,
}

pub async fn list(State(state): State<AppState>, Query(query): Query<HistoryQuery>) -> ApiResult<Json<HistoryPage>> {
    let limit = query.limit.clamp(1, 500);
    let (rows, total) =
        db::packages::list_history(state.db(), query.q.trim(), query.category_id, limit, query.offset.max(0)).await?;
    let items = views::package_views(&state.engine, state.db(), rows).await?;
    Ok(Json(HistoryPage { items, total }))
}

pub async fn clear(State(state): State<AppState>) -> ApiResult<StatusCode> {
    let followed = state.engine.settings.get().integrations.arr.enabled;
    db::packages::clear_history(state.db(), followed).await?;
    state.engine.events.history_changed();
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(query): Query<DeleteQuery>,
) -> ApiResult<StatusCode> {
    delete_package(&state, id, query, "history entry").await
}

/// Adds the same links again as a new package with the same options.
pub async fn redownload(State(state): State<AppState>, Path(id): Path<i64>) -> ApiResult<Json<PackageList>> {
    let package = db::packages::get(state.db(), id).await?.or_not_found("history entry")?;
    let source = Source::of(&state.engine, &package).await?;
    let id = intake::add_again(&state.engine, source, &AddOptions::from_package(&package)).await?;
    packages_response(&state, &[id]).await
}
