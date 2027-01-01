//! `POST /api/v1/session/zero`: manual zero nudge and numeric zero entry
//! (FR-CAL-012, FR-LIVE-007) with a calibration scope (FR-CAL-014), and
//! the command `calib.mpi_zero` (FR-COACH-008, FR-CAL-010).
//!
//! The core calculates the new zero (`zero_after_change`) and plans the
//! change (`plan_zero_change`). The session actor applies the plan through
//! the same path as a last-shot correction (`POST
//! /api/v1/session/correct-shot`). Camera sessions start from Z of the
//! current calibration version, else of the camera calibration of the
//! selected device and target, and store the new Z in both. Simulator
//! sessions keep Z in the session (docs/10 §6.6–6.7).

use crate::history::calibration::VersionReason;
use crate::session_actor::{mpi::MpiSelection, Command};
use crate::session_api::{ask, snapshot, ApiError};
use crate::{calibration_sync, camera, AppState};
use axum::{extract::State, http::StatusCode, Json};
use oosst_core::{
    correction::{zero_after_change, CorrectionPlan, CorrectionScope, ZeroChange},
    AimPosition,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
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

/// One zero change at a time. A change reads Z, moves the shots and then
/// stores the new Z. Two changes that read the same Z would move the shots
/// two times and store Z one time (FR-CAL-014).
static CHANGE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The session, the selected camera of a camera session, and Z before a
/// zero change. The next zero change waits until this value is dropped, so
/// keep it until the new Z is stored.
pub(crate) struct ZeroBase {
    _turn: Turn,
    session_id: String,
    target_id: String,
    /// The selected camera of a camera session. Z is in its calibration.
    camera: Option<String>,
    pub(crate) zero_old: AimPosition,
}

/// Reads Z before a zero change. Camera sessions start from Z of the
/// current calibration version, else of the camera calibration.
/// Simulator sessions start from the session zero.
pub(crate) async fn zero_base(state: &AppState) -> Result<ZeroBase, ApiError> {
    zero_base_in(state, CHANGE.lock().await).await
}

/// The turn of one zero change. The next change waits for it.
type Turn = tokio::sync::MutexGuard<'static, ()>;

async fn zero_base_in(state: &AppState, turn: Turn) -> Result<ZeroBase, ApiError> {
    let current = snapshot(state).await?;
    let Some(session_id) = current.session_id.clone() else {
        return Err((StatusCode::CONFLICT, "No session is active".to_owned()));
    };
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
    let version_zero = calibration_sync::version_zero(state, &current.target_id);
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
    Ok(ZeroBase {
        _turn: turn,
        session_id,
        target_id: current.target_id,
        camera: camera.map(|(device, _, _)| device),
        zero_old,
    })
}

/// Stores the new zero of a camera session in the camera calibration and
/// as a calibration version with `reason` (docs/10 §8). Returns the
/// camera zero, or null for a simulator session.
pub(crate) async fn store_zero(
    state: &AppState,
    base: &ZeroBase,
    plan: &CorrectionPlan,
    reason: VersionReason,
) -> Result<Value, ApiError> {
    let Some(device) = &base.camera else {
        return Ok(Value::Null);
    };
    let turn = calibration_sync::turn(state).await;
    let updated = camera::set_zero(
        device,
        &base.target_id,
        plan.zero_x_mm,
        plan.zero_y_mm,
        &state.camera_settings,
    )
    .map_err(|error| (StatusCode::CONFLICT, error))?;
    let internal = |error| (StatusCode::INTERNAL_SERVER_ERROR, error);
    if matches!(reason, VersionReason::Mpi | VersionReason::Hole) {
        // The MPI zero and the zero of the hole detection store their
        // version as the MPI zero of the wizard does (FR-CAL-010), also in
        // simulator mode with a library that is not the default library.
        if calibration_sync::wizard_storage(state).stored {
            let (mut params, _, _) = calibration_sync::wizard_base(state, &base.target_id)
                .map_err(|error| (StatusCode::CONFLICT, error))?;
            params.zero_mm = [plan.zero_x_mm, plan.zero_y_mm];
            calibration_sync::store_wizard(state, &turn, &base.target_id, params, reason)
                .await
                .map_err(internal)?;
        }
    } else {
        calibration_sync::record(
            state,
            &turn,
            device,
            &base.target_id,
            reason,
            calibration_sync::CameraChange::Zero,
        )
        .await
        .map_err(internal)?;
    }
    Ok(json!({"zero_x_mm": updated.zero_x_mm, "zero_y_mm": updated.zero_y_mm}))
}

/// Applies a manual zero change to the current session.
pub async fn change_zero(
    State(state): State<AppState>,
    Json(request): Json<ZeroRequest>,
) -> Result<Json<Value>, ApiError> {
    let scope = request.scope.unwrap_or_else(|| default_scope(&state));
    let base = zero_base(&state).await?;
    let (plan, camera_zero) = change_from(&state, &base, request.change, scope).await?;
    let session = snapshot(&state).await?;
    Ok(Json(
        json!({"correction": plan, "camera_zero": camera_zero, "session": session}),
    ))
}

/// Changes the zero of the session of `base` and stores the new zero.
async fn change_from(
    state: &AppState,
    base: &ZeroBase,
    change: ZeroChange,
    scope: CorrectionScope,
) -> Result<(CorrectionPlan, Value), ApiError> {
    let zero_old = base.zero_old;
    let zero_new = zero_after_change(zero_old, change).map_err(|error| {
        (
            StatusCode::BAD_REQUEST,
            format!("Invalid zero change: {error:?}"),
        )
    })?;
    let plan = ask(state, |reply| Command::ChangeZero {
        zero_old,
        zero_new,
        scope,
        reply,
    })
    .await?
    .map_err(|message| (StatusCode::CONFLICT, message))?;
    let reason = match change {
        ZeroChange::Nudge { .. } => VersionReason::Nudge,
        ZeroChange::Set { .. } => VersionReason::Manual,
    };
    let camera_zero = store_zero(state, base, &plan, reason).await?;
    Ok((plan, camera_zero))
}

/// The result of [`set_in_session`].
pub(crate) enum TypedZero {
    /// The session and the calibration have the zero.
    Applied,
    /// No active session uses the camera and the target. The caller stores
    /// the zero and keeps the turn until then.
    NoSession(Turn),
}

/// Applies a zero that the user typed in Settings as a change from now on,
/// when an active session uses the camera `device` and the target. Thus a
/// later MPI zero or last-shot correction starts from the zero of its shots
/// (FR-CAL-010, FR-CAL-011, FR-CAL-012).
pub(crate) async fn set_in_session(
    state: &AppState,
    device: &str,
    target_id: &str,
    zero: AimPosition,
) -> Result<TypedZero, ApiError> {
    let turn = CHANGE.lock().await;
    let session = snapshot(state).await?;
    let selected = state.camera_settings.snapshot().selected_device_id;
    let active = matches!(session.status.as_str(), "created" | "running" | "paused");
    let uses = session.input_mode == "camera"
        && session.target_id == target_id
        && selected.as_deref() == Some(device)
        && state
            .camera_settings
            .calibration_for(device, target_id)
            .is_some();
    if !(active && uses) {
        return Ok(TypedZero::NoSession(turn));
    }
    let base = zero_base_in(state, turn).await?;
    let change = ZeroChange::Set {
        x_mm: zero.x_mm,
        y_mm: zero.y_mm,
    };
    change_from(state, &base, change, CorrectionScope::FromNow).await?;
    Ok(TypedZero::Applied)
}

/// The zero of the session `session_id`, for the hole detection. None when
/// it is not the current session.
pub(crate) async fn current_zero(state: &AppState, session_id: &str) -> Option<AimPosition> {
    let base = zero_base(state).await.ok()?;
    (base.session_id == session_id).then_some(base.zero_old)
}

/// Applies the zero of the hole detection from now on (FR-CAL-013,
/// docs/10 §6.6a). The recorded shots do not move. It stores a version
/// with the reason `hole`. It changes nothing when `session_id` is not the
/// current session or the zero is not `expected` any more.
pub(crate) async fn apply_hole_zero(
    state: &AppState,
    session_id: &str,
    expected: AimPosition,
    zero_new: AimPosition,
) -> Result<(), String> {
    let base = zero_base(state).await.map_err(|(_, message)| message)?;
    if base.session_id != session_id {
        return Err("The session of the shot ended".to_owned());
    }
    if base.zero_old != expected {
        return Err("The zero changed at the same time".to_owned());
    }
    let plan = ask(state, |reply| Command::ChangeZero {
        zero_old: expected,
        zero_new,
        scope: CorrectionScope::FromNow,
        reply,
    })
    .await
    .map_err(|(_, message)| message)??;
    store_zero(state, &base, &plan, VersionReason::Hole)
        .await
        .map_err(|(_, message)| message)?;
    Ok(())
}

/// The args of `calib.mpi_zero` (docs/17 §3.7): `last_n` or `shot_ids`,
/// and `scope`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct MpiZeroArgs {
    #[serde(default)]
    last_n: Option<usize>,
    #[serde(default)]
    shot_ids: Option<Vec<u32>>,
    #[serde(default)]
    scope: Option<CorrectionScope>,
}

