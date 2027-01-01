//! Device-level camera calls with the simulator dispatch (FR-CAP-011).
//!
//! In simulator mode (`--simulate`) the station lists only the simulated
//! camera, and calls for any other camera id fail. Outside simulator mode
//! every call goes to the platform adapter (V4L2 on Linux).

use super::{platform, CameraControl, CameraDevice, CameraModeSetting, CameraSettingsStore};
use serde_json::{json, Value};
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
/// An error tells why the system gave no list.
pub fn enumerate(settings: &CameraSettingsStore) -> Result<Vec<CameraDevice>, String> {
    match settings.simulator() {
        Some(simulator) => {
            simulator.wait_for_answer();
            Ok(vec![simulator.camera_device()])
        }
        None => platform::enumerate(settings),
    }
}

fn mode_report(id: &str, settings: &CameraSettingsStore) -> Result<Value, String> {
    match simulator_for(settings, id)? {
        Some(simulator) => {
            simulator.wait_for_answer();
            Ok(simulator.modes_json())
        }
        None => platform::modes(id, settings).map(super::mode_choice::without_repeats),
    }
}

/// The modes for the clients (docs/17 §4.1): `start_mode` is the mode that
/// the camera uses or opens in, and `fallback_mode` is the mode in use when
/// the camera lost its saved mode. `start_mode` is `null` for a camera that
/// reports no mode.
pub fn modes(id: &str, settings: &CameraSettingsStore) -> Result<Value, String> {
    let mut report = mode_report(id, settings)?;
    let fallback = settings.fallback_mode(id);
    let start = fallback.clone().or_else(|| {
        let wanted = &settings.tracking.app.load().camera;
        super::mode_choice::start(&report, &settings.saved_modes(id), wanted)
    });
    report["fallback_mode"] = json!(fallback);
    report["start_mode"] = json!(start);
    Ok(report)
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
        if let Some(error) = super::controls::reapply_error(value, result) {
            errors.insert(control_id.clone(), error);
        }
    }
    errors
}

/// Re-applies the stored control values of the camera in the defined
/// order (FR-CAP-007), for example when a session opens with an equipment
/// profile (FR-PRO-002).
pub fn reapply(id: &str, settings: &CameraSettingsStore) -> Result<(), String> {
    match simulator_for(settings, id)? {
        Some(simulator) => {
            simulator.set_reapply_errors(reapply_simulated(simulator, settings));
            Ok(())
        }
        None => platform::controls(id, settings, true).map(|_| ()),
    }
}

/// Camera controls (FR-CAP-005). While no capture of the camera runs, the
/// stored values are applied again first, because the device can lose them.
/// A running capture applied them at its open, and a write can disturb its
/// pictures, so the read then changes nothing (FR-CAP-007).
pub fn controls(id: &str, settings: &CameraSettingsStore) -> Result<Vec<CameraControl>, String> {
    list_controls(id, settings, !settings.is_capturing(id))
}

/// Camera controls without a change of the camera, for the device list that
/// each client reads again and again.
pub fn read_controls(
    id: &str,
    settings: &CameraSettingsStore,
) -> Result<Vec<CameraControl>, String> {
    list_controls(id, settings, false)
}

