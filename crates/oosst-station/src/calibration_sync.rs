//! Calibration versions of the camera path (FR-CAL-001, FR-CAL-015;
//! docs/10 §8–§9, docs/16 §4.7a).
//!
//! - `load` gives the current versions of the current equipment profile
//!   to the camera path. The camera path never reads the library (A4).
//! - `record` stores a new version after a change of a camera calibration
//!   (scale lock, zero entry, nudge, last-shot correction). It starts from
//!   the current version and takes only the changed values, so the current
//!   version stays the source of truth for the scale and the zero.
//! - `import` stores the camera calibrations of the station settings file
//!   as `import` versions at startup and after the selection of another
//!   camera. The scale belongs to one camera.
//! - `load_equipment` loads the versions after a change of the equipment
//!   profile and makes the settings file agree with them.
//!
//! - `store_wizard` stores an accepted result of the calibration wizard as
//!   a `wizard` version (FR-CAL-007).
//!
//! The settings file keeps the camera calibrations: image size and
//! tracker radius come from it. Simulator mode uses the calibration of the
//! scenario and writes no version. Only the wizard stores versions in
//! simulator mode, and only in a library that is not the default library.

use crate::camera::{with_camera, CalibrationVersion, CalibrationVersions};
use crate::history::{
    calibration::{NewVersion, VersionReason},
    HistoryStore,
};
use crate::AppState;
use oosst_core::geometry::CalibrationParams;
use serde::Serialize;
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

/// The turn of one change of the calibration versions.
pub type Turn<'a> = tokio::sync::MutexGuard<'a, ()>;

/// Waits for the turn to change the calibration versions. Each version
/// starts from the version before it, and the settings file gets its values.
/// Thus the read of the current values and the store of the new version are
/// one step, and a second change starts after it (FR-CAL-015). Do not wait
/// for `LAYERS` of the equipment profiles or for a zero change in a turn.
pub async fn turn(state: &AppState) -> Turn<'_> {
    state.camera_settings.version_turn.lock().await
}

/// The library and the current equipment profile, outside simulator mode.
fn context(state: &AppState) -> Option<(Arc<HistoryStore>, String)> {
    if state.camera_settings.simulator().is_some() {
        return None;
    }
    let history = state.history.clone()?;
    let (equipment_id, _) = state.camera_settings.equipment()?;
    Some((history, equipment_id))
}

fn parse(row: &Value) -> Result<Option<CalibrationVersion>, String> {
    if row.is_null() {
        return Ok(None);
    }
    let id = row["id"].as_str().ok_or("Calibration version without id")?;
    let params = serde_json::from_value(row["params"].clone())
        .map_err(|error| format!("Calibration version {id}: {error}"))?;
    Ok(Some(CalibrationVersion {
        id: id.to_owned(),
        params,
    }))
}

/// The current version of each target of the equipment profile. A version
/// that cannot be read is logged and left out (A10).
fn current_versions(
    history: &HistoryStore,
    equipment_id: &str,
) -> Result<CalibrationVersions, String> {
    let mut versions = CalibrationVersions::new();
    for profile in history.calibration_profiles()? {
        let Some(target_id) = profile["target_id"].as_str() else {
            continue;
        };
        if profile["equipment_id"] != equipment_id || profile["current_version_id"].is_null() {
            continue;
        }
        let Some(current) = history.calibration_current(equipment_id, target_id)? else {
            continue;
        };
        match parse(&current["version"]) {
            Ok(Some(version)) => {
                versions.insert(target_id.to_owned(), Arc::new(version));
            }
            Ok(None) => {}
            Err(error) => tracing::warn!(%error, "calibration version not loaded"),
        }
    }
    Ok(versions)
}