impl MpiZeroArgs {
    fn selection(self) -> Result<(MpiSelection, Option<CorrectionScope>), String> {
        let range = oosst_core::wizard::MPI_SHOTS_RANGE;
        let count = |count: usize| {
            if range.contains(&count) {
                Ok(count)
            } else {
                Err(format!(
                    "The MPI zero needs {} to {} shots",
                    range.start(),
                    range.end()
                ))
            }
        };
        let selection = match (self.last_n, self.shot_ids) {
            (Some(last_n), None) => MpiSelection::LastN(count(last_n)?),
            (None, Some(ids)) => {
                count(ids.len())?;
                let mut unique = ids.clone();
                unique.sort_unstable();
                unique.dedup();
                if unique.len() != ids.len() {
                    return Err("shot_ids has the same id more than one time".to_owned());
                }
                MpiSelection::ShotIds(ids)
            }
            _ => return Err("Give last_n or shot_ids. Do not give both.".to_owned()),
        };
        Ok((selection, self.scope))
    }
}

/// `calib.mpi_zero {last_n | shot_ids, scope}` (FR-COACH-008, FR-CAL-010):
/// the session actor moves the zero by `(0, 0) − MPI` of the selected
/// shots with the calibration scope, through the path of a manual zero
/// change. A camera session stores the new zero as a calibration version
/// with the reason `mpi`. Without `scope` the station uses
/// `calibration.default_scope`. The result is `{correction, mpi_mm,
/// shots, camera_zero}`.
pub(crate) async fn mpi_zero(state: &AppState, args: Value) -> Result<Value, ApiError> {
    let args = if args.is_null() { json!({}) } else { args };
    let (selection, scope) = oosst_core::settings::parse_client_value::<MpiZeroArgs>(args)
        .map_err(|errors| errors.join("; "))
        .and_then(MpiZeroArgs::selection)
        .map_err(|message| (StatusCode::BAD_REQUEST, message))?;
    let scope = scope.unwrap_or_else(|| default_scope(state));
    let base = zero_base(state).await?;
    let zero_old = base.zero_old;
    let result = ask(state, |reply| Command::MpiZero {
        selection,
        zero_old,
        scope,
        reply,
    })
    .await?
    .map_err(|error| {
        let status = match error.code {
            "invalid_args" => StatusCode::BAD_REQUEST,
            "not_found" => StatusCode::NOT_FOUND,
            "storage_error" => StatusCode::INTERNAL_SERVER_ERROR,
            _ => StatusCode::CONFLICT,
        };
        (status, error.message)
    })?;
    let camera_zero = store_zero(state, &base, &result.correction, VersionReason::Mpi).await?;
    Ok(json!({
        "correction": result.correction,
        "mpi_mm": result.mpi_mm,
        "shots": result.shots,
        "camera_zero": camera_zero,
    }))
}
