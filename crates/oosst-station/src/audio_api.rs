//! The microphone routes `/api/v1/audio…` (docs/17 §4.1).

use crate::{
    audio, equipment_api, settings_api::patch_app_settings, shooters_api, sim, AppState, Command,
};
use anyhow::Context;
use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::oneshot;

/// Starts the simulated microphone, so the simulator needs no setup
/// before a camera session (FR-CAP-011).
pub(crate) async fn start_simulated_microphone(
    audio: &Arc<audio::AudioService>,
    settings: Arc<oosst_core::settings::Settings>,
) -> anyhow::Result<()> {
    let config = audio::AudioConfig::from_settings(sim::MICROPHONE_ID, &settings);
    let audio = Arc::clone(audio);
    tokio::task::spawn_blocking(move || audio.start(config, settings))
        .await
        .context("starting the simulated microphone")?
        .map_err(anyhow::Error::msg)
}

pub(crate) async fn audio_devices(
    State(state): State<AppState>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let audio = Arc::clone(&state.audio);
    tokio::task::spawn_blocking(move || audio.devices())
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map(Json)
        .map_err(|error| (StatusCode::SERVICE_UNAVAILABLE, error))
}

pub(crate) async fn audio_status(State(state): State<AppState>) -> Json<Value> {
    Json(state.audio.status())
}

/// The body of `POST /api/v1/audio/start`. An omitted field has the value
/// of [`audio::AudioConfig`].
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct StartRequest {
    device_id: String,
    threshold_dbfs: f64,
    refractory_ms: u32,
    av_offset_ms: f64,
    /// Removed: the station labels each candidate (FR-SHOT-015). A value,
    /// also `null`, gives 400.
    #[serde(deserialize_with = "crate::session_api::present")]
    fire_mode: Option<Value>,
}

impl Default for StartRequest {
    fn default() -> Self {
        let config = audio::AudioConfig::default();
        Self {
            device_id: config.device_id,
            threshold_dbfs: config.threshold_dbfs,
            refractory_ms: config.refractory_ms,
            av_offset_ms: config.av_offset_ms,
            fire_mode: None,
        }
    }
}

/// `POST /api/v1/audio/start`. The removed field `fire_mode` gives 400
/// `invalid_args`: the station labels each candidate (FR-SHOT-015).
pub(crate) async fn audio_start(
    State(state): State<AppState>,
    Json(request): Json<StartRequest>,
) -> Response {
    if request.fire_mode.is_some() {
        return shooters_api::ApiError::removed_field(
            "fire_mode",
            "The field fire_mode is removed. The station labels each sound as live or dry",
        )
        .into_response();
    }
    let config = audio::AudioConfig {
        device_id: request.device_id,
        threshold_dbfs: request.threshold_dbfs,
        refractory_ms: request.refractory_ms,
        av_offset_ms: request.av_offset_ms,
    };
    audio_start_with(&state, config).await.into_response()
}

pub(crate) async fn audio_start_with(
    state: &AppState,
    config: audio::AudioConfig,
) -> Result<Json<Value>, (StatusCode, String)> {
    let patch = config
        .settings_patch()
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    let settings = patch_app_settings(state, patch).await?;
    let audio = Arc::clone(&state.audio);
    tokio::task::spawn_blocking(move || audio.start(config, settings))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    Ok(Json(state.audio.status()))
}

