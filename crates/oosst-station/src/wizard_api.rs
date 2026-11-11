//! Calibration wizard REST handlers (FR-CAL-007, docs/10 §6, docs/17
//! §4.3). The session actor owns the wizard (A5). The handlers send
//! requests to it and store an accepted result as a `wizard` calibration
//! version.
//!
//! - `GET /api/v1/calibration/wizard` returns the wizard state.
//! - `POST /api/v1/calibration/wizard` `{target_id?, step?}` starts the
//!   chained wizard, or the one step `step`. Without an active session, it
//!   creates a camera session from the `quick_zero_then_free` preset.
//!   During a session, the session enters a calibration phase.
//! - `POST …/accept`, `POST …/retry` and `POST …/skip` act on the active
//!   step. An accepted result that changes the parameters is stored as a
//!   `wizard` version that applies from now.
//! - `DELETE /api/v1/calibration/wizard` stops the wizard and ends its
//!   calibration phase.

use crate::calibration_sync;
use crate::session_actor::{Command, WizardReply, WizardRequest, WizardStart};
use crate::session_api::{ask, snapshot};
use crate::shooters_api::ApiError;
use crate::AppState;
use axum::{body::Bytes, extract::State, http::StatusCode, Json};
use oosst_core::wizard::WizardStep;
use serde::Deserialize;
use serde_json::{json, Value};

/// The preset of a session that the wizard creates (docs/12 §3.5).
const WIZARD_PRESET: &str = "quick_zero_then_free";

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct StartRequest {
    #[serde(default)]
    target_id: Option<String>,
    /// One step alone; omitted = the chained wizard.
    #[serde(default)]
    step: Option<WizardStep>,
}

fn conflict(message: impl Into<String>) -> ApiError {
    ApiError::new(StatusCode::CONFLICT, "conflict", message)
}

fn unavailable((_, message): (StatusCode, String)) -> ApiError {
    ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "unavailable", message)
}

async fn send(state: &AppState, request: WizardRequest) -> Result<WizardReply, ApiError> {
    ask(state, |reply| Command::Wizard { request, reply })
        .await
        .map_err(unavailable)?
        .map_err(conflict)
}

/// The wizard state with the stored version (`null` without a version).
fn body(reply: &WizardReply, version: Value) -> Json<Value> {
    let mut body = json!(reply.state);
    body["version"] = version;
    Json(body)
}

pub async fn get(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let reply = send(&state, WizardRequest::Get).await?;
    Ok(body(&reply, Value::Null))
}

/// Creates the camera session of the wizard when no session is active and
/// returns the target of the wizard.
async fn wizard_session(state: &AppState, requested: Option<String>) -> Result<String, ApiError> {
    let session = snapshot(state).await.map_err(unavailable)?;
    if matches!(session.status.as_str(), "running" | "paused" | "created") {
        if requested
            .as_ref()
            .is_some_and(|target_id| *target_id != session.target_id)
        {
            return Err(conflict("The wizard target must be the session target"));
        }
        return Ok(session.target_id);
    }
    let target_id = requested.unwrap_or(session.target_id);
    let request = serde_json::from_value(json!({
        "title": "Calibration",
        "target_id": target_id,
        "input_mode": "camera",
        "preset": WIZARD_PRESET,
    }))
    .map_err(|error| ApiError::internal(error.to_string()))?;
    let Json(session) = crate::session_api::new_session(State(state.clone()), Json(request))
        .await
        .map_err(|(status, message)| ApiError::new(status, "invalid_state", message))?;
    Ok(session.target_id)
}

pub async fn start(State(state): State<AppState>, bytes: Bytes) -> Result<Json<Value>, ApiError> {
    let request: StartRequest = if bytes.is_empty() {
        StartRequest::default()
    } else {
        serde_json::from_slice(&bytes).map_err(|error| {
            ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", error.to_string())
        })?
    };
    if request
        .target_id
        .as_deref()
        .is_some_and(|id| crate::target_data(id).is_none())
    {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_args",
            "Unknown target id",
        ));
    }
    let active = send(&state, WizardRequest::Get).await?;
    if active.state.active {
        return Err(conflict("The calibration wizard runs already"));
    }
    let target_id = wizard_session(&state, request.target_id).await?;
    let (params, width, height) =
        calibration_sync::wizard_base(&state, &target_id).map_err(conflict)?;
    let black_diameter_mm = crate::target_data(&target_id)
        .and_then(|json| oosst_core::Target::load(json).ok())
        .map(|target| target.black.diameter_mm)
        .ok_or_else(|| conflict("The session target has no target data"))?;
    let start = WizardRequest::Start(Box::new(WizardStart {
        step: request.step,
        target_id,
        params,
        width,
        height,
        black_diameter_mm,
        storage: calibration_sync::wizard_storage(&state),
    }));
    let reply = send(&state, start).await?;
    Ok(body(&reply, Value::Null))
}

/// Accepts the result of the active step. A changed result is stored as a
/// `wizard` version when the storage rule allows it (docs/10 §8).
pub async fn accept(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let reply = send(&state, WizardRequest::Accept).await?;
    let stored = reply
        .state
        .storage
        .as_ref()
        .is_some_and(|storage| storage.stored);
    let version = match (&reply.changed, &reply.state.target_id) {
        (Some(params), Some(target_id)) if stored => {
            calibration_sync::store_wizard(&state, target_id, params.clone())
                .await
                .map_err(ApiError::internal)?
        }
        _ => Value::Null,
    };
    Ok(body(&reply, version))
}

pub async fn retry(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let reply = send(&state, WizardRequest::Retry).await?;
    Ok(body(&reply, Value::Null))
}

pub async fn skip(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let reply = send(&state, WizardRequest::Skip).await?;
    Ok(body(&reply, Value::Null))
}

pub async fn stop(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let reply = send(&state, WizardRequest::Stop).await?;
    Ok(body(&reply, Value::Null))
}
