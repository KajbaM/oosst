//! Session REST handlers (docs/17 §4.4). Every handler sends a message to
//! the session actor (A5) and answers with the actor's snapshot.
//!
//! - `GET /api/v1/session`: current snapshot (docs/17 §3.4).
//! - `POST /api/v1/session`: `session.new` with `shooter_id`,
//!   `equipment_id`, `discipline_id`, `preset` and `overrides`
//!   (FR-SES-001). The session fire mode comes from the shots
//!   (FR-SHOT-015).
//! - `POST /api/v1/session/action` `{name, args}`: any docs/17 §3.7 session
//!   command (`session.*`, `shot.*`, `timer.*`, `target.confirm`, `sim.shot`).
//! - [`command`]: the WebSocket `cmd` message (FR-NET-002). It uses the
//!   same functions as the two REST endpoints above.
//! - Each command first passes the permission table (`crate::access`,
//!   FR-NET-003): `cmd` gets `not_allowed`, REST gets 403 `not_allowed`.
//! - `session.update` and `session.new` check the title, notes, tags and
//!   conditions with the core validator (FR-SES-008). REST gets 400
//!   `invalid_args` with `details.field`.
//! - `POST /api/v1/session/camera-shot`, `POST /api/v1/session/correct-shot`.
//! - The preset routes are in `crate::presets_api`.

use crate::access::{self, Role};
use crate::session_actor::{Command, CommandError, NewSessionSpec, Snapshot};
use crate::{camera, presets, target_data, AppState};
use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    Extension, Json,
};
use oosst_core::session::{MetaError, SessionMetaPatch};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use tokio::sync::oneshot;

