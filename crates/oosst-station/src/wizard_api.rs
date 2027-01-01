//! Calibration wizard REST handlers (FR-CAL-007, docs/10 §6, docs/17
//! §4.3). The session actor owns the wizard (A5). The handlers send
//! requests to it and store an accepted result as a `wizard` calibration
//! version.
//!
//! - `GET /api/v1/calibration/wizard` returns the wizard state.
//! - `POST /api/v1/calibration/wizard` `{target_id?, step?}` starts the
//!   chained wizard, or the one step `step`. Without an active session, it
//!   creates a camera session from the `quick_zero_then_free` preset.
//!   During a session, the session enters a calibration phase. In a
//!   target-swap break, only the step `scale_lock` starts, and the session
//!   stays in the break (FR-MOD-008).
//! - `POST …/accept`, `POST …/retry` and `POST …/skip` act on the active
//!   step. An accepted result that changes the parameters is stored as a
//!   version that applies from now: reason `mpi` for the zeroing step
//!   (FR-CAL-010), else reason `wizard`. The version has the current
//!   parameters with only the value of the accepted step changed.
//! - In the device check and in the teach step, each request also gives the
//!   measured camera state or the taught shots to the wizard.
//! - A shot sound can also accept the active step (FR-CAL-017). The answer
//!   has the last one in `trigger`.
//! - `DELETE /api/v1/calibration/wizard` stops the wizard and ends its
//!   calibration phase.
//! - On a new station, the camera has no scale for the target. The wizard
//!   then starts too, and its scale lock is necessary. When it stops before
//!   the scale lock, its session is discarded.

use crate::calibration_sync;
use crate::history::calibration::VersionReason;
use crate::json_body::JsonOrDefault;
use crate::session_actor::{Command, WizardMeasured, WizardReply, WizardRequest, WizardStart};
use crate::session_api::{ask, snapshot};
use crate::shooters_api::ApiError;
use crate::wizard_device;
use crate::AppState;
use axum::{extract::State, http::StatusCode, Json};
use oosst_core::wizard::WizardStep;
use serde::Deserialize;
use serde_json::{json, Value};

