//! The settings routes `/api/v1/settings…` (docs/17 §4.2, §4.7).

use crate::{access, camera_api::camera_call, equipment_api, AppState, Command};
use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::oneshot;

/// Applies a validated settings patch, saves it and gives it to the audio
/// service and the vision worker (A3: one settings document).
pub(crate) async fn patch_app_settings(
    state: &AppState,
    patch: Value,
) -> Result<Arc<oosst_core::settings::Settings>, (StatusCode, String)> {
    equipment_api::patch_settings(state, patch)
        .await
        .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))
}

/// The JSON Schema of every setting (docs/14 §6, docs/17 §4.2).
pub(crate) async fn settings_schema() -> Json<Value> {
    Json(oosst_core::settings::Settings::schema())
}

/// `trace.gap_break_ms` as an explicit live-trace gap (µs), or `None` for auto.
pub(crate) fn gap_break_override(settings: &oosst_core::settings::Settings) -> Option<i64> {
    match settings.trace.gap_break_ms {
        oosst_core::settings::AutoOr::Value(ms) => Some(i64::from(ms) * 1000),
        oosst_core::settings::AutoOr::Auto => None,
    }
}

/// Effective station-wide settings plus any load problem (A10).
pub(crate) async fn app_settings_get(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "settings": *state.app_settings.current(),
        "sources": setting_sources(&state),
        "load_error": state.app_settings.load_error(),
    }))
}

/// Validated RFC 7386 merge patch (docs/17 §4.2); invalid patches change
/// nothing and return every violation.
pub(crate) async fn app_settings_patch(
    State(state): State<AppState>,
    axum::Extension(role): axum::Extension<access::Role>,
    Json(patch): Json<Value>,
) -> Response {
    // A coach cannot change `network.*` and `station.*` (FR-NET-003).
    if !access::settings_patch_allowed(role, &patch) {
        state.stats.role_refused();
        return access::not_allowed(role, "the network, station and storage settings");
    }
    // Live settings reach the vision worker on its next frame.
    match equipment_api::patch_settings(&state, patch).await {
        Ok(settings) => Json(json!({
            "settings": *settings,
            "sources": setting_sources(&state),
        }))
        .into_response(),
        Err(error) => (StatusCode::BAD_REQUEST, Json(json!({"errors": error.0}))).into_response(),
    }
}

/// The source layer of each setting without its default (FR-SET-012).
pub(crate) fn setting_sources(state: &AppState) -> Value {
    json!(oosst_core::settings::Settings::leaf_sources(
        &state.app_settings.base(),
        &state.app_settings.equipment_layer(),
    ))
}

pub(crate) async fn settings(State(state): State<AppState>) -> Json<Value> {
    Json(serde_json::to_value(state.camera_settings.snapshot()).unwrap_or(Value::Null))
}

pub(crate) async fn trace_settings(
    State(state): State<AppState>,
) -> Json<oosst_core::trace::TraceSettings> {
    Json(state.camera_settings.snapshot().trace)
}

/// `PUT /api/v1/settings/trace` body.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TraceSettingsRequest {
    outside_hold_ms: u32,
}

pub(crate) async fn update_trace_settings(
    State(state): State<AppState>,
    Json(request): Json<TraceSettingsRequest>,
) -> Result<Json<oosst_core::trace::TraceSettings>, (StatusCode, String)> {
    let settings = oosst_core::trace::TraceSettings {
        outside_hold_ms: request.outside_hold_ms,
    };
    camera_call(&state, move |store| store.save_trace_settings(settings))
        .await?
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    let (reply, result) = oneshot::channel();
    state
        .commands
        .send(Command::TraceSettings { settings, reply })
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    result
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    Ok(Json(settings))
}