/// The controls of a real camera, or of the simulated camera, which has one
/// control of every type (E2E-08) and gets the stored values at its open.
fn list_controls(
    id: &str,
    settings: &CameraSettingsStore,
    write: bool,
) -> Result<Vec<CameraControl>, String> {
    match simulator_for(settings, id)? {
        Some(simulator) => {
            simulator.wait_for_answer();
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
        None => platform::controls(id, settings, write),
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
            simulator.wait_for_answer();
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

    /// The camera settings of each release load with each value: the scale,
    /// the zero, the mode, the selected camera and the trace settings. Only
    /// a unit test can compare them, because the simulator has its own.
    #[test]
    fn nfr_data_002_camera_settings_of_each_release_load_without_a_loss() {
        let releases =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/releases");
        let mut count = 0;
        for entry in std::fs::read_dir(releases).expect("releases") {
            let path = entry
                .expect("entry")
                .path()
                .join("station-settings.v1.json");
            let text = std::fs::read(&path).expect("camera settings");
            let former: serde_json::Value = serde_json::from_slice(&text).expect("JSON");
            let store = CameraSettingsStore::load_from(path.clone());
            assert_eq!(store.load_error(), None, "{}", path.display());
            let now = serde_json::to_value(store.snapshot()).expect("JSON");
            for (name, value) in former.as_object().expect("object") {
                assert_eq!(now[name], *value, "{name} in {}", path.display());
            }
            count += 1;
        }
        assert!(count >= 5, "{count} releases");
    }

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

    /// FR-CAP-007: two equipment profiles use the same simulated camera
    /// with different exposure values. Each (re)open applies the values of
    /// the current profile, the auto mode first. A change goes into the
    /// current profile only.
    #[test]
    fn fr_cap_007_control_values_are_scoped_to_equipment() {
        let scenario =
            oosst_core::simulator::scenario::Scenario::from_json(SCENARIO).expect("scenario");
        let simulator =
            crate::sim::SimDevices::new(scenario, "basic_ap10.json".into()).expect("devices");
        let store = CameraSettingsStore::simulated(Arc::clone(&simulator));
        let id = crate::sim::CAMERA_ID;
        let auto = crate::sim::controls::AUTO_EXPOSURE.to_string();
        let exposure = crate::sim::controls::EXPOSURE_ABSOLUTE.to_string();
        let profile = |value: i64| crate::camera::EquipmentCamera {
            device_id: Some(id.to_owned()),
            controls: [
                (exposure.clone(), json!(value)),
                (auto.clone(), json!(crate::sim::controls::EXPOSURE_MANUAL)),
            ]
            .into(),
            ..Default::default()
        };
        let current = |store: &CameraSettingsStore| {
            controls(id, store)
                .expect("controls")
                .into_iter()
                .find(|control| control.id == exposure)
                .map(|control| control.current)
        };
        for (name, value) in [("a", 20), ("b", 50), ("a", 20)] {
            store.set_equipment(name, profile(value)).expect("current");
            // The camera opens again with its default values: the auto
            // mode makes the exposure inactive until the manual mode is set.
            simulator.controls.reset();
            reapply(id, &store).expect("reapply");
            assert!(simulator.reapply_errors().is_empty(), "{name}");
            assert_eq!(current(&store), Some(json!(value)), "profile {name}");
        }
        assert_eq!(
            set_control(id, &exposure, &json!(30), &store),
            Ok(json!(30))
        );
        let (name, camera) = store.equipment().expect("current profile");
        assert_eq!(
            (name.as_str(), &camera.controls[&exposure]),
            ("a", &json!(30))
        );
        store.set_equipment("b", profile(50)).expect("current");
        assert_eq!(store.saved_controls(id)[&exposure], json!(50));
    }

    /// FR-PRO-002: the profile holds the mode and the controls of its own
    /// camera. A change on another camera does not touch them, and the
    /// selection of another camera brings the last values of that camera.
    #[test]
    fn fr_pro_002_the_profile_never_holds_the_values_of_another_camera() {
        let scenario =
            oosst_core::simulator::scenario::Scenario::from_json(SCENARIO).expect("scenario");
        let simulator =
            crate::sim::SimDevices::new(scenario, "basic_ap10.json".into()).expect("devices");
        let store = CameraSettingsStore::simulated(simulator);
        let mode = |fourcc: &str| CameraModeSetting {
            fourcc: fourcc.to_owned(),
            width: 640,
            height: 480,
            interval_numerator: 1,
            interval_denominator: 30,
        };
        store
            .set_equipment("p", crate::camera::EquipmentCamera::default())
            .expect("profile");
        store.save_device("a", None).expect("select a");
        store.save_mode("a", mode("MJPG")).expect("mode a");
        store.save_control("a", "gain", json!(5)).expect("gain a");
        // Values of a camera that is not in the profile.
        store.save_mode("b", mode("GREY")).expect("mode b");
        store.save_control("b", "gain", json!(9)).expect("gain b");
        let profile = || store.equipment().expect("profile").1;
        assert_eq!(profile().mode, Some(mode("MJPG")));
        assert_eq!(profile().controls["gain"], json!(5));
        // The selection of b, of a new camera c, and of a again.
        store.save_device("b", None).expect("select b");
        assert_eq!(profile().mode, Some(mode("GREY")));
        assert_eq!(profile().controls["gain"], json!(9));
        store.save_device("c", None).expect("select c");
        assert_eq!((profile().mode, profile().controls.len()), (None, 0));
        store.save_device("a", None).expect("select a again");
        assert_eq!(profile().mode, Some(mode("MJPG")));
        assert_eq!(profile().controls["gain"], json!(5));
    }

    /// FR-CAP-007 "Read of the controls during a capture": such a read does
    /// not apply the stored values, so it shows the errors of the last
    /// re-apply. A new value of a control removes its error.
    #[test]
    fn fr_cap_007_the_errors_of_the_last_reapply_stay_until_a_new_value() {
        let store = CameraSettingsStore::with_audio_test_history(std::time::Instant::now());
        assert!(store.reapply_errors("a").is_empty());
        let error = |id: &str| (id.to_owned(), "The camera reads back 192".to_owned());
        store.set_reapply_errors("a", [error("1"), error("2")].into());
        store.set_reapply_errors("b", [error("1")].into());
        store.save_control("a", "1", json!(5)).expect("control");
        assert_eq!(store.reapply_errors("a"), [error("2")].into());
        assert_eq!(store.reapply_errors("b"), [error("1")].into());
        store.set_reapply_errors("a", BTreeMap::new());
        assert!(store.reapply_errors("a").is_empty());
    }

    /// FR-CAP-007 "A save that fails": the profile in memory keeps its camera,
    /// mode and control values, so the next open of the camera does not use a
    /// value that the station refused.
    #[test]
    fn fr_cap_007_a_failed_save_does_not_change_the_profile() {
        let folder =
            std::env::temp_dir().join(format!("oosst-camera-refused-{}", uuid::Uuid::now_v7()));
        let settings = folder.join("settings");
        std::fs::create_dir_all(&settings).expect("folder");
        let store = CameraSettingsStore::load_from(settings.join("station-settings.v1.json"));
        let mode = |interval_denominator: u32| CameraModeSetting {
            fourcc: "MJPG".to_owned(),
            width: 640,
            height: 480,
            interval_numerator: 1,
            interval_denominator,
        };
        store
            .set_equipment("p", crate::camera::EquipmentCamera::default())
            .expect("profile");
        store.save_device("a", None).expect("select a");
        store.save_mode("a", mode(60)).expect("mode");
        store.save_control("a", "gain", json!(5)).expect("gain");
        store.set_fallback_mode("a", Some(mode(30)));
        // A file in the place of the folder: no save can work.
        std::fs::remove_dir_all(&settings).expect("remove");
        std::fs::write(&settings, b"").expect("file");
        store.save_mode("a", mode(120)).expect_err("mode");
        store
            .save_control("a", "gain", json!(9))
            .expect_err("control");
        store.save_device("b", None).expect_err("select b");
        let profile = store.equipment().expect("profile").1;
        assert_eq!(profile.device_id.as_deref(), Some("a"));
        assert_eq!(profile.mode, Some(mode(60)));
        assert_eq!(profile.controls["gain"], json!(5));
        assert_eq!(store.fallback_mode("a"), Some(mode(30)));
        std::fs::remove_dir_all(folder).expect("cleanup");
    }

    /// FR-CAP-002, FR-EXT-002: at a port without the saved mode, the camera
    /// runs a fallback mode. The stream list and the checks of the wizard
    /// describe the mode that runs.
    #[test]
    fn fr_cap_002_the_stream_and_the_wizard_show_the_fallback_mode() {
        let store = std::sync::Arc::new(CameraSettingsStore::with_audio_test_history(
            std::time::Instant::now(),
        ));
        let mode = |fourcc: &str, rate: u32| CameraModeSetting {
            fourcc: fourcc.to_owned(),
            width: 1280,
            height: 720,
            interval_numerator: 1,
            interval_denominator: rate,
        };
        store.save_device("a", None).expect("select a");
        store.save_mode("a", mode("MJPG", 60)).expect("saved mode");
        store
            .note_open_mode("a", &mode("YUYV", 10))
            .expect("fallback");
        let adapter = crate::sources::CameraSource {
            settings: std::sync::Arc::clone(&store),
        };
        assert_eq!(
            crate::sources::SourceAdapter::streams(&adapter)[0].rate_hz,
            Some(10.0)
        );
        assert_eq!(store.device_input("a").format.as_deref(), Some("YUYV"));
    }

    /// FR-CAP-002 "Fallback mode", A10: a camera that does not have its
    /// saved mode now opens in another mode, and the saved mode stays. A
    /// camera without a saved mode saves the mode of its first start.
    #[test]
    fn fr_cap_002_a_fallback_mode_does_not_replace_the_saved_mode() {
        let scenario =
            oosst_core::simulator::scenario::Scenario::from_json(SCENARIO).expect("scenario");
        let simulator =
            crate::sim::SimDevices::new(scenario, "basic_ap10.json".into()).expect("devices");
        let store = CameraSettingsStore::simulated(simulator);
        let mode = |width: u32, interval_numerator: u32| CameraModeSetting {
            fourcc: "MJPG".to_owned(),
            width,
            height: 720,
            interval_numerator,
            interval_denominator: 6_000,
        };
        let (fast, slow, rounded) = (mode(1280, 100), mode(640, 200), mode(1280, 101));
        store
            .set_equipment("p", crate::camera::EquipmentCamera::default())
            .expect("profile");
        store.save_device("a", None).expect("select a");
        // The first start.
        store.note_open_mode("a", &fast).expect("first start");
        assert_eq!(store.saved_mode("a"), Some(fast.clone()));
        assert_eq!(store.mode_fallback("a"), None);
        // A slower USB port does not have the mode.
        store.note_open_mode("a", &slow).expect("fallback");
        assert_eq!(store.saved_modes("a"), std::slice::from_ref(&fast));
        assert_eq!(store.mode_for("a"), Some(slow.clone()));
        assert_eq!(store.mode_fallback("a"), Some((fast.clone(), slow.clone())));
        assert_eq!(store.snapshot().modes["a"], fast);
        // The camera is at the first port again. The driver rounds the
        // interval.
        store.note_open_mode("a", &rounded).expect("saved mode");
        assert_eq!(store.mode_for("a"), Some(fast.clone()));
        assert_eq!(store.mode_fallback("a"), None);
        // The user selects the mode that the slower port has.
        store.note_open_mode("a", &slow).expect("fallback");
        store.save_mode("a", slow.clone()).expect("selection");
        assert_eq!(store.mode_for("a"), Some(slow));
        assert_eq!(store.mode_fallback("a"), None);
        assert!(store.mode_fallback("b").is_none());
        // A profile without a camera has the fast mode. The slower port
        // does not replace it, and the unplugged camera has no fallback.
        let without_camera = crate::camera::EquipmentCamera {
            mode: Some(fast.clone()),
            ..Default::default()
        };
        store.set_equipment("q", without_camera).expect("profile");
        let slow = mode(640, 200);
        store.note_open_mode("a", &slow).expect("fallback");
        let profile = store.equipment().expect("profile").1;
        assert_eq!(profile.mode, Some(fast.clone()));
        assert_eq!(store.mode_fallback("a"), Some((fast, slow)));
        store.forget_fallback_mode("a");
        assert_eq!(store.mode_fallback("a"), None);
    }

    /// FR-CAP-002 "Mode that the Camera page shows": the station tells the
    /// mode that the camera opens in, also before the first capture.
    #[test]
    fn fr_cap_002_the_mode_list_has_the_mode_that_the_camera_opens_in() {
        let scenario =
            oosst_core::simulator::scenario::Scenario::from_json(SCENARIO).expect("scenario");
        let simulator =
            crate::sim::SimDevices::new(scenario, "basic_ap10.json".into()).expect("devices");
        let store = CameraSettingsStore::simulated(Arc::clone(&simulator));
        let id = crate::sim::CAMERA_ID;
        let start = || modes(id, &store).expect("modes")["start_mode"].clone();
        let all = simulator.modes();
        let fps = |mode: &CameraModeSetting| {
            f64::from(mode.interval_denominator) / f64::from(mode.interval_numerator)
        };
        let fastest = all
            .iter()
            .max_by(|a, b| fps(a).total_cmp(&fps(b)))
            .expect("mode");
        let slowest = all
            .iter()
            .min_by(|a, b| fps(a).total_cmp(&fps(b)))
            .expect("mode");
        assert_eq!(start(), json!(fastest), "no saved mode");
        store.save_mode(id, slowest.clone()).expect("saved mode");
        assert_eq!(start(), json!(slowest), "the saved mode");
        store.set_fallback_mode(id, Some(fastest.clone()));
        assert_eq!(start(), json!(fastest), "the mode in use");
        // Another camera had this mode.
        store.set_fallback_mode(id, None);
        let foreign = CameraModeSetting {
            width: 1,
            ..slowest.clone()
        };
        store.save_mode(id, foreign).expect("saved mode");
        assert_eq!(start(), json!(fastest), "a mode that the camera lost");
    }

    /// FR-CAP-002: the user selects the mode in which the camera already
    /// runs as a fallback. The selection replaces the saved mode, and the
    /// camera does not stop.
    #[test]
    fn fr_cap_002_the_selection_of_the_fallback_mode_saves_it() {
        let scenario =
            oosst_core::simulator::scenario::Scenario::from_json(SCENARIO).expect("scenario");
        let simulator =
            crate::sim::SimDevices::new(scenario, "basic_ap10.json".into()).expect("devices");
        let store = CameraSettingsStore::simulated(simulator);
        let mode = |interval_numerator: u32| CameraModeSetting {
            fourcc: "MJPG".to_owned(),
            width: 640,
            height: 480,
            interval_numerator,
            interval_denominator: 100,
        };
        store.note_open_mode("a", &mode(1)).expect("first start");
        store.note_open_mode("a", &mode(2)).expect("fallback");
        let counters = store.start_performance("a");
        let format = super::super::SourceFormat {
            width: 640,
            height: 480,
            stride: 640,
            fourcc: "MJPG".to_owned(),
            period_us: 20_000,
        };
        assert!(counters.format.set(format).is_ok());
        let answer = super::super::live_mode::change_mode("a", &mode(2), &store);
        assert_eq!(answer, Ok(mode(2)));
        assert_eq!(store.mode_fallback("a"), None);
        assert_eq!(store.saved_mode("a"), Some(mode(2)));
        assert!(!counters.reopen.load(std::sync::atomic::Ordering::Acquire));
    }
}
