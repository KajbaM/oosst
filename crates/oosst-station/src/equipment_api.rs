//! Equipment profile REST handlers and the current profile (docs/17 §4.3;
//! FR-PRO-002, FR-CAP-007). Reads use read-only connections; the history
//! writer thread stores the changes. Errors use the docs/17 §4 body.
//!
//! - `GET /api/v1/equipment` returns `{equipment, current_id}`.
//! - `GET /api/v1/equipment/{id}`
//! - `POST /api/v1/equipment` `{name, gun_type?, shooter_id?, notes?,
//!   projectile_mm?, camera?, detection?, audio?}`
//! - `PATCH /api/v1/equipment/{id}` (the same fields)
//! - `DELETE /api/v1/equipment/{id}` (only a profile that nothing uses)
//! - `PUT /api/v1/equipment/current` `{id}` makes a profile current and
//!   applies its settings (409 while a session is running or paused).
//!
//! The current profile holds the camera control values and mode, and the
//! equipment layer of the settings (docs/14 §6). A settings patch stores
//! its `equip` keys in the current profile. The current profile also holds
//! the shot fingerprints of G6 (FR-SHOT-005, docs/09 §5.1).

use crate::camera::EquipmentCamera;
use crate::history::equipment::{EquipmentPatch, AUDIO_GROUPS};
use crate::history::profile_delete::ProfileDelete;
use crate::shooters_api::{blocking, in_use, open_session, store, ApiError};
use crate::{AppState, Command};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use oosst_core::settings::{merge_patch, Settings, SettingsError};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::sync::Arc;

/// Serialises the changes of the settings layers. A patch reads the
/// equipment layer, stores the profile and then sets the layer, so two
/// patches must not overlap.
static LAYERS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn not_found() -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        "not_found",
        "Equipment profile not found",
    )
}

fn current_id(state: &AppState) -> Option<String> {
    state.camera_settings.equipment().map(|(id, _)| id)
}

pub async fn list(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let store = store(&state)?;
    let equipment = blocking(move || store.equipment_list()).await?;
    Ok(Json(
        json!({"equipment": equipment, "current_id": current_id(&state)}),
    ))
}

pub async fn get(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let store = store(&state)?;
    blocking(move || store.equipment(&id))
        .await?
        .map(Json)
        .ok_or_else(not_found)
}

/// `POST /api/v1/equipment`: 201 with the new profile.
pub async fn create(
    State(state): State<AppState>,
    Json(patch): Json<EquipmentPatch>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let patch = patch.validate(true).map_err(ApiError::invalid)?;
    let row = store(&state)?
        .writer()
        .equipment_create(patch)
        .await
        .map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, Json(row)))
}

/// `PATCH /api/v1/equipment/{id}`. A change of the current profile
/// applies at once.
pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(patch): Json<EquipmentPatch>,
) -> Result<Json<Value>, ApiError> {
    let patch = patch.validate(false).map_err(ApiError::invalid)?;
    // The row can be older than the camera part in memory: a client can
    // change a camera control at the same time (FR-CAP-007).
    let camera = match &patch.camera {
        Some(_) => CameraPart::Stored,
        None => CameraPart::Kept,
    };
    // The lock keeps the stored profile and the equipment layer the same: a
    // settings patch between the two steps would lose one of the changes.
    let _layers = LAYERS.lock().await;
    let row = store(&state)?
        .writer()
        .equipment_update(id.clone(), patch)
        .await
        .map_err(ApiError::internal)?;
    if row.is_null() {
        return Err(not_found());
    }
    if current_id(&state).as_deref() == Some(id.as_str()) {
        activate_row(&state, &row, camera)
            .await
            .map_err(ApiError::internal)?;
    }
    Ok(Json(row))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CurrentRequest {
    id: String,
}

/// `PUT /api/v1/equipment/current`: makes the profile current and applies
/// its settings (FR-PRO-002).
pub async fn select(
    State(state): State<AppState>,
    Json(request): Json<CurrentRequest>,
) -> Result<Json<Value>, ApiError> {
    let session = crate::session_api::snapshot(&state)
        .await
        .map_err(|(_, message)| ApiError::internal(message))?;
    if matches!(session.status.as_str(), "running" | "paused") {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "conflict",
            "End the session before you change the equipment",
        ));
    }
    store(&state)?;
    if activate(&state, &request.id)
        .await
        .map_err(ApiError::internal)?
        .is_none()
    {
        return Err(not_found());
    }
    apply_camera(&state).await;
    Ok(Json(json!({"current_id": request.id})))
}

