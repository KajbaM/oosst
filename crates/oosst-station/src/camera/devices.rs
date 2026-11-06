//! Device-level camera calls with the simulator dispatch (FR-CAP-011).
//!
//! In simulator mode (`--simulate`) the station lists only the simulated
//! camera, and calls for any other camera id fail. Outside simulator mode
//! every call goes to the platform adapter (V4L2 on Linux).

use super::{platform, CameraControl, CameraDevice, CameraModeSetting, CameraSettingsStore};
use serde_json::Value;
use std::sync::Arc;

/// The simulator devices when `id` is the simulated camera; an error for
/// any other camera in simulator mode; `None` outside simulator mode.
pub(super) fn simulator_for<'a>(
    settings: &'a CameraSettingsStore,
    id: &str,
) -> Result<Option<&'a Arc<crate::sim::SimDevices>>, String> {
    match settings.simulator() {
        None => Ok(None),
        Some(simulator) if id == crate::sim::CAMERA_ID => Ok(Some(simulator)),
        Some(_) => Err(format!(
            "Camera {id} is not available: the station runs with simulated devices"
        )),
    }
}

/// The cameras: only the simulated camera in simulator mode (FR-CAP-011).
pub fn enumerate(settings: &CameraSettingsStore) -> Vec<CameraDevice> {
    match settings.simulator() {
        Some(simulator) => vec![simulator.camera_device()],
        None => platform::enumerate(),
    }
}

pub fn modes(id: &str, settings: &CameraSettingsStore) -> Result<Value, String> {
    match simulator_for(settings, id)? {
        Some(simulator) => Ok(simulator.modes_json()),
        None => platform::modes(id),
    }
}

/// Selects a camera mode. The simulated camera has only the scenario mode.
pub fn set_mode(
    id: &str,
    mode: &CameraModeSetting,
    settings: &CameraSettingsStore,
) -> Result<CameraModeSetting, String> {
    match simulator_for(settings, id)? {
        Some(simulator) => {
            let only = simulator.mode();
            if *mode != only {
                return Err(format!(
                    "The simulated camera has one mode: {} {}x{} at {}/{} s",
                    only.fourcc,
                    only.width,
                    only.height,
                    only.interval_numerator,
                    only.interval_denominator
                ));
            }
            settings.save_mode(id, only.clone())?;
            Ok(only)
        }
        None => platform::set_mode(id, mode, settings),
    }
}

/// Camera controls. The simulated camera has none (docs/21 Q-SIM-1).
pub fn controls(id: &str, settings: &CameraSettingsStore) -> Result<Vec<CameraControl>, String> {
    match simulator_for(settings, id)? {
        Some(_) => Ok(Vec::new()),
        None => platform::controls(id, settings),
    }
}

pub fn set_control(
    id: &str,
    control_id: &str,
    value: &Value,
    settings: &CameraSettingsStore,
) -> Result<Value, String> {
    match simulator_for(settings, id)? {
        Some(_) => Err(format!("The simulated camera has no control {control_id}")),
        None => platform::set_control(id, control_id, value, settings),
    }
}