/// The newest version of each target in `foreign` that belongs to the
/// camera `device_id`, by target.
fn versions_of_camera(
    history: &HistoryStore,
    equipment_id: &str,
    device_id: &str,
    foreign: &[String],
) -> Result<BTreeMap<String, CalibrationParams>, String> {
    let mut found = BTreeMap::new();
    for target_id in foreign {
        let Some(current) = history.calibration_current(equipment_id, target_id)? else {
            continue;
        };
        let profile = current["profile"]["id"].as_str().unwrap_or_default();
        let newest = history
            .calibration_versions(profile)?
            .iter()
            .rev()
            .filter_map(|row| parse(row).ok().flatten())
            .find(|version| version.params.camera_id.as_deref() == Some(device_id));
        if let Some(version) = newest {
            found.insert(target_id.clone(), version.params);
        }
    }
    Ok(found)
}

/// Gives the current versions of the current equipment profile to the
/// camera path (FR-CAL-015). A version of another camera than the selected
/// one is not valid for it. The newest version of the selected camera then
/// becomes the current one. Returns the targets that have versions of other
/// cameras only.
pub async fn load(state: &AppState, _turn: &Turn<'_>) -> Result<Vec<String>, String> {
    let Some((history, equipment_id)) = context(state) else {
        state
            .camera_settings
            .set_calibration_versions(CalibrationVersions::new());
        return Ok(Vec::new());
    };
    let selected = state.camera_settings.snapshot().selected_device_id;
    let profile_camera = state
        .camera_settings
        .equipment()
        .and_then(|(_, camera)| camera.device_id);
    let (store_of, equipment) = (Arc::clone(&history), equipment_id.clone());
    let camera = selected.clone();
    let (versions, mut foreign, restored) = tokio::task::spawn_blocking(move || {
        let mut versions = current_versions(&store_of, &equipment)?;
        let mut foreign = Vec::new();
        if let Some(camera) = camera.as_deref() {
            versions.retain(|target_id, version| {
                let owner = version
                    .params
                    .camera_id
                    .as_ref()
                    .or(profile_camera.as_ref());
                let own = owner.is_none_or(|owner| owner == camera);
                if !own {
                    foreign.push(target_id.clone());
                }
                own
            });
        }
        let restored = match camera.as_deref() {
            Some(camera) => versions_of_camera(&store_of, &equipment, camera, &foreign)?,
            None => BTreeMap::new(),
        };
        Ok::<_, String>((versions, foreign, restored))
    })
    .await
    .map_err(|error| error.to_string())??;
    state.camera_settings.set_calibration_versions(versions);
    foreign.retain(|target_id| !restored.contains_key(target_id));
    for (target_id, params) in restored {
        let equipment_id = equipment_id.clone();
        store(
            state,
            &history,
            equipment_id,
            &target_id,
            VersionReason::Import,
            params,
        )
        .await?;
    }
    Ok(foreign)
}

/// The values of a camera calibration that [`record`] takes into a new
/// version (docs/10 §8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraChange {
    /// The locked scale of a scale lock.
    Scale,
    /// The zero of a nudge, a numeric zero or a last-shot correction.
    Zero,
    /// The scale and the zero: the import of the settings file.
    All,
}

/// The library and the equipment profile where a change of the target is
/// stored. Simulator mode stores a change only when the wizard stored a
/// version of the target, because the camera path then uses that version.
fn version_context(state: &AppState, target_id: &str) -> Option<(Arc<HistoryStore>, String)> {
    context(state).or_else(|| {
        state
            .camera_settings
            .calibration_version(target_id)
            .and_then(|_| wizard_context(state).ok())
    })
}

/// The zero of the current version of the target, if one is loaded. The
/// current version is the source of truth for Z (docs/10 §8).
pub fn version_zero(state: &AppState, target_id: &str) -> Option<[f64; 2]> {
    state
        .camera_settings
        .calibration_version(target_id)
        .map(|version| version.params.zero_mm)
}

