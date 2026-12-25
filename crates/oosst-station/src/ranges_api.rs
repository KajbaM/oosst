//! REST reads of a part of the data (docs/17 §4.5, §4.6; FR-NET-008):
//!
//! - `GET /api/v1/live/aim?epoch=&from_seq=&to_seq=`: live samples from the
//!   memory of the hub
//! - `GET /api/v1/sessions/{id}/aim?t_from_us=&t_to_us=`: stored samples
//! - `GET /api/v1/sessions/{id}/stats?scope=&kinds=&control_ms=`: statistics
//!   of a session, a series or a phase

use crate::history::{
    ranges::{PartStatistics, Scope},
    HistoryStore,
};
use crate::hub::AimRangeGone;
use crate::shooters_api::ApiError;
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use oosst_core::session::ShotKind;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

/// A sequence of `aim` batches (docs/17 §3.5.1).
const BATCHES: &str = "application/vnd.oosst.aim-batches";
/// A sequence of 20-byte live records without a header.
const RECORDS: &str = "application/vnd.oosst.aim-records";

fn invalid(field: &'static str, message: impl Into<String>) -> ApiError {
    let mut error = ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", message);
    error.details = json!({ "field": field });
    error
}

/// A wrong query is the same error as a wrong value in it.
fn query<T>(
    query: Result<Query<T>, axum::extract::rejection::QueryRejection>,
) -> Result<T, ApiError> {
    query
        .map(|Query(value)| value)
        .map_err(|error| ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", error.body_text()))
}

async fn read<T: Send + 'static>(
    state: &AppState,
    job: impl FnOnce(&HistoryStore) -> Result<T, String> + Send + 'static,
) -> Result<T, ApiError> {
    let store: Arc<HistoryStore> = state.history.clone().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "unavailable",
            "History unavailable",
        )
    })?;
    tokio::task::spawn_blocking(move || job(&store))
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?
        .map_err(ApiError::internal)
}

fn not_found(message: &str) -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "not_found", message)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveAimQuery {
    epoch: String,
    from_seq: u64,
    to_seq: u64,
}

/// `GET /api/v1/live/aim`. 410 `gone` for another epoch and for a start
/// before the buffer. The client then reads the time range from storage.
pub async fn live_aim(
    State(state): State<AppState>,
    range: Result<Query<LiveAimQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Response, ApiError> {
    let range = query(range)?;
    if range.from_seq == 0 {
        return Err(invalid("from_seq", "from_seq must be 1 or more"));
    }
    if range.to_seq < range.from_seq {
        return Err(invalid("to_seq", "to_seq must not be less than from_seq"));
    }
    let batches = state
        .hub
        .aim_range(&range.epoch, range.from_seq, range.to_seq)
        .map_err(|gone| {
            let (message, details) = match gone {
                AimRangeGone::Epoch => (
                    "The epoch is not the epoch of this station run",
                    json!({"reason": "epoch", "epoch": state.hub.epoch()}),
                ),
                AimRangeGone::Expired { buffer_from_seq } => (
                    "The buffer does not have the start of the range",
                    json!({"reason": "expired", "buffer_from_seq": buffer_from_seq}),
                ),
            };
            let mut error = ApiError::new(StatusCode::GONE, "gone", message);
            error.details = details;
            error
        })?;
    Ok(binary(BATCHES, batches))
}

fn binary(content_type: &'static str, body: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StoredAimQuery {
    t_from_us: Option<i64>,
    t_to_us: Option<i64>,
}

/// `GET /api/v1/sessions/{id}/aim`. An omitted limit is open. The station
/// commits samples at least each `storage.stream_flush_ms`, so the newest
/// samples of a running session can be missing.
pub async fn session_aim(
    State(state): State<AppState>,
    Path(id): Path<String>,
    range: Result<Query<StoredAimQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Response, ApiError> {
    let range = query(range)?;
    let from_us = range.t_from_us.unwrap_or(i64::MIN);
    let to_us = range.t_to_us.unwrap_or(i64::MAX);
    if to_us < from_us {
        return Err(invalid(
            "t_to_us",
            "t_to_us must not be less than t_from_us",
        ));
    }
    let records = read(&state, move |store| store.aim_records(&id, from_us, to_us))
        .await?
        .ok_or_else(|| not_found("Session not found"))?;
    let mut body = Vec::with_capacity(records.len() * crate::protocol::AIM_RECORD_BYTES);
    crate::protocol::encode_aim_records(&records, &mut body);
    Ok(binary(RECORDS, body))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatsQuery {
    #[serde(default = "session_scope")]
    scope: String,
    #[serde(default)]
    kinds: Option<String>,
    #[serde(default = "crate::history_api::default_control_ms")]
    control_ms: u32,
}

fn session_scope() -> String {
    "session".to_owned()
}

/// `session`, `series:<n>` or `phase:<id>`.
fn parse_scope(text: &str) -> Result<Scope, ApiError> {
    let refused = || {
        invalid(
            "scope",
            "scope must be session, series:<number> or phase:<id>",
        )
    };
    match text.split_once(':') {
        None if text == "session" => Ok(Scope::Session),
        Some(("series", number)) => match number.parse() {
            Ok(0) | Err(_) => Err(refused()),
            Ok(number) => Ok(Scope::Series(number)),
        },
        Some(("phase", id)) if !id.is_empty() => Ok(Scope::Phase(id.to_owned())),
        _ => Err(refused()),
    }
}

/// The shot kinds of a comma-separated list. No list gives each kind that
/// is in the results: a calibration shot is not (FR-CAL-010).
fn parse_kinds(text: Option<&str>) -> Result<Vec<ShotKind>, ApiError> {
    let Some(text) = text else {
        return Ok(vec![ShotKind::Match, ShotKind::Sighter, ShotKind::Practice]);
    };
    text.split(',')
        .map(
            |name| match serde_json::from_value(Value::String(name.trim().to_owned())) {
                Ok(ShotKind::Calibration) | Err(_) => Err(invalid(
                    "kinds",
                    "kinds must be a list of match, sighter and practice",
                )),
                Ok(kind) => Ok(kind),
            },
        )
        .collect()
}

/// `GET /api/v1/sessions/{id}/stats`. 404 for an unknown session, series
/// or phase.
pub async fn session_stats(
    State(state): State<AppState>,
    Path(id): Path<String>,
    request: Result<Query<StatsQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    let request = query(request)?;
    let scope = parse_scope(&request.scope)?;
    let kinds = parse_kinds(request.kinds.as_deref())?;
    let control_ms = request.control_ms;
    crate::history_api::check_control_ms(control_ms)
        .map_err(|(_, message)| invalid("control_ms", message))?;
    let (session, wanted) = (id.clone(), kinds.clone());
    let answer = read(&state, move |store| {
        store.part_statistics(&session, &scope, &wanted, control_ms)
    })
    .await?;
    match answer {
        PartStatistics::NoSession => Err(not_found("Session not found")),
        PartStatistics::NoPart => Err(not_found("The session has no such series or phase")),
        PartStatistics::Found(statistics) => Ok(Json(json!({
            "session_id": id,
            "scope": request.scope,
            "kinds": kinds,
            "control_ms": control_ms,
            "statistics": statistics,
        }))),
    }
}
