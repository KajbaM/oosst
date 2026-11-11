//! Calibration versions of the camera path (FR-CAL-001, FR-CAL-015;
//! docs/10 §8–§9, docs/16 §4.7a).
//!
//! - `load` gives the current versions of the current equipment profile
//!   to the camera path. The camera path never reads the library (A4).
//! - `record` stores a new version after a change of a camera calibration
//!   (scale lock, zero entry, nudge, last-shot correction).
//! - `import` stores the camera calibrations of the station settings file
//!   as `import` versions at startup.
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
use std::sync::Arc;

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

/// Gives the current versions of the current equipment profile to the
/// camera path (FR-CAL-015).
pub async fn load(state: &AppState) -> Result<(), String> {
    let Some((history, equipment_id)) = context(state) else {
        state
            .camera_settings
            .set_calibration_versions(CalibrationVersions::new());
        return Ok(());
    };
    let versions = tokio::task::spawn_blocking(move || current_versions(&history, &equipment_id))
        .await
        .map_err(|error| error.to_string())??;
    state.camera_settings.set_calibration_versions(versions);
    Ok(())
}

/// Stores a version of the current equipment profile and the target with
/// the scale and the zero of the camera calibration of `device_id`. Then
/// makes it current in the camera path (FR-CAL-015). Does nothing for a
/// camera that is not selected, or when the values do not change.
pub async fn record(
    state: &AppState,
    device_id: &str,
    target_id: &str,
    reason: VersionReason,
) -> Result<(), String> {
    let Some((history, equipment_id)) = context(state) else {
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
    let base = match &current {
        Some(version) => version.params.clone(),
        None => CalibrationParams::from_settings(&state.app_settings.current()),
    };
    let params = with_camera(base, calibration);
    if current.is_some_and(|version| version.params == params) {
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
    let history = state
        .history
        .clone()
        .ok_or("The station has no library. The wizard result is not stored")?;
    if state.camera_settings.simulator().is_some() && history.is_default_library() {
        return Err(
            "Simulator mode uses the default library. The wizard result is not stored".to_owned(),
        );
    }
    let (equipment_id, _) = state
        .camera_settings
        .equipment()
        .ok_or("No equipment profile is current. The wizard result is not stored")?;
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
    let params = match state.camera_settings.calibration_version(target_id) {
        Some(version) => version.params.clone(),
        None => with_camera(CalibrationParams::default(), &camera),
    };
    Ok((params, camera.image_width, camera.image_height))
}

/// Stores an accepted wizard result as a version of the current equipment
/// profile and the target, with the reason `wizard`, or `mpi` for the MPI
/// zero. The camera path uses it from the next frame, so it applies from
/// now (FR-CAL-007, FR-CAL-010, FR-CAL-015). Returns the version row.
pub async fn store_wizard(
    state: &AppState,
    target_id: &str,
    params: CalibrationParams,
    reason: VersionReason,
) -> Result<Value, String> {
    let (history, equipment_id) = wizard_context(state)?;
    oosst_core::geometry::Orientation::from_settings(&params.orientation)
        .map_err(|error| format!("Invalid calibration: {error}"))?;
    store(state, &history, equipment_id, target_id, reason, params).await
}

/// Writes a version and makes it current in the camera path. Returns the
/// version row.
async fn store(
    state: &AppState,
    history: &HistoryStore,
    equipment_id: String,
    target_id: &str,
    reason: VersionReason,
    params: CalibrationParams,
) -> Result<Value, String> {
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
    state
        .camera_settings
        .set_calibration_version(target_id, version);
    Ok(row)
}

/// Stores the camera calibrations of the selected camera in the settings
/// file as `import` versions of the current equipment profile, before the
/// camera path uses the versions (docs/16 §4.7a).
pub async fn import(state: &AppState) -> Result<(), String> {
    load(state).await?;
    let settings = state.camera_settings.snapshot();
    let Some(device_id) = settings.selected_device_id.as_deref() else {
        return Ok(());
    };
    for (key, calibration) in &settings.calibrations {
        if *key == format!("{device_id}|{}", calibration.target_id) {
            record(
                state,
                device_id,
                &calibration.target_id,
                VersionReason::Import,
            )
            .await?;
        }
    }
    Ok(())
}