/// `DELETE /api/v1/equipment/{id}`: 204. The current profile, a profile
/// with a session or a calibration version, and the only profile stay
/// (409).
pub async fn delete(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let conflict = |message: &str| ApiError::new(StatusCode::CONFLICT, "conflict", message);
    let store = store(&state)?;
    if open_session(&state)
        .await?
        .is_some_and(|session| session.equipment_id.as_deref() == Some(id.as_str()))
    {
        return Err(conflict(
            "The open session uses this equipment profile. End the session first",
        ));
    }
    // The lock keeps the current profile the same until the row is gone.
    let _layers = LAYERS.lock().await;
    if current_id(&state).as_deref() == Some(id.as_str()) {
        return Err(conflict(
            "This is the current equipment profile. Make another profile current first",
        ));
    }
    match store
        .writer()
        .equipment_delete(id)
        .await
        .map_err(ApiError::internal)?
    {
        ProfileDelete::Deleted => Ok(StatusCode::NO_CONTENT),
        ProfileDelete::NotFound => Err(not_found()),
        ProfileDelete::InUse(used) => Err(in_use(
            "This equipment profile has sessions or calibration versions, so it must stay",
            used,
        )),
        ProfileDelete::Last => Err(conflict("The station needs one equipment profile")),
    }
}

/// Applies `patch` to the app layer only and keeps the equipment layer
/// (FR-SET-011 import). Validated like each other write.
pub async fn replace_app_settings(
    state: &AppState,
    patch: Value,
) -> Result<Arc<Settings>, SettingsError> {
    let _layers = LAYERS.lock().await;
    let store = Arc::clone(&state.app_settings);
    let app = patch.clone();
    let settings = tokio::task::spawn_blocking(move || store.apply(&app, None))
        .await
        .map_err(|error| SettingsError(vec![error.to_string()]))??;
    publish(state).await;
    apply_av_offset(state, &patch, &settings).await?;
    Ok(settings)
}

/// Gives a written A/V offset to each target (FR-SHOT-007): the shot
/// decision uses the offset of the calibration version of the target.
async fn apply_av_offset(
    state: &AppState,
    patch: &Value,
    settings: &Settings,
) -> Result<(), SettingsError> {
    if patch.get("av_offset_us").is_none() {
        return Ok(());
    }
    let reason = crate::history::calibration::VersionReason::Manual;
    crate::calibration_sync::set_av_offset(state, settings.av_offset_us, reason)
        .await
        .map_err(|error| SettingsError(vec![format!("storing the A/V offset: {error}")]))
}

/// Writes the A/V offset of the calibration versions to the app settings.
/// The caller can hold [`LAYERS`]: the equipment layer does not change.
pub async fn store_av_offset(state: &AppState, offset_us: i32) -> Result<(), String> {
    let store = Arc::clone(&state.app_settings);
    tokio::task::spawn_blocking(move || store.apply(&json!({"av_offset_us": offset_us}), None))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    publish(state).await;
    Ok(())
}

