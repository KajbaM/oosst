//! Device-level camera calls with the simulator dispatch (FR-CAP-011).
//!
//! In simulator mode (`--simulate`) the station lists only the simulated
//! camera, and calls for any other camera id fail. Outside simulator mode
//! every call goes to the platform adapter (V4L2 on Linux).

use super::{platform, CameraControl, CameraDevice, CameraModeSetting, CameraSettingsStore};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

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
        None => platform::enumerate(settings),
    }
}

pub fn modes(id: &str, settings: &CameraSettingsStore) -> Result<Value, String> {
    match simulator_for(settings, id)? {
        Some(simulator) => Ok(simulator.modes_json()),
        None => platform::modes(id, settings),
    }
}

/// Selects a camera mode. The simulated camera has the scenario rate
/// divided by 1, 2 and 4.
pub fn set_mode(
    id: &str,
    mode: &CameraModeSetting,
    settings: &CameraSettingsStore,
) -> Result<CameraModeSetting, String> {
    match simulator_for(settings, id)? {
        Some(simulator) => {
            if simulator.divider(mode).is_none() {
                let list: Vec<String> = simulator
                    .modes()
                    .iter()
                    .map(super::bandwidth::describe)
                    .collect();
                return Err(format!(
                    "The simulated camera has these modes: {}",
                    list.join(", ")
                ));
            }
            settings.save_mode(id, mode.clone())?;
            Ok(mode.clone())
        }
        None => platform::set_mode(id, mode, settings),
    }
}

/// Re-applies the stored control values of the simulated camera in the
/// defined order (FR-CAP-007). Returns the errors by control id.
pub(super) fn reapply_simulated(
    simulator: &crate::sim::SimDevices,
    settings: &CameraSettingsStore,
) -> BTreeMap<String, String> {
    let saved = settings.saved_controls(crate::sim::CAMERA_ID);
    let specs = simulator.controls.specs();
    let mut errors = BTreeMap::new();
    for (control_id, value) in super::controls::reapply_order(&specs, &saved) {
        let result = control_id
            .parse::<u32>()
            .map_err(|_| "Invalid control identifier".to_owned())
            .and_then(|id| simulator.controls.set(id, value));
        if let Err(error) = result {
            errors.insert(control_id.clone(), error);
        }
    }
    errors
}

/// Camera controls (FR-CAP-005). The simulated camera has one control of
/// every type (E2E-08).
pub fn controls(id: &str, settings: &CameraSettingsStore) -> Result<Vec<CameraControl>, String> {
    match simulator_for(settings, id)? {
        Some(simulator) => {
            let saved = settings.saved_controls(id);
            let errors = simulator.reapply_errors();
            let specs = simulator.controls.specs();
            Ok(specs
                .iter()
                .map(|spec| {
                    let key = spec.id.to_string();
                    super::controls::describe(
                        spec,
                        &specs,
                        simulator.controls.value(spec),
                        saved.get(&key).cloned(),
                        errors.get(&key).cloned(),
                    )
                })
                .collect())
        }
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
        Some(simulator) => {
            let numeric = control_id
                .parse::<u32>()
                .map_err(|_| "Invalid control identifier".to_owned())?;
            let read_back = simulator.controls.set(numeric, value)?;
            if !read_back.is_null() {
                settings.save_control(id, control_id, read_back.clone())?;
            }
            Ok(read_back)
        }
        None => platform::set_control(id, control_id, value, settings),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SCENARIO: &str = include_str!("../../../../testdata/scenarios/basic_ap10.json");

    #[test]
    fn fr_cap_007_simulated_controls_are_saved_and_reapplied_after_power_loss() {
        let scenario =
            oosst_core::simulator::scenario::Scenario::from_json(SCENARIO).expect("scenario");
        let simulator =
            crate::sim::SimDevices::new(scenario, "basic_ap10.json".into()).expect("devices");
        let store = CameraSettingsStore::simulated(Arc::clone(&simulator));
        let id = crate::sim::CAMERA_ID;
        let brightness = crate::sim::controls::BRIGHTNESS.to_string();
        let exposure = crate::sim::controls::EXPOSURE_ABSOLUTE.to_string();
        let auto = crate::sim::controls::AUTO_EXPOSURE.to_string();
        assert_eq!(
            set_control(id, &brightness, &json!(200), &store),
            Ok(json!(200))
        );
        assert_eq!(set_control(id, &auto, &json!(1), &store), Ok(json!(1)));
        assert_eq!(
            set_control(id, &exposure, &json!(20), &store),
            Ok(json!(20))
        );
        let button = crate::sim::controls::RESTORE_DEFAULTS.to_string();
        assert_eq!(
            set_control(id, &button, &Value::Null, &store),
            Ok(Value::Null)
        );
        assert!(
            !store.saved_controls(id).contains_key(&button),
            "buttons are not saved"
        );
        // A disconnect makes the device forget its values.
        simulator.controls.reset();
        let listed = controls(id, &store).expect("controls");
        let value = |listed: &[CameraControl], key: &str| {
            listed
                .iter()
                .find(|control| control.id == key)
                .map(|control| control.current.clone())
        };
        assert_eq!(value(&listed, &brightness), Some(json!(128)));
        // The exposure is only active after the auto mode is manual again,
        // so the auto mode must be re-applied first.
        let errors = reapply_simulated(&simulator, &store);
        assert!(errors.is_empty(), "{errors:?}");
        let listed = controls(id, &store).expect("controls");
        assert_eq!(value(&listed, &brightness), Some(json!(200)));
        assert_eq!(value(&listed, &exposure), Some(json!(20)));
        let inactive = listed
            .iter()
            .find(|control| control.id == exposure)
            .expect("exposure");
        assert!(!inactive.inactive);
        let kinds: std::collections::BTreeSet<&str> =
            listed.iter().map(|control| control.kind.as_str()).collect();
        assert_eq!(
            kinds.into_iter().collect::<Vec<_>>(),
            ["bitmask", "bool", "button", "int", "int_menu", "menu"]
        );
    }
}
