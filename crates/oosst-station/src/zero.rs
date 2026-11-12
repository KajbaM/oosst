//! `POST /api/v1/session/zero`: manual zero nudge and numeric zero entry
//! (FR-CAL-012, FR-LIVE-007) with a calibration scope (FR-CAL-014).
//!
//! The core calculates the new zero (`zero_after_change`) and plans the
//! change (`plan_zero_change`). The session actor applies the plan through
//! the same path as a last-shot correction (`POST
//! /api/v1/session/correct-shot`). Camera sessions start from Z of the
//! current calibration version, else of the camera calibration of the
//! selected device and target, and store the new Z in both. Simulator
//! sessions keep Z in the session (docs/10 §6.6–6.7).

use crate::history::calibration::VersionReason;
use crate::session_actor::Command;
use crate::session_api::{ask, snapshot, ApiError};
use crate::{camera, AppState};
use axum::{extract::State, http::StatusCode, Json};
use oosst_core::{
    correction::{zero_after_change, CorrectionScope, ZeroChange},
    AimPosition,
};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct ZeroRequest {
    pub change: ZeroChange,
    /// `from_now`, `series` or `session`. When it is not set, the station
    /// uses `calibration.default_scope`. The station uses `from_now` for
    /// `from_shot`.
    #[serde(default)]
    pub scope: Option<CorrectionScope>,
}

fn default_scope(state: &AppState) -> CorrectionScope {
    use oosst_core::settings::CalibrationScope;
    match state.app_settings.current().calibration.default_scope {
        CalibrationScope::FromNow => CorrectionScope::FromNow,
        CalibrationScope::Series => CorrectionScope::Series,
        CalibrationScope::Session => CorrectionScope::Session,
    }
}

/// Applies a manual zero change to the current session.
pub async fn change_zero(
    State(state): State<AppState>,
    Json(request): Json<ZeroRequest>,
) -> Result<Json<Value>, ApiError> {
    let scope = request.scope.unwrap_or_else(|| default_scope(&state));
    let current = snapshot(&state).await?;
    if current.session_id.is_none() {
        return Err((StatusCode::CONFLICT, "No session is active".to_owned()));
    }
    // Z of a camera session is in the camera calibration.
    let camera = if current.input_mode == "camera" {
        let settings = state.camera_settings.snapshot();
        let device = settings
            .selected_device_id
            .clone()
            .ok_or_else(|| (StatusCode::CONFLICT, "No camera is selected".to_owned()))?;
        let calibration = settings
            .calibrations
            .get(&format!("{device}|{}", current.target_id))
            .ok_or_else(|| {
                (
                    StatusCode::CONFLICT,
                    "The camera has no calibration for this target".to_owned(),
                )
            })?;
        Some((device, calibration.zero_x_mm, calibration.zero_y_mm))
    } else {
        None
    };
    // The current version is the source of truth for Z (docs/10 §8).
    let version_zero = crate::calibration_sync::version_zero(&state, &current.target_id);
    let zero_old = match (&camera, version_zero) {
        (Some(_), Some([x_mm, y_mm])) => AimPosition { x_mm, y_mm },
        (Some((_, x_mm, y_mm)), None) => AimPosition {
            x_mm: *x_mm,
            y_mm: *y_mm,
        },
        (None, _) => AimPosition {
            x_mm: current.zero_x_mm,
            y_mm: current.zero_y_mm,
        },
    };
    let zero_new = zero_after_change(zero_old, request.change).map_err(|error| {
        (
            StatusCode::BAD_REQUEST,
            format!("Invalid zero change: {error:?}"),
        )
    })?;
    let plan = ask(&state, |reply| Command::ChangeZero {
        zero_old,
        zero_new,
        scope,
        reply,
    })
    .await?
    .map_err(|message| (StatusCode::CONFLICT, message))?;
    let mut camera_zero = Value::Null;
    if let Some((device, _, _)) = camera {
        let updated = camera::set_zero(
            &device,
            &current.target_id,
            plan.zero_x_mm,
            plan.zero_y_mm,
            &state.camera_settings,
        )
        .map_err(|error| (StatusCode::CONFLICT, error))?;
        let reason = match request.change {
            ZeroChange::Nudge { .. } => VersionReason::Nudge,
            ZeroChange::Set { .. } => VersionReason::Manual,
        };
        crate::calibration_sync::record(
            &state,
            &device,
            &current.target_id,
            reason,
            crate::calibration_sync::CameraChange::Zero,
        )
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?;
        camera_zero = json!({"zero_x_mm": updated.zero_x_mm, "zero_y_mm": updated.zero_y_mm});
    }
    let session = snapshot(&state).await?;
    Ok(Json(
        json!({"correction": plan, "camera_zero": camera_zero, "session": session}),
    ))
}