/// Stores a version of the current equipment profile and the target. The
/// current version gives all values, and `change` selects the values that
/// come from the camera calibration of `device_id`. Without a version, the
/// scale and the zero come from the camera calibration. Then makes the new
/// version current in the camera path (FR-CAL-015). Does nothing for a
/// camera that is not selected, or when the values do not change. The caller
/// changes the camera calibration in the same turn.
pub async fn record(
    state: &AppState,
    _turn: &Turn<'_>,
    device_id: &str,
    target_id: &str,
    reason: VersionReason,
    change: CameraChange,
) -> Result<(), String> {
    let Some((history, equipment_id)) = version_context(state, target_id) else {
        return Ok(());
    };
    let settings = state.camera_settings.snapshot();
    if settings.selected_device_id.as_deref() != Some(device_id) {
        return Ok(());
    }
    let Some(calibration) = settings
        .calibrations
        .get(&format!("{device_id}|{target_id}"))
    else {
        return Ok(());
    };
    let current = state.camera_settings.calibration_version(target_id);
    let params = match (&current, change) {
        (None, _) => with_camera(
            CalibrationParams::from_settings(&state.app_settings.current()),
            calibration,
        ),
        (Some(version), CameraChange::All) => with_camera(version.params.clone(), calibration),
        (Some(version), CameraChange::Zero) => CalibrationParams {
            zero_mm: [calibration.zero_x_mm, calibration.zero_y_mm],
            ..version.params.clone()
        },
        (Some(version), CameraChange::Scale) => {
            let mut params = with_camera(version.params.clone(), calibration);
            params.zero_mm = version.params.zero_mm;
            // The measured radius gives R_ref = r / s (docs/10 §4.2).
            if let Some(radius_px) = calibration.radius_px {
                params.scale.r_ref_mm = Some(radius_px / calibration.px_per_nominal_mm);
            }
            params
        }
    };
    // An older version does not know the image size of its scale. That alone
    // is no new calibration: a new version would hide the age of the old one.
    let same = |version: &CalibrationVersion| {
        let mut known = version.params.clone();
        known.scale.frame_px = known.scale.frame_px.or(params.scale.frame_px);
        known == params
    };
    if current.is_some_and(|version| same(&version)) {
        return Ok(());
    }
    params
        .aim_transform(
            calibration.image_width,
            calibration.image_height,
            Some(calibration.px_per_nominal_mm),
        )
        .map_err(|error| format!("Invalid calibration: {error:?}"))?;
    store(state, &history, equipment_id, target_id, reason, params)
        .await
        .map(|_| ())
}

/// Applies `change` to the current values of the current equipment profile
/// and the target and stores the result as a new version (FR-CAL-015).
/// Without a version, the values come from the app settings and the
/// camera calibration of the selected camera. Returns `false` when the
/// values do not change. Simulator mode has no versions: it returns an
/// error.
pub async fn change(
    state: &AppState,
    target_id: &str,
    reason: VersionReason,
    change: impl FnOnce(&mut CalibrationParams),
) -> Result<bool, String> {
    let _turn = turn(state).await;
    let Some((history, equipment_id)) = context(state) else {
        return Err("Simulator mode has no calibration versions".to_owned());
    };
    let current = state.camera_settings.calibration_version(target_id);
    let mut params = match &current {
        Some(version) => version.params.clone(),
        None => {
            let base = CalibrationParams::from_settings(&state.app_settings.current());
            let settings = state.camera_settings.snapshot();
            let camera = settings
                .selected_device_id
                .as_deref()
                .and_then(|device_id| {
                    settings
                        .calibrations
                        .get(&format!("{device_id}|{target_id}"))
                });
            match camera {
                Some(camera) => with_camera(base, camera),
                None => base,
            }
        }
    };
    let before = params.clone();
    change(&mut params);
    if current.is_some() && params == before {
        return Ok(false);
    }
    oosst_core::geometry::Orientation::from_settings(&params.orientation)
        .map_err(|error| format!("Invalid calibration: {error}"))?;
    store(state, &history, equipment_id, target_id, reason, params).await?;
    Ok(true)
}

/// Where the calibration wizard stores an accepted result (FR-CAL-007,
/// docs/10 §8). Simulator mode stores versions only in a library that is
/// not the user's default library, so tests and E2E runs never change it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WizardStorage {
    pub stored: bool,
    /// Why the result is not stored; `None` when it is stored.
    pub message: Option<String>,
}