pub(crate) async fn audio_stop(State(state): State<AppState>) -> Result<Json<Value>, StatusCode> {
    let audio = Arc::clone(&state.audio);
    tokio::task::spawn_blocking(move || audio.stop_by_user())
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(state.audio.status()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ThresholdRequest {
    threshold_dbfs: f64,
}

/// Live threshold change of the running capture (FR-SHOT-013 calibration).
pub(crate) async fn audio_set_threshold(
    State(state): State<AppState>,
    Json(request): Json<ThresholdRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    if !state.audio.is_running() {
        return Err((
            StatusCode::CONFLICT,
            "Audio capture is not running".to_owned(),
        ));
    }
    state
        .audio
        .set_threshold(request.threshold_dbfs)
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    let stored = patch_app_settings(
        &state,
        json!({"audio": {"abs_threshold_db": request.threshold_dbfs}}),
    )
    .await;
    if stored.is_err() {
        // The client gets the error, so the capture uses the stored value.
        state.audio.apply_settings(state.app_settings.current());
    }
    stored?;
    Ok(Json(state.audio.status()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PresetRequest {
    preset: oosst_core::settings::AudioPreset,
}

/// Selects an audio preset and writes its bundle (docs/09 §5.1a).
pub(crate) async fn audio_set_preset(
    State(state): State<AppState>,
    Json(request): Json<PresetRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let settings = patch_app_settings(
        &state,
        oosst_core::audio::gates::preset_patch(request.preset),
    )
    .await?;
    Ok(Json(json!({"settings": *settings})))
}

/// What-if replay of the recent audio events (FR-SHOT-012, docs/09 §5.3).
/// The settings validator checks the patch (A2). The session actor
/// replays the events with the patched settings (A5). Nothing is stored.
pub(crate) async fn audio_what_if(
    State(state): State<AppState>,
    Json(patch): Json<Value>,
) -> Response {
    let settings = match state.app_settings.current().apply_patch(&patch) {
        Ok(settings) => Arc::new(settings),
        Err(error) => {
            return (StatusCode::BAD_REQUEST, Json(json!({"errors": error.0}))).into_response();
        }
    };
    let fingerprints = oosst_core::audio::FireKind::ALL
        .into_iter()
        .filter_map(|kind| Some((kind, state.audio.fingerprint(kind)?)))
        .collect();
    let (reply, result) = oneshot::channel();
    let command = Command::WhatIf {
        settings,
        fingerprints,
        live_fire_mode: state.audio.live_fire_mode(),
        reply,
    };
    if state.commands.send(command).await.is_err() {
        return (StatusCode::SERVICE_UNAVAILABLE, "The session actor stopped").into_response();
    }
    match result.await {
        Ok(body) => Json(body).into_response(),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "The session actor stopped").into_response(),
    }
}

/// The candidate's audio snippet as WAV (docs/09 §8, FR-SHOT-009).
#[derive(Deserialize)]
pub(crate) struct EnvelopeQuery {
    since_us: Option<i64>,
}

/// The live envelope of the last 5 s (FR-SHOT-013, docs/17 §4).
pub(crate) async fn audio_envelope(
    State(state): State<AppState>,
    Query(query): Query<EnvelopeQuery>,
) -> Json<Value> {
    Json(state.audio.envelope_json(query.since_us))
}

pub(crate) async fn audio_snippet(State(state): State<AppState>, Path(id): Path<u64>) -> Response {
    match state.audio.snippet_wav(id) {
        Some(bytes) => ([(header::CONTENT_TYPE, "audio/wav")], bytes).into_response(),
        None => (StatusCode::NOT_FOUND, "No snippet for this sound event").into_response(),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TeachRequest {
    fire_kind: oosst_core::audio::FireKind,
}

/// Starts a teach run of one fire kind (FR-SHOT-005, docs/09 §5.1).
pub(crate) async fn audio_start_teach(
    State(state): State<AppState>,
    Json(request): Json<TeachRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    state
        .audio
        .start_teach(request.fire_kind)
        .map(Json)
        .map_err(|error| (StatusCode::CONFLICT, error))
}

/// "Save" of the teach run: the fingerprint goes to the current equipment
/// profile (FR-SHOT-005).
pub(crate) async fn audio_finish_teach(
    State(state): State<AppState>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let (kind, print) = equipment_api::change_fingerprints(&state, |audio| audio.finish_teach())
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?
        .map_err(|error| (StatusCode::CONFLICT, error))?;
    Ok(Json(json!({"fire_kind": kind, "fingerprint": print})))
}

/// Cancels the teach run (FR-SHOT-005).
pub(crate) async fn audio_cancel_teach(State(state): State<AppState>) -> StatusCode {
    if state.audio.cancel_teach() {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::NOT_FOUND
    }
}

/// Deletes the fingerprint of the fire kind from the current equipment
/// profile (FR-SHOT-005).
pub(crate) async fn audio_delete_fingerprint(
    State(state): State<AppState>,
    Path(fire_kind): Path<oosst_core::audio::FireKind>,
) -> StatusCode {
    let change = equipment_api::change_fingerprints(&state, |audio| {
        if audio.delete_fingerprint(fire_kind) {
            Ok(())
        } else {
            Err("No fingerprint".to_owned())
        }
    });
    match change.await {
        Ok(Ok(())) => StatusCode::NO_CONTENT,
        Ok(Err(_)) => StatusCode::NOT_FOUND,
        Err(error) => {
            tracing::warn!(%error, "shot fingerprints not stored");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

pub(crate) async fn audio_reset_peak(
    State(state): State<AppState>,
) -> Result<Json<Value>, (StatusCode, String)> {
    state
        .audio
        .reset_peak()
        .map_err(|error| (StatusCode::CONFLICT, error))?;
    Ok(Json(state.audio.status()))
}