/// The preset of a session that the wizard creates (docs/12 §3.5).
const WIZARD_PRESET: &str = "quick_zero_then_free";

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartRequest {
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

/// Refuses a direct zero entry while the wizard still sets the zero: its
/// result starts from the zero of the wizard start, so the entry would be
/// lost (FR-CAL-010).
pub(crate) async fn expect_no_zeroing(state: &AppState) -> Result<(), String> {
    ask(state, |reply| Command::Wizard {
        request: WizardRequest::ExpectNoZeroing,
        reply,
    })
    .await
    .map_err(|(_, error)| error)?
    .map(|_| ())
}

/// Gives the measured camera state to the device check, or the taught shots
/// to the teach step, when one of them is active. `fresh` reads the
/// exposure controls again; else the station reads them one time for each
/// start of the step.
async fn measure(
    state: &AppState,
    reply: WizardReply,
    fresh: bool,
) -> Result<WizardReply, ApiError> {
    let Some(view) = &reply.state.wizard else {
        return Ok(reply);
    };
    let measured = match view.current {
        Some(WizardStep::DeviceCheck) => {
            let known = view.device_check.as_ref().map(|check| &check.input);
            WizardMeasured::Device(
                wizard_device::device_input(state, known.filter(|_| !fresh)).await,
            )
        }
        Some(WizardStep::TeachShots) => WizardMeasured::Taught(wizard_device::taught_shots(state)),
        _ => return Ok(reply),
    };
    let next = send(state, WizardRequest::Measured(Box::new(measured))).await?;
    Ok(WizardReply {
        state: next.state,
        ..reply
    })
}

/// The wizard state with the stored version (`null` without a version).
fn body(reply: &WizardReply, version: Value) -> Json<Value> {
    let mut body = json!(reply.state);
    body["version"] = version;
    Json(body)
}

pub async fn get(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let reply = send(&state, WizardRequest::Get).await?;
    let reply = measure(&state, reply, false).await?;
    Ok(body(&reply, Value::Null))
}

/// Creates the camera session of the wizard when no session is active and
/// returns the target of the wizard. The flag is true when this call
/// created the session.
async fn wizard_session(
    state: &AppState,
    requested: Option<String>,
) -> Result<(String, bool), ApiError> {
    let session = snapshot(state).await.map_err(unavailable)?;
    if matches!(session.status.as_str(), "running" | "paused" | "created") {
        if requested
            .as_ref()
            .is_some_and(|target_id| *target_id != session.target_id)
        {
            return Err(conflict("The wizard target must be the session target"));
        }
        return Ok((session.target_id, false));
    }
    let target_id = requested.unwrap_or(session.target_id);
    let request = serde_json::from_value::<crate::session_api::NewSessionRequest>(json!({
        "title": "Calibration",
        "target_id": target_id,
        "input_mode": "camera",
        "preset": WIZARD_PRESET,
    }))
    .map_err(|error| ApiError::internal(error.to_string()))?
    .allow_without_scale();
    // The wizard routes are owner only, so no command check is necessary.
    let session = crate::session_api::create_session(state, request)
        .await
        .map_err(|(status, message)| ApiError::new(status, "invalid_state", message))?;
    Ok((session.target_id, true))
}

/// Ends and discards the session of a failed wizard start, or of a wizard
/// that ended without a scale, so no empty calibration session stays in the
/// history.
async fn discard_session(state: &AppState) {
    for (name, args) in [
        ("session.end", Value::Null),
        ("session.discard", json!({"confirm": true})),
    ] {
        let name = name.to_owned();
        let result = ask(state, |reply| Command::Action { name, args, reply }).await;
        if !matches!(result, Ok(Ok(()))) {
            tracing::warn!(?result, "empty calibration session not discarded");
            return;
        }
    }
}

pub async fn start(
    State(state): State<AppState>,
    JsonOrDefault(request): JsonOrDefault<StartRequest>,
) -> Result<Json<Value>, ApiError> {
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
    // A step that needs aim points starts no session without a scale.
    if request.step.is_some_and(|step| !step.runs_without_scale()) {
        let session = snapshot(&state).await.map_err(unavailable)?;
        let target_id = request.target_id.as_deref().unwrap_or(&session.target_id);
        if !state.camera_settings.has_scale(target_id) {
            return Err(conflict(
                "The camera has no scale for this target. Run the step Scale lock first.",
            ));
        }
    }
    let (target_id, created) = wizard_session(&state, request.target_id).await?;
    let started = start_wizard(&state, request.step, target_id).await;
    if started.is_err() && created {
        discard_session(&state).await;
    }
    let reply = measure(&state, started?, false).await?;
    Ok(body(&reply, Value::Null))
}

async fn start_wizard(
    state: &AppState,
    step: Option<WizardStep>,
    target_id: String,
) -> Result<WizardReply, ApiError> {
    let (params, width, height, scale_missing) =
        calibration_sync::wizard_start_base(state, &target_id).map_err(conflict)?;
    let target = crate::target_data(&target_id)
        .and_then(|json| oosst_core::Target::load(&json).ok())
        .ok_or_else(|| conflict("The session target has no target data"))?;
    let start = WizardRequest::Start(Box::new(WizardStart {
        step,
        target_id,
        params,
        width,
        height,
        black_diameter_mm: target.black.diameter_mm,
        mpi_shots: state.app_settings.current().calibration.mpi_shots,
        large_limit_mm: oosst_core::correction::large_correction_limit_mm(&target),
        storage: calibration_sync::wizard_storage(state),
        scale_missing,
    }));
    send(state, start).await
}

/// Accepts the result of the active step. A changed result is stored as a
/// `wizard` version when the storage rule allows it (docs/10 §8).
pub async fn accept(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    // The decision uses the values of now.
    let before = send(&state, WizardRequest::Get).await?;
    measure(&state, before, true).await?;
    let reply = send(&state, WizardRequest::Accept).await?;
    let reply = measure(&state, reply, false).await?;
    let version = store_accepted(&state, &reply).await?;
    Ok(body(&reply, version))
}

/// Accepts the result of `step` after a trigger (FR-CAL-017), stores it as
/// [`accept`] does, and then tells the clients.
pub async fn accept_trigger(state: &AppState, step: WizardStep) {
    let accepted = async {
        let reply = send(state, WizardRequest::AcceptStep(step)).await?;
        let reply = measure(state, reply, false).await?;
        let version = store_accepted(state, &reply).await?;
        let version = version["reason"].as_str().map(str::to_owned);
        send(state, WizardRequest::Triggered { step, version }).await
    };
    if let Err(error) = accepted.await {
        // For example, the user clicked "Accept" at the same time.
        tracing::warn!(?step, ?error, "the trigger did not accept the wizard step");
    }
}

/// Stores the parameters that an accept changed. Returns the version, or
/// `null` without one.
async fn store_accepted(state: &AppState, reply: &WizardReply) -> Result<Value, ApiError> {
    let stored = reply
        .state
        .storage
        .as_ref()
        .is_some_and(|storage| storage.stored);
    // The MPI zero is a zeroing change (FR-CAL-010, docs/10 §6.6).
    let reason = match reply.accepted {
        Some(WizardStep::Zeroing) => VersionReason::Mpi,
        _ => VersionReason::Wizard,
    };
    let version = match (&reply.changed, reply.accepted, &reply.state.target_id) {
        (Some(accepted), Some(step), Some(target_id)) if stored => {
            // Another client can store a version while the wizard runs, for
            // example a zero change. Only the accepted value changes.
            let turn = calibration_sync::turn(state).await;
            let (mut params, ..) =
                calibration_sync::wizard_start_base(state, target_id).map_err(conflict)?;
            step.copy_result(accepted, &mut params);
            let av_offset_us = params.av_offset_us;
            let row = calibration_sync::store_wizard(state, &turn, target_id, params, reason)
                .await
                .map_err(ApiError::internal)?;
            drop(turn);
            if step == WizardStep::TapTest {
                calibration_sync::share_av_offset(state, av_offset_us, reason)
                    .await
                    .map_err(ApiError::internal)?;
            }
            row
        }
        _ => Value::Null,
    };
    Ok(version)
}

pub async fn retry(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let reply = send(&state, WizardRequest::Retry).await?;
    let reply = measure(&state, reply, false).await?;
    Ok(body(&reply, Value::Null))
}

pub async fn skip(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let reply = send(&state, WizardRequest::Skip).await?;
    let reply = measure(&state, reply, false).await?;
    Ok(body(&reply, Value::Null))
}

pub async fn stop(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let mut reply = send(&state, WizardRequest::Stop).await?;
    // The wizard ended before the first scale lock of this camera and
    // target. Its session has no aim points, so it does not continue
    // (FR-CAL-007).
    let session = snapshot(&state).await.map_err(unavailable)?;
    if matches!(session.status.as_str(), "running" | "paused")
        && session.preset_id.as_deref() == Some(WIZARD_PRESET)
        && session.input_mode == "camera"
        && !state.camera_settings.has_scale(&session.target_id)
    {
        discard_session(&state).await;
        reply = send(&state, WizardRequest::Get).await?;
    }
    Ok(body(&reply, Value::Null))
}
