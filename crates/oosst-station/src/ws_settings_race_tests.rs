//! Changes of the settings that fail or that come at the same time.

use super::*;
use axum::{extract::State, Json};
use serde_json::json;

/// FR-SHOT-013 "Live threshold": a threshold that the station cannot store
/// gives an error, and the running capture keeps the former threshold.
#[tokio::test]
async fn fr_shot_013_a_threshold_that_is_not_stored_does_not_change_the_capture() {
    let rig = manual_rig();
    let state = &rig.state;
    state.audio.start_test_capture();
    // A folder in the place of the settings file: no save can work.
    std::fs::create_dir_all(rig.folder.join("app-settings.json").join("x")).expect("folder");
    let former = state.app_settings.current().audio.abs_threshold_db;
    let request = serde_json::from_value(json!({"threshold_dbfs": -33.0})).expect("request");
    let answer = crate::audio_api::audio_set_threshold(State(state.clone()), Json(request)).await;
    assert!(answer.is_err());
    assert_eq!(state.audio.status()["config"]["threshold_dbfs"], former);
    let folder = rig.folder.clone();
    drop(rig);
    let _ = std::fs::remove_dir_all(folder);
}