/// Gives the effective settings to the vision worker, the audio service
/// and the session actor. Two changes can end in another order than they
/// started. Thus each one gives the newest settings, and one at a time.
async fn publish(state: &AppState) {
    let _turn = state.app_settings.publish_turn.lock().await;
    let settings = state.app_settings.current();
    crate::logging::apply(settings.station.log_level);
    state
        .hub
        .set_client_queue_bytes((settings.network.client_queue_max_mb as usize) << 20);
    state
        .camera_settings
        .tracking
        .app
        .store(Arc::clone(&settings));
    state.audio.apply_settings(Arc::clone(&settings));
    if state.mode.has_devices() {
        state.sensors.apply(&settings.sensors);
    }
    let _ = state
        .commands
        .send(Command::GapBreak(crate::settings_api::gap_break_override(
            &settings,
        )))
        .await;
    if state.network.set_lane(&settings.station) {
        send_lane(state, &settings);
    }
    let _ = state.commands.send(Command::AppSettings(settings)).await;
}

/// Sends the new lane to each client: the message `station` on the
/// `state` channel, with the data of `welcome.data.station` (docs/17
/// §3.2, FR-PAR-019).
fn send_lane(state: &AppState, settings: &Settings) {
    let lane = crate::network::lane(&settings.station);
    // No receiver only means that no hub runs yet.
    let _ = state.events.send(crate::ServerEvent {
        kind: "station",
        ch: "state",
        seq: 0,
        t_us: state.hub.session_now_us(),
        data: json!({"name": lane.name, "id": state.network.station_id(),
            "lane_number": lane.number}),
        audience: crate::access::Class::Read,
        text: None,
        frame: None,
        session_id: None,
    });
}

/// Makes the stored profile `id` current (FR-PRO-002) and gives its row.
/// `None` when the library does not have it, for example after a delete.
pub async fn activate(state: &AppState, id: &str) -> Result<Option<Value>, String> {
    // The read of the row under the lock sees each earlier change.
    let _layers = LAYERS.lock().await;
    let Some(history) = state.history.clone() else {
        return Ok(None);
    };
    let profile = id.to_owned();
    let row = tokio::task::spawn_blocking(move || history.equipment(&profile))
        .await
        .map_err(|error| error.to_string())??;
    if let Some(row) = &row {
        activate_row(state, row, CameraPart::Stored).await?;
    }
    Ok(row)
}

/// The camera part that a profile gets in [`activate_row`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CameraPart {
    /// The camera part of the stored row.
    Stored,
    /// The profile is current and keeps its camera part in memory.
    Kept,
}

/// Makes the profile `row` current. The caller holds [`LAYERS`]. Its detection and audio
/// settings become the equipment layer at once. Its camera control values
/// and mode apply at the next camera (re)open (FR-CAP-007). A change to
/// another profile loads its shot fingerprints and forgets the accepted
/// shots for training (FR-SHOT-005). A change of the current profile keeps
/// the fingerprints in memory, because they are the stored values.
async fn activate_row(state: &AppState, row: &Value, part: CameraPart) -> Result<(), String> {
    let id = row["id"].as_str().unwrap_or_default();
    let former = current_id(state);
    let changed = former.as_deref() != Some(id);
    let camera: EquipmentCamera =
        serde_json::from_value(row["camera"].clone()).map_err(|error| error.to_string())?;
    let mut layer = row["detection"].clone();
    merge_patch(&mut layer, &row["audio"]);
    let gun_type = row["gun_type"]
        .as_str()
        .and_then(oosst_core::audio::GunType::parse);
    // Design decision 6: the former shot keys of the layer take the gate
    // set of the newest session with this profile.
    let source_fire_mode = match state.history.clone() {
        Some(history) => {
            let profile = id.to_owned();
            tokio::task::spawn_blocking(move || history.newest_fire_mode(Some(&profile)))
                .await
                .map_err(|error| error.to_string())??
        }
        None => None,
    };
    let context = oosst_core::settings::MigrateContext {
        source_fire_mode: source_fire_mode.unwrap_or(oosst_core::audio::FireMode::Dry),
        live_fire_mode: oosst_core::audio::GunType::live_fire_mode_of(gun_type),
        keep_defaults: false,
    };
    // FR-DET-008: the former px detection settings convert with the width
    // of the camera mode of the profile, else of the saved camera mode.
    let image_width = camera
        .mode
        .as_ref()
        .map(|mode| mode.width)
        .or_else(|| state.camera_settings.saved_mode_width());
    state
        .app_settings
        .use_stored_layer(layer, context, image_width);
    publish(state).await;
    // No change of the calibration can start between the change of the
    // profile and the load of its versions (FR-CAL-015).
    let turn = crate::calibration_sync::turn(state).await;
    // The profile is current in memory also when the settings file save
    // fails, so its fingerprints apply in both cases.
    let selected = match part {
        CameraPart::Kept if !changed => Ok(()),
        _ => state.camera_settings.set_equipment(id, camera),
    };
    // The gun type gives the fire mode of live shots (FR-PRO-002).
    state
        .audio
        .set_live_fire_mode(oosst_core::audio::GunType::live_fire_mode_of(gun_type));
    if changed {
        // The samples of one profile must not teach another (FR-SHOT-005).
        state.audio.cancel_teach();
        if let Err(error) = state.audio.load_fingerprints(&row["fingerprints"]) {
            tracing::warn!(%error, "shot fingerprints of equipment profile {id} not loaded");
        }
    }
    selected?;
    if changed && former.is_some() {
        crate::calibration_sync::load_equipment(state, turn).await
    } else {
        // At startup the import follows, and it reads the settings file.
        crate::calibration_sync::load(state, &turn)
            .await
            .map(|_| ())
    }
}

