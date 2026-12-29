//! The read routes of History `/api/v1/history/…` (docs/17 §4.3).

use crate::{
    history::{self, results::ResultRange},
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
pub(crate) struct AnalysisQuery {
    #[serde(default = "default_control_ms")]
    control_ms: u32,
}

pub(crate) fn default_control_ms() -> u32 {
    oosst_core::metrics::default_control_ms()
}

/// Rejects control windows outside `metrics.control_time_ms` (schema range).
pub(crate) fn check_control_ms(control_ms: u32) -> Result<(), (StatusCode, String)> {
    oosst_core::metrics::MetricParams::default()
        .with_control_ms(control_ms)
        .map(|_| ())
        .map_err(|message| (StatusCode::BAD_REQUEST, message))
}

pub(crate) async fn history_sessions(
    State(state): State<AppState>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".to_owned(),
    ))?;
    tokio::task::spawn_blocking(move || store.sessions())
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map(Json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))
}

pub(crate) async fn history_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".to_owned(),
    ))?;
    tokio::task::spawn_blocking(move || store.session(&id))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, "Session not found".to_owned()))
}

pub(crate) async fn history_shot(
    State(state): State<AppState>,
    Path((id, number)): Path<(String, usize)>,
    Query(query): Query<AnalysisQuery>,
) -> Result<Json<Value>, (StatusCode, String)> {
    check_control_ms(query.control_ms)?;
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".to_owned(),
    ))?;
    tokio::task::spawn_blocking(move || store.shot_with_control(&id, number, query.control_ms))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, "Shot not found".to_owned()))
}

#[derive(Deserialize)]
pub(crate) struct TracesQuery {
    shots: String,
    #[serde(default = "default_before_ms")]
    before_ms: i64,
    #[serde(default = "default_after_ms")]
    after_ms: i64,
}

pub(crate) fn default_before_ms() -> i64 {
    1000
}

pub(crate) fn default_after_ms() -> i64 {
    500
}

/// `GET /api/v1/history/sessions/{id}/traces` (FR-REP-004, FR-PAR-004).
pub(crate) async fn history_traces(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<TracesQuery>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let numbers = query
        .shots
        .split(',')
        .filter(|part| !part.is_empty())
        .map(str::parse::<usize>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| (StatusCode::BAD_REQUEST, "Shots must be numbers".to_owned()))?;
    if let Some(message) = history::traces_query_error(&numbers, query.before_ms, query.after_ms) {
        return Err((StatusCode::BAD_REQUEST, message));
    }
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".to_owned(),
    ))?;
    tokio::task::spawn_blocking(move || {
        store.traces(&id, &numbers, query.before_ms, query.after_ms)
    })
    .await
    .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
    .map_err(|error| {
        let status = if error.contains("not found") {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::INTERNAL_SERVER_ERROR
        };
        (status, error)
    })?
    .map(Json)
    .ok_or((StatusCode::NOT_FOUND, "Session not found".to_owned()))
}

/// `GET /api/v1/history/sessions/{id}/episodes/{number}` (FR-REP-005).
pub(crate) async fn history_episode(
    State(state): State<AppState>,
    Path((id, number)): Path<(String, i64)>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".to_owned(),
    ))?;
    tokio::task::spawn_blocking(move || store.episode(&id, number))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, "Episode not found".to_owned()))
}

/// `GET /api/v1/history/progress` (FR-HIST-002…004).
pub(crate) async fn history_progress(
    State(state): State<AppState>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".to_owned(),
    ))?;
    tokio::task::spawn_blocking(move || store.progress())
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map(Json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// `GET /api/v1/history/results?from=&to=` (FR-HUB-011).
pub(crate) async fn history_results(
    State(state): State<AppState>,
    Query(range): Query<ResultRange>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".to_owned(),
    ))?;
    tokio::task::spawn_blocking(move || store.results(&range))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map(Json)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))
}

pub(crate) async fn history_metrics(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<AnalysisQuery>,
) -> Result<Json<Value>, (StatusCode, String)> {
    check_control_ms(query.control_ms)?;
    let store = state.history.ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "History unavailable".into(),
    ))?;
    tokio::task::spawn_blocking(move || store.session_metrics(&id, query.control_ms))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?
        .map(Json)
        .ok_or((StatusCode::NOT_FOUND, "Session not found".into()))
}