fn wizard_context(state: &AppState) -> Result<(Arc<HistoryStore>, String), String> {
    let history = state.history.clone().ok_or("The station has no library.")?;
    if state.camera_settings.simulator().is_some() && history.is_default_library() {
        return Err("Simulator mode uses the default library.".to_owned());
    }
    let (equipment_id, _) = state
        .camera_settings
        .equipment()
        .ok_or("No equipment profile is current.")?;
    Ok((history, equipment_id))
}

/// The storage of the wizard results of this station.
pub fn wizard_storage(state: &AppState) -> WizardStorage {
    match wizard_context(state) {
        Ok(_) => WizardStorage {
            stored: true,
            message: None,
        },
        Err(message) => WizardStorage {
            stored: false,
            message: Some(message),
        },
    }
}

/// The parameters that the camera path applies now to the selected camera
/// and the target, and the raw frame size (docs/10 §8). The wizard starts
/// from them.
pub fn wizard_base(
    state: &AppState,
    target_id: &str,
) -> Result<(CalibrationParams, u32, u32), String> {
    let device_id = state
        .camera_settings
        .snapshot()
        .selected_device_id
        .ok_or("Select a camera in Settings first")?;
    let calibration = state
        .camera_settings
        .aim_calibration(&device_id, target_id)?;
    let camera = calibration.camera;
    // Without a version, the shot decision applies the A/V offset of the
    // app settings (docs/09 §6). A wizard version keeps that offset.
    let params = match state.camera_settings.calibration_version(target_id) {
        Some(version) => version.params.clone(),
        None => with_camera(
            CalibrationParams {
                av_offset_us: state.app_settings.current().av_offset_us,
                ..CalibrationParams::default()
            },
            &camera,
        ),
    };
    Ok((params, camera.image_width, camera.image_height))
}

/// As [`wizard_base`], also for a camera without a scale for the target, as
/// on a new station (FR-CAL-007). The flag is true when the scale is
/// missing. The other values then come from the current version, else from
/// the app settings. The frame size is 0 × 0 until the camera gives a frame.
pub fn wizard_start_base(
    state: &AppState,
    target_id: &str,
) -> Result<(CalibrationParams, u32, u32, bool), String> {
    let store = &state.camera_settings;
    if store.has_scale(target_id) {
        let (params, width, height) = wizard_base(state, target_id)?;
        return Ok((params, width, height, false));
    }
    let device_id = store
        .snapshot()
        .selected_device_id
        .ok_or("Select a camera in Settings first")?;
    let params = match store.calibration_version(target_id) {
        Some(version) => version.params.clone(),
        None => CalibrationParams::from_settings(&state.app_settings.current()),
    };
    let (width, height) = store.frame_size(&device_id).unwrap_or_default();
    Ok((params, width, height, true))
}

/// Stores an accepted wizard result as a version of the current equipment
/// profile and the target, with the reason `wizard`, or `mpi` for the MPI
/// zero of the wizard and of `calib.mpi_zero`. The camera path uses it from
/// the next frame, so it applies from now (FR-CAL-007, FR-CAL-010,
/// FR-CAL-015, FR-COACH-008). Returns the version row. The caller reads the
/// other values of `params` in the same turn.
pub async fn store_wizard(
    state: &AppState,
    _turn: &Turn<'_>,
    target_id: &str,
    params: CalibrationParams,
    reason: VersionReason,
) -> Result<Value, String> {
    let (history, equipment_id) = wizard_context(state)?;
    oosst_core::geometry::Orientation::from_settings(&params.orientation)
        .map_err(|error| format!("Invalid calibration: {error}"))?;
    let row = store(
        state,
        &history,
        equipment_id,
        target_id,
        reason,
        params.clone(),
    )
    .await?;
    // The first scale lock of this camera and target. From the next frame,
    // the samples have an aim point.
    state.camera_settings.add_calibration(target_id, &params)?;
    Ok(row)
}