pub(crate) type ApiError = (StatusCode, String);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorrectShotRequest {
    /// The record number of the shot that the user corrects. The station
    /// refuses the request when another shot is the last one now.
    #[serde(default)]
    shot_number: Option<usize>,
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
#[serde(deny_unknown_fields)]
pub struct NewSessionRequest {
    #[serde(default = "default_title")]
    title: String,
    /// Omitted = the target of the discipline, else the default target.
    #[serde(default)]
    target_id: Option<String>,
    #[serde(default)]
    shooter_id: Option<String>,
    /// Omitted = the current equipment profile.
    #[serde(default)]
    equipment_id: Option<String>,
    #[serde(default)]
    discipline_id: Option<String>,
    /// Removed: the station labels each shot and derives the session fire
    /// mode from its shots (FR-SHOT-015). A value, also `null`, gives 400
    /// (FR-SES-001 "Refused setup creates no session").
    #[serde(default, deserialize_with = "present")]
    fire_mode: Option<Value>,
    #[serde(default = "default_input_mode")]
    input_mode: String,
    /// Preset id; omitted = `session.default_preset` (free training).
    #[serde(default)]
    preset: Option<String>,
    #[serde(default)]
    overrides: SessionOverrides,
    /// Session metadata (FR-SES-008).
    #[serde(default)]
    notes: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    conditions: BTreeMap<String, String>,
    /// The session of the calibration wizard can start without a scale of
    /// the camera for the target (FR-CAL-007). A client cannot set it.
    #[serde(skip)]
    without_scale: bool,
}

impl NewSessionRequest {
    /// The session may start without a scale: the wizard measures it.
    pub(crate) fn allow_without_scale(mut self) -> Self {
        self.without_scale = true;
        self
    }

    /// Checks the title, notes, tags and conditions with the core
    /// validator (FR-SES-008, A2).
    fn check_meta(&self) -> Result<(), MetaError> {
        SessionMetaPatch {
            title: Some(self.title.clone()),
            notes: Some(self.notes.clone()),
            tags: Some(self.tags.clone()),
            conditions: Some(self.conditions.clone()),
        }
        .validate()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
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

fn bad_request(message: &str) -> ApiError {
    (StatusCode::BAD_REQUEST, message.to_owned())
}

/// Reads a library row with a read-only connection.
async fn library_row(
    state: &AppState,
    read: impl FnOnce(&crate::history::HistoryStore) -> Result<Option<Value>, String> + Send + 'static,
) -> Result<Option<Value>, ApiError> {
    let history = state.history.clone().ok_or_else(|| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "History unavailable".to_owned(),
        )
    })?;
    tokio::task::spawn_blocking(move || read(&history))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// Checks the shooter (FR-PRO-001): it exists and is not archived.
/// Checks the shooter of a new session and gives the shooter name.
async fn check_shooter(state: &AppState, id: Option<String>) -> Result<Option<String>, ApiError> {
    let Some(id) = id else {
        return Ok(None);
    };
    let row = library_row(state, move |history| history.shooter(&id))
        .await?
        .ok_or_else(|| bad_request("Unknown shooter id"))?;
    if row["archived"].as_bool() == Some(true) {
        return Err(bad_request(
            "The shooter is archived. Restore the shooter first",
        ));
    }
    Ok(row["name"].as_str().map(str::to_owned))
}

/// The equipment profile of the session (FR-PRO-002): the requested
/// profile, else the current profile. A requested profile that is not
/// current becomes current, so its settings apply to the session.
/// Returns the profile id and its projectile override.
async fn session_equipment(
    state: &AppState,
    requested: Option<String>,
) -> Result<(Option<String>, Option<f64>), ApiError> {
    let current = state.camera_settings.equipment().map(|(id, _)| id);
    let Some(id) = requested.or_else(|| current.clone()) else {
        return Ok((None, None));
    };
    let lookup = id.clone();
    let mut row = library_row(state, move |history| history.equipment(&lookup))
        .await?
        .ok_or_else(|| bad_request("Unknown equipment id"))?;
    if current.as_deref() != Some(id.as_str()) {
        let status = snapshot(state).await?.status;
        if matches!(status.as_str(), "running" | "paused") {
            return Err((
                StatusCode::CONFLICT,
                "End the active session before creating another".to_owned(),
            ));
        }
        row = crate::equipment_api::activate(state, &id)
            .await
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?
            .ok_or_else(|| bad_request("Unknown equipment id"))?;
    }
    Ok((Some(id), row["projectile_mm"].as_f64()))
}

/// The message of a request with the removed field `fire_mode`.
pub(crate) const FIRE_MODE_REMOVED: &str =
    "The field fire_mode is removed. The station labels each shot as live or dry";

/// Gives `Some` for each value of a field that is in the request, also
/// for `null`.
fn present<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

pub async fn new_session(
    State(state): State<AppState>,
    Extension(role): Extension<Role>,
    Json(request): Json<NewSessionRequest>,
) -> Response {
    if let Some(refused) = refuse(&state, role, "session.new") {
        return refused;
    }
    if request.fire_mode.is_some() {
        return crate::shooters_api::ApiError::removed_field("fire_mode", FIRE_MODE_REMOVED)
            .into_response();
    }
    if let Err(error) = request.check_meta() {
        return meta_refused(&CommandError::meta(error));
    }
    create_session(&state, request)
        .await
        .map(Json)
        .into_response()
}

/// Checks the command row of the permission table (FR-NET-003). Returns
/// the 403 answer when the role cannot run the command.
fn refuse(state: &AppState, role: Role, name: &str) -> Option<Response> {
    if access::command_allowed(role, name) {
        return None;
    }
    state.stats.role_refused();
    Some(access::not_allowed(role, name))
}

/// `session.new` (FR-SES-001) for the REST API and the WebSocket `cmd`.
pub(crate) async fn create_session(
    state: &AppState,
    request: NewSessionRequest,
) -> Result<Snapshot, ApiError> {
    let state = state.clone();
    let discipline = match request.discipline_id.as_deref() {
        Some(id) => {
            Some(crate::disciplines::get(id).ok_or_else(|| bad_request("Unknown discipline id"))?)
        }
        None => None,
    };
    let target_id = request
        .target_id
        .clone()
        .or_else(|| discipline.map(|discipline| discipline.target_id.clone()))
        .unwrap_or_else(default_target);
    if target_data(&target_id).is_none() {
        return Err((StatusCode::BAD_REQUEST, "Unknown target id".to_owned()));
    }
    // A custom preset comes from the library (FR-MOD-005).
    // Without a preset, `session.default_preset` applies: it can be a
    // custom preset too.
    let preset_id = request.preset.clone().unwrap_or_else(|| {
        let settings = state.app_settings.current();
        settings.session.default_preset.clone()
    });
    let preset = if presets::is_built_in(&preset_id) {
        presets::built_in(&preset_id).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
        None
    } else {
        Some(Box::new(
            crate::presets_api::custom(&state, &preset_id)
                .await
                .map_err(|error| (StatusCode::BAD_REQUEST, error))?,
        ))
    };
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
    let camera = match request.input_mode.as_str() {
        "simulator" => false,
        "camera" => {
            let settings = state.camera_settings.snapshot();
            let camera_id = settings.selected_device_id.ok_or_else(|| {
                (
                    StatusCode::CONFLICT,
                    "Select a camera in Settings first".to_owned(),
                )
            })?;
            if !request.without_scale
                && !settings
                    .calibrations
                    .contains_key(&format!("{camera_id}|{target_id}"))
            {
                return Err((
                    StatusCode::CONFLICT,
                    "The camera has no scale for this target. Run the calibration wizard first"
                        .to_owned(),
                ));
            }
            true
        }
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                "Input mode must be simulator or camera".to_owned(),
            ))
        }
    };
    let shooter_name = check_shooter(&state, request.shooter_id.clone()).await?;
    // The WebSocket `session.new` refuses the removed field too.
    if request.fire_mode.is_some() {
        return Err(bad_request(FIRE_MODE_REMOVED));
    }
    let (equipment_id, equipment_projectile_mm) =
        session_equipment(&state, request.equipment_id).await?;
    // The calibration profile of the equipment and the target exists
    // from the session start (FR-CAL-015).
    if let (Some(history), Some(equipment)) = (&state.history, &equipment_id) {
        history
            .writer()
            .calibration_profile(equipment.clone(), target_id.clone())
            .await
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?;
    }
    if camera {
        // The equipment control values apply before the first frame
        // (FR-PRO-002, FR-CAP-007).
        crate::equipment_api::apply_camera(&state).await;
    }
    let spec = NewSessionSpec {
        title: request.title,
        target_id,
        input_mode: request.input_mode,
        preset_id: Some(preset_id),
        preset,
        projectile_mm: request.overrides.projectile_mm,
        shooter_id: request.shooter_id,
        shooter_name,
        equipment_id,
        equipment_projectile_mm,
        discipline_id: request.discipline_id,
        notes: request.notes,
        tags: request.tags,
        conditions: request.conditions,
    };
    ask(&state, |reply| Command::NewSession { spec, reply })
        .await?
        .map_err(|message| (StatusCode::CONFLICT, message))?;
    snapshot(&state).await
}

