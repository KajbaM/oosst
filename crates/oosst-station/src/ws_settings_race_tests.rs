//! Changes of the settings or of the equipment profile that fail or that come
//! at the same time. A test stops the first change between its two steps: a
//! future that the test does not poll does not continue.

use super::*;
use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::json;

/// Runs `change` until another thread did its first step, `done`, and then
/// stops it. The first wait of `change` can be for a lock that another test
/// holds, so the loop continues `change` until the step is done.
async fn stop_after<T>(
    what: &str,
    mut change: std::pin::Pin<&mut impl std::future::Future<Output = T>>,
    done: impl Fn() -> bool,
) {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        std::future::poll_fn(|context| {
            assert!(change.as_mut().poll(context).is_pending(), "{what}");
            std::task::Poll::Ready(())
        })
        .await;
        for _ in 0..10 {
            if done() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(Instant::now() < end, "timed out: {what}");
        tokio::task::yield_now().await;
    }
}

/// FR-SET-001 "Two clients change settings": a tap test stores its A/V
/// offset, and another client changes the detection threshold before the
/// workers have the offset. The workers then use both values.
#[tokio::test]
async fn fr_set_001_the_workers_use_the_last_settings_after_two_changes() {
    let rig = manual_rig();
    let (commands, mut receiver) = mpsc::channel(16);
    let state = AppState {
        commands,
        ..rig.state.clone()
    };
    let actor = tokio::spawn(async move {
        let mut last = None;
        while let Some(command) = receiver.recv().await {
            if let Command::AppSettings(settings) = command {
                last = Some(settings);
            }
        }
        last
    });
    let mut offset = Box::pin(crate::equipment_api::store_av_offset(&state, 5_000));
    stop_after("stored offset", offset.as_mut(), || {
        state.app_settings.current().av_offset_us == 5_000
    })
    .await;
    let patch = json!({"audio": {"abs_threshold_db": -33.0}});
    crate::equipment_api::patch_settings(&state, patch)
        .await
        .expect("threshold");
    offset.await.expect("offset");

    let expected = state.app_settings.current();
    assert_eq!(expected.av_offset_us, 5_000);
    assert_eq!(expected.audio.abs_threshold_db, -33.0);
    assert_eq!(**state.camera_settings.tracking.app.load(), *expected);
    drop(state);
    let last = actor.await.expect("actor").expect("settings");
    assert_eq!(*last, *expected, "the session actor has older settings");
    let folder = rig.folder.clone();
    drop(rig);
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-CAP-007 "Control change during a change of the profile": one client
/// changes the name of the current profile, and another client changes a
/// camera control. The profile keeps the new control value, also for the
/// next open of the camera.
#[tokio::test]
async fn fr_cap_007_a_new_name_of_the_profile_keeps_a_new_control_value() {
    let rig = manual_rig();
    let state = &rig.state;
    let id = rig.camera.equipment().expect("equipment").0;
    rig.camera.set_test_control(CAMERA, "gain", json!(5));
    crate::equipment_api::save_camera(state)
        .await
        .expect("first value");
    let patch = serde_json::from_value(json!({"name": "Match pistol"})).expect("patch");
    let update = crate::equipment_api::update(State(state.clone()), Path(id.clone()), Json(patch));
    let mut update = Box::pin(update);
    let row = || rig.store.equipment(&id).expect("read").expect("profile");
    stop_after("stored name", update.as_mut(), || {
        row()["name"] == "Match pistol"
    })
    .await;
    rig.camera.set_test_control(CAMERA, "gain", json!(9));
    crate::equipment_api::save_camera(state)
        .await
        .expect("second value");
    let _ = update.await.expect("name");

    assert_eq!(row()["camera"]["controls"]["gain"], 9);
    let (_, camera) = rig.camera.equipment().expect("equipment");
    assert_eq!(camera.controls.get("gain"), Some(&json!(9)));
    let folder = rig.folder.clone();
    drop(rig);
    let _ = std::fs::remove_dir_all(folder);
}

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

/// The state of `rig` with the camera settings file `path`.
fn with_camera_file(rig: &ManualRig, path: &std::path::Path) -> AppState {
    let camera = camera::CameraSettingsStore::load_from(path.to_owned());
    AppState {
        camera_settings: Arc::new(camera),
        ..rig.state.clone()
    }
}

/// FR-SET-001 "Hold time of the trace": both routes change one value.
#[tokio::test]
async fn fr_set_001_both_routes_change_the_hold_time() {
    let rig = manual_rig();
    let state = &rig.state;
    let hold = || async {
        let Json(answer) = crate::settings_api::trace_settings(State(state.clone())).await;
        let document = state.app_settings.current().trace.outside_hold_ms;
        assert_eq!(answer.outside_hold_ms, document);
        let Json(camera) = crate::settings_api::settings(State(state.clone())).await;
        assert_eq!(camera["trace"]["outside_hold_ms"], document);
        document
    };
    let put = |value: u32| {
        let request = json!({"outside_hold_ms": value});
        let request = serde_json::from_value(request).expect("request");
        crate::settings_api::update_trace_settings(State(state.clone()), Json(request))
    };
    assert_eq!(hold().await, 1500);
    assert_eq!(put(2000).await.expect("put").outside_hold_ms, 2000);
    assert_eq!(hold().await, 2000);
    let (status, _) = put(99).await.expect_err("below the minimum");
    assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(hold().await, 2000);
    let patch = json!({"trace": {"outside_hold_ms": 3000}});
    crate::equipment_api::patch_settings(state, patch)
        .await
        .expect("patch");
    assert_eq!(hold().await, 3000);
    let folder = rig.folder.clone();
    drop(rig);
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-SET-001 "Hold time of an older station": the value moves from the
/// camera settings file of 0.10.0 to the settings document, one time only.
#[tokio::test]
async fn fr_set_001_the_hold_time_of_an_older_station_moves_one_time() {
    let rig = manual_rig();
    let path = rig.folder.join("station-settings.v1.json");
    let released = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/releases/0.10.0/station-settings.v1.json"
    );
    std::fs::copy(released, &path).expect("camera file");
    let state = with_camera_file(&rig, &path);
    crate::equipment_api::start(&state).await.expect("start");
    assert_eq!(state.app_settings.base().trace.outside_hold_ms, 2200);
    let stored = std::fs::read(rig.folder.join("app-settings.json")).expect("settings file");
    let stored: serde_json::Value = serde_json::from_slice(&stored).expect("json");
    assert_eq!(stored["settings"]["trace"]["outside_hold_ms"], 2200);

    // The user goes back to the default. The next start keeps it.
    let reset = json!({"trace": {"outside_hold_ms": null}});
    crate::equipment_api::patch_settings(&state, reset)
        .await
        .expect("reset");
    let state = with_camera_file(&rig, &path);
    crate::equipment_api::start(&state)
        .await
        .expect("second start");
    assert_eq!(state.app_settings.current().trace.outside_hold_ms, 1500);
    let folder = rig.folder.clone();
    drop((rig, state));
    let _ = std::fs::remove_dir_all(folder);
}
