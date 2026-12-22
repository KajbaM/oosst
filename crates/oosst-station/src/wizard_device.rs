//! The station side of two calibration wizard steps (FR-CAL-007, docs/13
//! §7.5): the measured state of the camera for the device check, and the
//! taught shots for the teach step. The core decides (`oosst_core::wizard`).

use crate::sim::controls::{AUTO_EXPOSURE, EXPOSURE_DYNAMIC_FRAMERATE};
use crate::{camera, AppState};
use oosst_core::audio::FireKind;
use oosst_core::wizard::{DeviceInput, TaughtShots};
use serde_json::Value;

/// `V4L2_CID_EXPOSURE_AUTO` values with a manual exposure time: manual mode
/// and shutter priority.
const MANUAL_EXPOSURE: [i64; 2] = [1, 2];

/// The value of a control as an integer; a boolean gives 0 or 1.
fn integer(controls: &[(u32, Value)], id: u32) -> Option<i64> {
    let (_, value) = controls.iter().find(|(control, _)| *control == id)?;
    value.as_i64().or_else(|| value.as_bool().map(i64::from))
}

fn exposure_state(controls: &[(u32, Value)]) -> (Option<bool>, Option<bool>) {
    (
        integer(controls, AUTO_EXPOSURE).map(|value| MANUAL_EXPOSURE.contains(&value)),
        integer(controls, EXPOSURE_DYNAMIC_FRAMERATE).map(|value| value == 0),
    )
}

/// Reads the exposure controls of the camera. A camera without an answer
/// gives no value, and the reason goes to the log (A10).
fn read_exposure(state: &AppState, device_id: &str) -> (Option<bool>, Option<bool>) {
    match camera::controls(device_id, &state.camera_settings) {
        Ok(controls) => {
            let values: Vec<(u32, Value)> = controls
                .into_iter()
                .filter_map(|control| Some((control.id.parse().ok()?, control.current)))
                .collect();
            exposure_state(&values)
        }
        Err(error) => {
            tracing::warn!(%error, "device check: no camera controls");
            (None, None)
        }
    }
}

/// The measured state of the selected camera. `known` has the values of an
/// earlier read, so a poll of the wizard state sends no request to the
/// camera.
pub async fn device_input(state: &AppState, known: Option<&DeviceInput>) -> DeviceInput {
    let settings = state.camera_settings.snapshot();
    let Some(device_id) = settings.selected_device_id else {
        return DeviceInput::default();
    };
    let measured = state.camera_settings.device_input(&device_id);
    let format = settings.modes.get(&device_id);
    let format = format.map(|mode| mode.fourcc.clone());
    let (exposure_manual, exposure_priority_off) = match known {
        Some(known) => (known.exposure_manual, known.exposure_priority_off),
        None => {
            let state = state.clone();
            tokio::task::spawn_blocking(move || read_exposure(&state, &device_id))
                .await
                .unwrap_or_default()
        }
    };
    DeviceInput {
        format,
        exposure_manual,
        exposure_priority_off,
        ..measured
    }
}

/// The shots of each fingerprint of the current equipment profile.
pub fn taught_shots(state: &AppState) -> TaughtShots {
    let shots = |kind| {
        state
            .audio
            .fingerprint(kind)
            .map(|print| u32::try_from(print.shots).unwrap_or(u32::MAX))
    };
    TaughtShots {
        live: shots(FireKind::Live),
        dry: shots(FireKind::Dry),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fr_cal_007_device_check_reads_the_exposure_mode_and_the_priority() {
        let state = |auto: Value, priority: Value| {
            exposure_state(&[
                (AUTO_EXPOSURE, auto),
                (EXPOSURE_DYNAMIC_FRAMERATE, priority),
            ])
        };
        assert_eq!(state(json!(1), json!(false)), (Some(true), Some(true)));
        assert_eq!(state(json!(2), json!(0)), (Some(true), Some(true)));
        assert_eq!(state(json!(3), json!(true)), (Some(false), Some(false)));
        assert_eq!(state(json!(0), json!(1)), (Some(false), Some(false)));
        // A value that the camera does not give is not a decision.
        assert_eq!(state(Value::Null, json!(1)), (None, Some(false)));
        assert_eq!(exposure_state(&[]), (None, None));
    }
}
