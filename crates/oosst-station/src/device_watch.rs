//! The device watcher (FR-CAP-008, FR-CAP-009, NFR-REL-003, docs/14 §8.1,
//! §10).
//!
//! - Every 500 ms it checks that the selected camera is present (sysfs
//!   and `/dev`, without opening the device) and gives the camera identity
//!   to the audio service for the camera microphone preference. A removed
//!   camera is therefore detected within 1 s, also when no capture runs.
//! - Every 250 ms it lets the audio service open a lost microphone again
//!   (one attempt per second).
//! - Every 1 s it checks that the selected microphone is present, without
//!   opening it (FR-EXT-002), so a missing microphone shows also when no
//!   capture runs.
//!
//! The camera capture itself is opened again by the input loop
//! (`run_inputs`) while a camera session runs.

use crate::{task_guard::TaskGuard, AppState};
use std::{sync::Arc, time::Duration};
use tokio::time::{self, MissedTickBehavior};

/// Interval of the camera presence check.
pub const CAMERA_POLL: Duration = Duration::from_millis(500);
/// Interval of the microphone supervisor check.
pub const MICROPHONE_POLL: Duration = Duration::from_millis(250);
/// Interval of the microphone presence check.
pub const MICROPHONE_PRESENCE_POLL: Duration = Duration::from_secs(1);

/// Starts the camera and microphone watchers. They run until the station
/// stops (NFR-REL-021).
pub fn start(guard: &TaskGuard, state: &AppState) {
    let audio = Arc::clone(&state.audio);
    guard.run("microphone recovery", move || {
        let audio = Arc::clone(&audio);
        every(MICROPHONE_POLL, move || {
            if audio.needs_restart() {
                audio.supervise();
            }
        })
    });
    let audio = Arc::clone(&state.audio);
    guard.run("microphone check", move || {
        let audio = Arc::clone(&audio);
        every(MICROPHONE_PRESENCE_POLL, move || audio.check_presence())
    });
    let (settings, audio) = (Arc::clone(&state.camera_settings), Arc::clone(&state.audio));
    guard.run("camera check", move || {
        let (settings, audio) = (Arc::clone(&settings), Arc::clone(&audio));
        every(CAMERA_POLL, move || check_camera(&settings, &audio))
    });
}

/// Calls `check` on a blocking thread, again and again. A panic of the
/// check goes to the guard.
async fn every(period: Duration, check: impl Fn() + Send + Sync + 'static) {
    let check = Arc::new(check);
    let mut ticker = time::interval(period);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        ticker.tick().await;
        let check = Arc::clone(&check);
        if let Err(error) = tokio::task::spawn_blocking(move || check()).await {
            match error.try_into_panic() {
                Ok(panic) => std::panic::resume_unwind(panic),
                // The runtime ends.
                Err(_) => return,
            }
        }
    }
}

fn check_camera(settings: &crate::camera::CameraSettingsStore, audio: &crate::audio::AudioService) {
    let Some(id) = settings.snapshot().selected_device_id else {
        settings.link.set_present(None, false);
        audio.camera.store(None);
        return;
    };
    let (present, identity) = crate::camera::presence(settings, &id);
    settings.link.set_present(Some(&id), present);
    if !present {
        settings.forget_fallback_mode(&id);
    }
    audio.camera.store(identity.map(Arc::new));
}
