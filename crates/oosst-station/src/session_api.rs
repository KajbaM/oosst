//! Session REST handlers (docs/17 §4.4). Every handler sends a message to
//! the session actor (A5) and answers with the actor's snapshot.
//!
//! - `GET /api/v1/session`: current snapshot (docs/17 §3.4).
//! - `POST /api/v1/session`: `session.new` with `preset` and `overrides`.
//! - `POST /api/v1/session/action` `{name, args}`: any docs/17 §3.7 session
//!   command (`session.*`, `shot.*`, `timer.*`, `target.confirm`, `sim.shot`).
//! - `POST /api/v1/session/camera-shot`, `POST /api/v1/session/correct-shot`.
//! - `GET /api/v1/presets`, `GET /api/v1/presets/{id}`.

use crate::session_actor::{Command, NewSessionSpec, Snapshot};
use crate::{camera, presets, target_data, AppState};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::oneshot;

pub(crate) type ApiError = (StatusCode, String);

#[derive(Deserialize)]
pub struct CorrectShotRequest {
    x_mm: f64,
    y_mm: f64,
    #[serde(default)]
    scope: oosst_core::correction::CorrectionScope,
}

/// `session.new` overrides (docs/17 §3.7, FR-SES-001).
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionOverrides {
    /// Projectile diameter, mm (FR-SCO-006).
    #[serde(default)]
    projectile_mm: Option<f64>,
}

#[derive(Deserialize)]
pub struct NewSessionRequest {
    #[serde(default = "default_title")]
    title: String,
    #[serde(default = "default_target")]
    target_id: String,
    #[serde(default = "default_input_mode")]
    input_mode: String,
    /// Preset id; omitted = `session.default_preset` (free training).
    #[serde(default)]
    preset: Option<String>,
    #[serde(default)]
    overrides: SessionOverrides,
}

#[derive(Deserialize)]
pub struct ActionRequest {
    name: String,
    #[serde(default)]
    args: Value,
}

pub fn default_title() -> String {
    "Practice session".to_owned()
}

pub fn default_target() -> String {
    "issf_10m_air_pistol".to_owned()
}

fn default_input_mode() -> String {
    "simulator".to_owned()
}

fn unavailable() -> ApiError {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        "Station is unavailable".to_owned(),
    )
}

/// Sends a command built around a reply channel and awaits the reply.
pub(crate) async fn ask<T>(
    state: &AppState,
    build: impl FnOnce(oneshot::Sender<T>) -> Command,
) -> Result<T, ApiError> {
    let (reply, result) = oneshot::channel();
    state
        .commands
        .send(build(reply))
        .await
        .map_err(|_| unavailable())?;
    result.await.map_err(|_| unavailable())
}

pub async fn session(State(state): State<AppState>) -> Result<Json<Snapshot>, StatusCode> {
    ask(&state, Command::Snapshot)
        .await
        .map(Json)
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)
}

pub(crate) async fn snapshot(state: &AppState) -> Result<Snapshot, ApiError> {
    ask(state, Command::Snapshot).await
}

pub async fn presets_list() -> Json<Value> {
    Json(presets::list())
}

pub async fn preset(Path(id): Path<String>) -> Result<Json<Value>, StatusCode> {
    presets::document(&id)
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

pub async fn new_session(
    State(state): State<AppState>,
    Json(request): Json<NewSessionRequest>,
) -> Result<Json<Snapshot>, ApiError> {
    if target_data(&request.target_id).is_none() {
        return Err((StatusCode::BAD_REQUEST, "Unknown target id".to_owned()));
    }
    if let Some(id) = request.preset.as_deref() {
        presets::built_in(id).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    }
    if request
        .overrides
        .projectile_mm
        .is_some_and(|mm| !mm.is_finite() || mm <= 0.0 || mm > 20.0)
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "Projectile diameter must be between 0 and 20 mm".to_owned(),
        ));
    }
    match request.input_mode.as_str() {
        "simulator" => {}
        "camera" => {
            let settings = state.camera_settings.snapshot();
            let camera_id = settings.selected_device_id.ok_or_else(|| {
                (
                    StatusCode::CONFLICT,
                    "Select a camera in Settings first".to_owned(),
                )
            })?;
            if !settings
                .calibrations
                .contains_key(&format!("{camera_id}|{}", request.target_id))
            {
                return Err((
                    StatusCode::CONFLICT,
                    "Lock the camera scale for this target in Settings first".to_owned(),
                ));
            }
            // The equipment control values apply before the first frame
            // (FR-PRO-002, FR-CAP-007).
            crate::equipment_api::apply_camera(&state).await;
        }
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                "Input mode must be simulator or camera".to_owned(),
            ))
        }
    }
    let spec = NewSessionSpec {
        title: request.title,
        target_id: request.target_id,
        input_mode: request.input_mode,
        preset_id: request.preset,
        projectile_mm: request.overrides.projectile_mm,
    };
    ask(&state, |reply| Command::NewSession { spec, reply })
        .await?
        .map_err(|message| (StatusCode::CONFLICT, message))?;
    snapshot(&state).await.map(Json)
}