/// Changes the shot fingerprints with `change` and stores them in the
/// current equipment profile (FR-SHOT-005, docs/16 `fingerprints_json`).
/// A change of the current profile cannot occur between the two steps.
/// The inner error is a refused change, which stores nothing. The outer
/// error is a failed store: the former fingerprints stay in use. Without a
/// library or a current profile, the change stays in memory.
pub async fn change_fingerprints<T>(
    state: &AppState,
    change: impl FnOnce(&crate::audio::AudioService) -> Result<T, String>,
) -> Result<Result<T, String>, String> {
    let _layers = LAYERS.lock().await;
    let former = state.audio.fingerprints_json();
    let result = match change(&state.audio) {
        Ok(result) => result,
        Err(refused) => return Ok(Err(refused)),
    };
    if let (Some(id), Some(history)) = (current_id(state), state.history.as_ref()) {
        let stored = history
            .writer()
            .save_equipment_fingerprints(id, state.audio.fingerprints_json())
            .await;
        if let Err(error) = stored {
            state.audio.load_fingerprints(&former)?;
            return Err(error);
        }
    }
    Ok(Ok(result))
}

/// Writes the camera control values of the current profile to the
/// selected camera in the defined order (FR-CAP-007). A session calls it
/// before its camera capture opens (FR-PRO-002). A failure is logged: the
/// device link reports a missing camera.
pub async fn apply_camera(state: &AppState) {
    let Some(device) = state.camera_settings.snapshot().selected_device_id else {
        return;
    };
    if state.camera_settings.equipment().is_none() {
        return;
    }
    let settings = Arc::clone(&state.camera_settings);
    let result =
        tokio::task::spawn_blocking(move || crate::camera::reapply(&device, &settings)).await;
    if let Ok(Err(error)) = result {
        tracing::warn!(%error, "equipment camera values not applied");
    }
}

/// Makes the saved equipment profile current, and moves
/// `trace.outside_hold_ms` to the settings document.
pub async fn start(state: &AppState) -> Result<(), String> {
    start_profile(state).await?;
    move_trace_hold(state).await;
    Ok(())
}

