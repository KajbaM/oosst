//! FR-CAL-015: two changes of a calibration at the same time, for example
//! from a tablet at the lane and a computer. Each version starts from the
//! version before it, so no change is lost.

use super::*;
use axum::{extract::State, Json};
use serde_json::{json, Value};

/// The change of `Settings → Calibration`.
async fn patch(state: &AppState, fields: Value) -> Value {
    let mut body = json!({"target_id": TARGET});
    body.as_object_mut()
        .expect("object")
        .extend(fields.as_object().expect("fields").clone());
    let Json(answer) = crate::calibration_api::update_current(State(state.clone()), Json(body))
        .await
        .expect("change");
    answer
}

/// FR-CAL-015 "Two changes at the same time": one client turns the image and
/// the other client types the roll. The current version has both values.
#[tokio::test]
async fn fr_cal_015_two_changes_at_the_same_time_are_both_in_the_version() {
    let rig = manual_rig();
    let state = &rig.state;
    crate::calibration_sync::import(state)
        .await
        .expect("import");
    let (..) = tokio::join!(
        patch(state, json!({"orientation": {"mirror_h": true}})),
        patch(state, json!({"roll_deg": 1.5})),
    );
    let version = rig.camera.calibration_version(TARGET).expect("version");
    assert!(version.params.orientation.mirror_h, "{version:?}");
    assert_eq!(version.params.roll_deg, 1.5, "{version:?}");
    // The library has the same current version.
    let equipment = rig.camera.equipment().expect("equipment").0;
    let stored = rig
        .store
        .calibration_current(&equipment, TARGET)
        .expect("read")
        .expect("profile");
    assert_eq!(stored["version"]["id"], version.id.as_str());
    assert_eq!(stored["version"]["params"]["roll_deg"], 1.5);
    let folder = rig.folder.clone();
    drop(rig);
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-CAL-015 "Two changes at the same time": a zero from Settings and a
/// change of the roll. Before, the change that ended last put the former
/// value of the other change back.
#[tokio::test]
async fn fr_cal_015_a_zero_and_a_roll_at_the_same_time_are_both_in_the_version() {
    let rig = manual_rig();
    let state = &rig.state;
    crate::calibration_sync::import(state)
        .await
        .expect("import");
    for round in 1..=20 {
        let value = f64::from(round) / 10.0;
        let request = serde_json::from_value(
            json!({"target_id": TARGET, "zero_x_mm": value, "zero_y_mm": -value}),
        )
        .expect("request");
        let zero = crate::camera_api::camera_set_zero(
            State(state.clone()),
            axum::extract::Path(CAMERA.to_owned()),
            Json(request),
        );
        let (zero, _) = tokio::join!(zero, patch(state, json!({"roll_deg": value})));
        let _ = zero.expect("zero");
        let version = rig.camera.calibration_version(TARGET).expect("version");
        assert_eq!(version.params.zero_mm, [value, -value], "round {round}");
        assert_eq!(version.params.roll_deg, value, "round {round}");
        let entry = rig
            .camera
            .calibration_for(CAMERA, TARGET)
            .expect("settings entry");
        assert_eq!(
            (entry.zero_x_mm, entry.zero_y_mm),
            (value, -value),
            "round {round}"
        );
    }
    let folder = rig.folder.clone();
    drop(rig);
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-CAL-015 "Two changes at the same time": a change of the roll while the
/// station changes the equipment profile. The change goes to one of the two
/// profiles. The camera path and the library have the same version of the new
/// profile, and the zeros of the profiles do not mix.
#[tokio::test]
async fn fr_cal_015_a_change_during_a_change_of_the_equipment_stays_in_one_profile() {
    use crate::history::calibration::{NewVersion, VersionReason};
    let rig = manual_rig();
    let state = &rig.state;
    let first = rig.camera.equipment().expect("equipment").0;
    let patch_b = serde_json::from_value(json!({"name": "Second gun"})).expect("patch");
    let second = rig.writer.equipment_create(patch_b).await.expect("profile")["id"]
        .as_str()
        .expect("id")
        .to_owned();
    for (equipment, zero) in [(&first, 1.0), (&second, 2.0)] {
        let version = NewVersion {
            equipment_id: equipment.clone(),
            target_id: TARGET.to_owned(),
            reason: VersionReason::Manual,
            params: CalibrationParams {
                zero_mm: [zero, 0.0],
                ..locked()
            },
        };
        rig.writer
            .calibration_version_create(version)
            .await
            .expect("version");
    }
    crate::equipment_api::activate(state, &second)
        .await
        .expect("second");
    for round in 1..=20 {
        let (next, zero) = if round % 2 == 1 {
            (&first, 1.0)
        } else {
            (&second, 2.0)
        };
        let roll = f64::from(round) / 10.0;
        let (activated, _) = tokio::join!(
            crate::equipment_api::activate(state, next),
            patch(state, json!({"roll_deg": roll})),
        );
        activated.expect("activate");
        let version = rig.camera.calibration_version(TARGET).expect("version");
        assert_eq!(version.params.zero_mm, [zero, 0.0], "round {round}");
        let stored = rig
            .store
            .calibration_current(next, TARGET)
            .expect("read")
            .expect("profile");
        assert_eq!(
            stored["version"]["id"],
            version.id.as_str(),
            "round {round}"
        );
    }
    let folder = rig.folder.clone();
    drop(rig);
    let _ = std::fs::remove_dir_all(folder);
}