pub async fn action(
    State(state): State<AppState>,
    Json(request): Json<ActionRequest>,
) -> Result<Json<Snapshot>, ApiError> {
    let ActionRequest { name, args } = request;
    ask(&state, |reply| Command::Action { name, args, reply })
        .await?
        .map_err(|message| (StatusCode::CONFLICT, message))?;
    snapshot(&state).await.map(Json)
}

/// Shot placement correction (FR-CAL-011/014): moves the last shot to the
/// given position; the zero change applies to `scope` and future shots. For
/// camera sessions the camera calibration zero is updated as well.
pub async fn correct_shot(
    State(state): State<AppState>,
    Json(request): Json<CorrectShotRequest>,
) -> Result<Json<Value>, ApiError> {
    let plan = ask(&state, |reply| Command::CorrectShot {
        x_mm: request.x_mm,
        y_mm: request.y_mm,
        scope: request.scope,
        reply,
    })
    .await?
    .map_err(|message| (StatusCode::CONFLICT, message))?;
    let current = snapshot(&state).await?;
    let mut camera_zero = Value::Null;
    if current.input_mode == "camera" {
        // Z lives in the camera calibration: Z_new = Z_old + Δ (docs/10 §6.6).
        let settings = state.camera_settings.snapshot();
        if let Some(device) = settings.selected_device_id.as_deref() {
            if let Some(calibration) = settings
                .calibrations
                .get(&format!("{device}|{}", current.target_id))
            {
                let updated = camera::set_zero(
                    device,
                    &current.target_id,
                    calibration.zero_x_mm + plan.dx_mm,
                    calibration.zero_y_mm + plan.dy_mm,
                    &state.camera_settings,
                )
                .map_err(|error| (StatusCode::CONFLICT, error))?;
                camera_zero =
                    json!({"zero_x_mm": updated.zero_x_mm, "zero_y_mm": updated.zero_y_mm});
            }
        }
    }
    Ok(Json(
        json!({"correction": plan, "camera_zero": camera_zero, "session": current}),
    ))
}

pub async fn camera_shot(State(state): State<AppState>) -> Result<Json<Snapshot>, ApiError> {
    let current = snapshot(&state).await?;
    if current.status != "running" {
        return Err((
            StatusCode::CONFLICT,
            "Start a session before recording a camera shot".to_owned(),
        ));
    }
    if current.input_mode != "camera" {
        return Err((
            StatusCode::CONFLICT,
            "Choose Camera input when creating this session".to_owned(),
        ));
    }
    let camera_id = state
        .camera_settings
        .snapshot()
        .selected_device_id
        .ok_or_else(|| {
            (
                StatusCode::CONFLICT,
                "Select a camera in Settings first".to_owned(),
            )
        })?;
    let aim = camera::capture_aim(&camera_id, &current.target_id, &state.camera_settings)
        .map_err(|error| (StatusCode::CONFLICT, error))?;
    ask(&state, |reply| Command::CameraShot {
        x_mm: aim.x_mm,
        y_mm: aim.y_mm,
        reply,
    })
    .await?
    .map_err(|message| (StatusCode::CONFLICT, message))?;
    snapshot(&state).await.map(Json)
}