/// A station of 0.10.0 or older kept `trace.outside_hold_ms` in the camera
/// settings file, and the same setting of the settings document had no
/// effect. The settings document has the value now (FR-SET-001, A12). A
/// value that the settings document has already stays. With a damaged
/// settings file nothing moves: this file must stay as it is (NFR-REL-009).
async fn move_trace_hold(state: &AppState) {
    let Some(hold) = state.camera_settings.former_trace_hold() else {
        return;
    };
    if state.app_settings.load_error().is_some() {
        return;
    }
    let default = Settings::default().trace.outside_hold_ms;
    if state.app_settings.base().trace.outside_hold_ms == default {
        let patch = json!({"trace": {"outside_hold_ms": hold}});
        if let Err(error) = patch_settings(state, patch).await {
            tracing::warn!(%error, hold, "trace.outside_hold_ms not moved to the settings");
            return;
        }
        tracing::info!(hold, "trace.outside_hold_ms moved to the settings");
    }
    let camera = Arc::clone(&state.camera_settings);
    let done = tokio::task::spawn_blocking(move || camera.forget_trace_hold()).await;
    if let Ok(Err(error)) = done {
        tracing::warn!(%error, "former trace.outside_hold_ms not removed");
    }
}

/// Makes the saved current profile, else the default profile, current at
/// startup. An empty camera part of the default profile gets the
/// per-device values of the selected camera, so values saved before
/// FR-CAP-007 stay in use. The settings file keeps them.
async fn start_profile(state: &AppState) -> Result<(), String> {
    let Some(history) = state.history.clone() else {
        state
            .app_settings
            .convert_v1(oosst_core::settings::MigrateContext {
                source_fire_mode: oosst_core::audio::FireMode::Dry,
                live_fire_mode: oosst_core::audio::FireMode::Air,
                keep_defaults: false,
            });
        return Ok(());
    };
    let selected = state.camera_settings.snapshot().selected_equipment_id;
    let lookup = Arc::clone(&history);
    let (default, row) = tokio::task::spawn_blocking(move || -> Result<_, String> {
        let default = lookup.default_equipment_id()?;
        let saved = match selected {
            Some(id) => lookup.equipment(&id)?,
            None => None,
        };
        let row = match (saved, default.as_deref()) {
            (Some(row), _) => Some(row),
            (None, Some(id)) => lookup.equipment(id)?,
            (None, None) => None,
        };
        Ok((default, row))
    })
    .await
    .map_err(|error| error.to_string())??;
    // Design decision 6: a version 1 settings file takes the gate set of
    // the newest session and the live delay of the current profile.
    let newest = Arc::clone(&history);
    let source_fire_mode = tokio::task::spawn_blocking(move || newest.newest_fire_mode(None))
        .await
        .map_err(|error| error.to_string())??;
    let gun_type = row
        .as_ref()
        .and_then(|row| row["gun_type"].as_str())
        .and_then(oosst_core::audio::GunType::parse);
    state
        .app_settings
        .convert_v1(oosst_core::settings::MigrateContext {
            source_fire_mode: source_fire_mode.unwrap_or(oosst_core::audio::FireMode::Dry),
            live_fire_mode: oosst_core::audio::GunType::live_fire_mode_of(gun_type),
            keep_defaults: false,
        });
    let Some(mut row) = row else {
        return Ok(());
    };
    let _layers = LAYERS.lock().await;
    let id = row["id"].as_str().unwrap_or_default().to_owned();
    let empty = row["camera"].as_object().is_some_and(Map::is_empty);
    if empty
        && default.as_deref() == Some(id.as_str())
        && state.camera_settings.simulator().is_none()
    {
        let camera = serde_json::to_value(state.camera_settings.legacy_camera())
            .map_err(|error| error.to_string())?;
        let patch = EquipmentPatch {
            camera: Some(camera),
            ..EquipmentPatch::default()
        };
        row = history.writer().equipment_update(id, patch).await?;
    }
    activate_row(state, &row, CameraPart::Stored).await
}

