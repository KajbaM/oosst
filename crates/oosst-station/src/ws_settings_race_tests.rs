//! Changes of the settings that fail or that come at the same time. A test
//! stops the first change between its two steps: a future that the test does
//! not poll does not continue.

use super::*;
use axum::{extract::State, Json};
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