/// Writes a version of the selected camera and makes it current in the
/// camera path. Returns the version row.
async fn store(
    state: &AppState,
    history: &HistoryStore,
    equipment_id: String,
    target_id: &str,
    reason: VersionReason,
    mut params: CalibrationParams,
) -> Result<Value, String> {
    params.camera_id = state.camera_settings.snapshot().selected_device_id;
    let row = history
        .writer()
        .calibration_version_create(NewVersion {
            equipment_id,
            target_id: target_id.to_owned(),
            reason,
            params,
        })
        .await?;
    let version = parse(&row)?.ok_or("The new calibration version was not stored")?;
    // The settings file agrees with the version, so the import at the next
    // start adds no version with older values (docs/16 §4.7a).
    state
        .camera_settings
        .mirror_version(target_id, &version.params)?;
    state
        .camera_settings
        .set_calibration_version(target_id, version);
    Ok(row)
}

/// Loads the versions after a change to another equipment profile, and makes
/// them and the settings file agree (docs/10 §8).
///
/// - A version of the selected camera goes into the settings file. Thus the
///   next import does not put the values of the former profile into this
///   profile.
/// - A version that does not know its camera keeps its zero. The scale comes
///   from the calibration of the selected camera.
/// - A target that has versions of other cameras only takes the scale of
///   the selected camera.
/// - The zero of a calibration without a version of this profile belongs to
///   the former profile. It becomes 0.
///
/// `turn` started before the change of the profile, so no change between
/// them stores the values of the former profile in this profile.
pub async fn load_equipment(state: &AppState, turn: Turn<'_>) -> Result<(), String> {
    load_versions(state, &turn).await?;
    drop(turn);
    align_av_offset(state, false).await
}

async fn load_versions(state: &AppState, turn: &Turn<'_>) -> Result<(), String> {
    let foreign = load(state, turn).await?;
    if context(state).is_some() {
        let versions = state.camera_settings.calibration_versions();
        let cleared = state.camera_settings.clear_former_zeros(&versions)?;
        if cleared > 0 {
            tracing::info!(cleared, "zeros of the former equipment profile not used");
        }
    }
    let Some(device_id) = selected_camera(state) else {
        return Ok(());
    };
    let versions = state.camera_settings.calibration_versions();
    for (target_id, version) in versions.iter() {
        if version.params.camera_id.is_none() {
            let (reason, change) = (VersionReason::Import, CameraChange::Scale);
            record(state, turn, &device_id, target_id, reason, change).await?;
        } else {
            state
                .camera_settings
                .mirror_version(target_id, &version.params)?;
        }
    }
    for target_id in &foreign {
        let (reason, change) = (VersionReason::Import, CameraChange::All);
        record(state, turn, &device_id, target_id, reason, change).await?;
    }
    name_camera(state, turn).await
}

/// The selected camera, when the station stores versions of it.
fn selected_camera(state: &AppState) -> Option<String> {
    context(state)?;
    state.camera_settings.snapshot().selected_device_id
}

/// Stores each current version without a camera again, with the selected
/// camera. A later selection of another camera then knows that the version
/// is not valid for it. This occurs once for a version of an older station.
async fn name_camera(state: &AppState, _turn: &Turn<'_>) -> Result<(), String> {
    let Some((history, equipment_id)) = context(state) else {
        return Ok(());
    };
    let versions = state.camera_settings.calibration_versions();
    for (target_id, version) in versions.iter() {
        if version.params.camera_id.is_none() {
            let (equipment_id, params) = (equipment_id.clone(), version.params.clone());
            let reason = VersionReason::Import;
            store(state, &history, equipment_id, target_id, reason, params).await?;
        }
    }
    Ok(())
}