/// Applies the profiles and the calibration versions of a restored library
/// (FR-SET-009), as a start of the station does. Without it, the station
/// uses the values of the former library until its next start.
pub async fn reload(state: &AppState) -> Result<(), String> {
    start(state).await?;
    if let (Some(id), Some(history)) = (current_id(state), state.history.clone()) {
        let row = tokio::task::spawn_blocking(move || history.equipment(&id))
            .await
            .map_err(|error| error.to_string())??;
        if let Some(row) = row {
            state.audio.cancel_teach();
            state.audio.load_fingerprints(&row["fingerprints"])?;
        }
    }
    crate::calibration_sync::import(state).await
}

/// Stores the camera part of the current profile after a camera change
/// (FR-CAP-007). In simulator mode the change stays in memory, as the
/// other camera settings do.
pub async fn save_camera(state: &AppState) -> Result<(), String> {
    let (Some((id, camera)), Some(history)) =
        (state.camera_settings.equipment(), state.history.as_ref())
    else {
        return Ok(());
    };
    if state.camera_settings.simulator().is_some() {
        return Ok(());
    }
    let patch = EquipmentPatch {
        camera: Some(serde_json::to_value(camera).map_err(|error| error.to_string())?),
        ..EquipmentPatch::default()
    };
    history
        .writer()
        .equipment_update(id, patch)
        .await
        .map(|_| ())
}

/// Applies a settings patch (docs/14 §6) and gives the effective settings
/// to the workers. The `equip` keys go to the current equipment profile and
/// the other keys to the app settings file. Without a library or a current
/// profile, all keys go to the file. The effective settings change before
/// the profile is stored, so a read during the store sees the new values.
/// A failed store restores the previous equipment layer.
///
/// A change of a value of the audio preset sets the preset to `custom`
/// (FR-PAR-009), from each page and each route.
pub async fn patch_settings(
    state: &AppState,
    mut patch: Value,
) -> Result<Arc<Settings>, SettingsError> {
    let fail = |error: String| SettingsError(vec![error]);
    let _layers = LAYERS.lock().await;
    let app_store = Arc::clone(&state.app_settings);
    let current = app_store.current();
    if patch.pointer("/audio/preset").is_none() {
        let next = current.apply_patch(&patch)?;
        if oosst_core::audio::gates::leaves_preset(&current, &next) {
            merge_patch(&mut patch, &json!({"audio": {"preset": "custom"}}));
        }
    }
    let (Some(id), Some(history)) = (current_id(state), state.history.as_ref()) else {
        let keys = patch.clone();
        let settings = tokio::task::spawn_blocking(move || app_store.patch(&keys))
            .await
            .map_err(|error| fail(error.to_string()))??;
        publish(state).await;
        apply_av_offset(state, &patch, &settings).await?;
        return Ok(settings);
    };
    let (app, equip) = Settings::split_patch(&patch, "equip");
    let old = app_store.equipment_layer();
    let mut layer = (*old).clone();
    merge_patch(&mut layer, &equip);
    let store = Arc::clone(&app_store);
    let next = layer.clone();
    let settings = tokio::task::spawn_blocking(move || store.apply(&app, Some(next)))
        .await
        .map_err(|error| fail(error.to_string()))??;
    publish(state).await;
    apply_av_offset(state, &patch, &settings).await?;
    if layer == *old {
        return Ok(settings);
    }
    let (mut detection, mut audio) = (Map::new(), Map::new());
    for (group, value) in layer.as_object().into_iter().flatten() {
        let part = if AUDIO_GROUPS.contains(&group.as_str()) {
            &mut audio
        } else {
            &mut detection
        };
        part.insert(group.clone(), value.clone());
    }
    let patch = EquipmentPatch {
        detection: Some(Value::Object(detection)),
        audio: Some(Value::Object(audio)),
        ..EquipmentPatch::default()
    };
    if let Err(error) = history.writer().equipment_update(id, patch).await {
        // The old layer has no former shot or px keys: the contexts change
        // nothing.
        app_store.set_equipment_layer((*old).clone(), crate::app_settings::PROVISIONAL, None)?;
        publish(state).await;
        return Err(fail(error));
    }
    Ok(settings)
}