pub async fn action(
    State(state): State<AppState>,
    Extension(role): Extension<Role>,
    Json(request): Json<ActionRequest>,
) -> Response {
    let ActionRequest { name, args } = request;
    if let Some(refused) = refuse(&state, role, &name) {
        return refused;
    }
    if name == "calib.mpi_zero" {
        // The MPI zero keeps the REST status of its error (docs/17 §3.9).
        return match crate::zero::mpi_zero(&state, args).await {
            Ok(_) => snapshot(&state).await.map(Json).into_response(),
            Err(error) => error.into_response(),
        };
    }
    match run_action(&state, name, args).await {
        Ok(snapshot) => Json(snapshot).into_response(),
        Err(error) if error.field.is_some() => meta_refused(&error),
        Err(error) if error.code == "unavailable" => {
            (StatusCode::SERVICE_UNAVAILABLE, error.message).into_response()
        }
        Err(error) => (StatusCode::CONFLICT, error.message).into_response(),
    }
}

/// 400 `invalid_args` with the refused field in `details.field`
/// (FR-SES-008, docs/17 §4).
pub(crate) fn meta_refused(error: &CommandError) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(
            json!({"error": {"code": "invalid_args", "message": error.message,
            "details": {"field": error.field}}}),
        ),
    )
        .into_response()
}

/// The rejection code of a REST error (docs/17 §3.7).
fn command_error((status, message): ApiError) -> CommandError {
    let code = match status {
        StatusCode::BAD_REQUEST => "invalid_args",
        StatusCode::CONFLICT => "invalid_state",
        StatusCode::NOT_FOUND => "not_found",
        StatusCode::SERVICE_UNAVAILABLE => "unavailable",
        _ => "internal_error",
    };
    CommandError::new(code, message)
}