/// Gives the A/V offset `offset_us` to each current version (FR-SHOT-007,
/// docs/09 §6.1). The offset belongs to the camera and the microphone, not
/// to a target, so all targets of the current equipment profile and the
/// selected camera have the same offset. A version with this offset stays.
pub async fn set_av_offset(
    state: &AppState,
    offset_us: i32,
    reason: VersionReason,
) -> Result<(), String> {
    let _turn = turn(state).await;
    let versions = state.camera_settings.calibration_versions();
    for (target_id, version) in versions.iter() {
        if version.params.av_offset_us == offset_us {
            continue;
        }
        let Some((history, equipment_id)) = version_context(state, target_id) else {
            continue;
        };
        let params = CalibrationParams {
            av_offset_us: offset_us,
            ..version.params.clone()
        };
        store(state, &history, equipment_id, target_id, reason, params).await?;
    }
    Ok(())
}

/// Uses the A/V offset of one target for each target and for the app
/// settings, so Settings → Sound shows the offset that the shots use
/// (FR-CAL-006, FR-SHOT-007). The caller stored the offset for one target:
/// an accepted tap test or a restored version.
pub async fn share_av_offset(
    state: &AppState,
    offset_us: i32,
    reason: VersionReason,
) -> Result<(), String> {
    set_av_offset(state, offset_us, reason).await?;
    if state.app_settings.current().av_offset_us == offset_us {
        return Ok(());
    }
    crate::equipment_api::store_av_offset(state, offset_us).await
}

/// Makes the A/V offset of the versions and of the app settings agree
/// (FR-SHOT-007), after the station loaded the versions of another camera
/// or equipment profile. Stations before 2026-12-23 stored a tap test for
/// one target only. Thus the newest version with an offset other than 0
/// gives the offset. When each version has the offset 0, `keep_setting`
/// keeps the value of the app settings: an older station did not use it.
async fn align_av_offset(state: &AppState, keep_setting: bool) -> Result<(), String> {
    if context(state).is_none() {
        return Ok(());
    }
    let versions = state.camera_settings.calibration_versions();
    if versions.is_empty() {
        return Ok(());
    }
    let setting = state.app_settings.current().av_offset_us;
    // A version id is a UUID version 7, so the newest id is the largest.
    let measured = versions
        .values()
        .filter(|version| version.params.av_offset_us != 0)
        .max_by(|a, b| a.id.cmp(&b.id))
        .map(|version| version.params.av_offset_us);
    let offset_us = measured.unwrap_or(if keep_setting { setting } else { 0 });
    share_av_offset(state, offset_us, VersionReason::Import).await
}

/// Stores the camera calibrations of the selected camera in the settings
/// file as `import` versions of the current equipment profile, before the
/// camera path uses the versions (docs/16 §4.7a). The station calls it at
/// startup. A calibration that fails does not stop the import of the
/// others; the first error returns.
pub async fn import(state: &AppState) -> Result<(), String> {
    import_calibrations(state, &turn(state).await).await?;
    align_av_offset(state, true).await
}

/// The import after the selection of another camera. The versions of the
/// new camera give the A/V offset, also when it is 0. A camera without a
/// version keeps the offset of the app settings until its tap test. `turn`
/// started before the selection, so no change between them gives the scale
/// of the former camera to the new camera.
pub async fn import_selected(state: &AppState, turn: Turn<'_>) -> Result<(), String> {
    import_calibrations(state, &turn).await?;
    drop(turn);
    align_av_offset(state, false).await
}

async fn import_calibrations(state: &AppState, turn: &Turn<'_>) -> Result<(), String> {
    load(state, turn).await?;
    let settings = state.camera_settings.snapshot();
    let Some(device_id) = selected_camera(state) else {
        return Ok(());
    };
    let mut result = Ok(());
    for (key, calibration) in &settings.calibrations {
        if *key == format!("{device_id}|{}", calibration.target_id) {
            let recorded = record(
                state,
                turn,
                &device_id,
                &calibration.target_id,
                VersionReason::Import,
                CameraChange::All,
            )
            .await;
            result = result.and(recorded);
        }
    }
    result.and(name_camera(state, turn).await)
}