/// Runs one session command through the session actor (A5) and returns
/// the new snapshot. The REST API and the WebSocket `cmd` use it.
pub(crate) async fn run_action(
    state: &AppState,
    name: String,
    args: Value,
) -> Result<Snapshot, CommandError> {
    ask(state, |reply| Command::Action { name, args, reply })
        .await
        .map_err(command_error)??;
    snapshot(state).await.map_err(command_error)
}

/// A docs/17 §3.7 command from the WebSocket `cmd` message (FR-NET-002).
/// `session.new` takes the `POST /api/v1/session` body as `args`. The
/// `annotation.*` commands store `client_name` (FR-COACH-005).
/// `calib.mpi_zero` gives the result of `crate::zero::mpi_zero`
/// (FR-COACH-008). The other names are the `POST /api/v1/session/action`
/// commands. The role check comes first, also for a name that the station does not know
/// (FR-NET-003, fail closed).
/// The hub refuses the session and device commands with
/// `not_supported_in_hub_mode` (FR-HUB-001, docs/design/14 §7).
pub(crate) async fn command(
    state: &AppState,
    role: Role,
    client_name: &str,
    name: String,
    args: Value,
) -> Result<Value, CommandError> {
    if !access::command_allowed(role, &name) {
        state.stats.role_refused();
        return Err(CommandError::new(
            "not_allowed",
            format!("the role {} cannot run {name}", role.name()),
        ));
    }
    // The hub owns no session and no capture device (FR-HUB-001).
    if crate::hub_mode::refuses_command(state.mode, &name) {
        state.stats.hub_mode_refused();
        tracing::warn!(command = %name, "command refused in hub mode");
        return Err(CommandError::new(
            crate::hub_mode::CODE,
            crate::hub_mode::message(&name),
        ));
    }
    if let Some(verb) = name.strip_prefix("annotation.") {
        return crate::notes_api::command(state, role, client_name, verb, args).await;
    }
    if name == "calib.mpi_zero" {
        return crate::zero::mpi_zero(state, args)
            .await
            .map_err(command_error);
    }
    if name == "session.new" {
        let args = if args.is_null() { json!({}) } else { args };
        let request = serde_json::from_value::<NewSessionRequest>(args)
            .map_err(|error| CommandError::args(error.to_string()))?;
        request.check_meta().map_err(CommandError::meta)?;
        let snapshot = create_session(state, request)
            .await
            .map_err(command_error)?;
        return Ok(json!({"session_id": snapshot.session_id}));
    }
    run_action(state, name, args).await.map(|_| json!({}))
}

/// Shot placement correction (FR-CAL-011/014): moves the last shot to the
/// given position; the zero change applies to `scope` and future shots. For
/// camera sessions the camera calibration zero is updated as well.
pub async fn correct_shot(
    State(state): State<AppState>,
    Json(request): Json<CorrectShotRequest>,
) -> Result<Json<Value>, ApiError> {
    crate::camera_change(apply_shot_correction(state, request)).await
}

async fn apply_shot_correction(
    state: AppState,
    request: CorrectShotRequest,
) -> Result<Json<Value>, ApiError> {
    let plan = ask(&state, |reply| Command::CorrectShot {
        shot_number: request.shot_number,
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
                // The current version is the source of truth for Z.
                let [x_mm, y_mm] =
                    crate::calibration_sync::version_zero(&state, &current.target_id)
                        .unwrap_or([calibration.zero_x_mm, calibration.zero_y_mm]);
                let updated = camera::set_zero(
                    device,
                    &current.target_id,
                    x_mm + plan.dx_mm,
                    y_mm + plan.dy_mm,
                    &state.camera_settings,
                )
                .map_err(|error| (StatusCode::CONFLICT, error))?;
                crate::calibration_sync::record(
                    &state,
                    device,
                    &current.target_id,
                    crate::history::calibration::VersionReason::LastShot,
                    crate::calibration_sync::CameraChange::Zero,
                )
                .await
                .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?;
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
    let aim = crate::camera_call(&state, move |settings| {
        camera::capture_aim(&camera_id, &current.target_id, settings)
    })
    .await?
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
