//! The input loop: it brings the camera samples and the sound decisions
//! to the session actor (A4, A5).

use crate::{camera, camera_opener, device_link, session_actor, shot_decision, AppState, Command};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    sync::{mpsc, oneshot},
    time::{self, MissedTickBehavior},
};

/// The camera samples that the input loop forwarded last.
#[derive(Clone, Debug, Default)]
pub(crate) struct CameraCursor {
    /// Newest classified sample.
    classified: Option<camera::LivePosition>,
    /// Newest provisional sample seq.
    provisional: Option<u64>,
    /// Calibration version of the forwarded samples (FR-CAL-015).
    calib_version: Option<String>,
    /// The times of the forwarded samples, for the shot decider.
    forwarded: shot_decision::Forwarded,
}

/// Forwards every classified camera sample since the last call, valid or
/// rejected, in order and at its own time (A6, FR-TRK-001). Then forwards
/// the held sample as provisional, once (FR-DET-009, docs/08 §6.2). A
/// sample that is classified before a call is forwarded classified only.
pub(crate) async fn forward_camera_samples(
    store: &camera::CameraSettingsStore,
    commands: &mpsc::Sender<Command>,
    id: &str,
    target_id: &str,
    cursor: &mut CameraCursor,
) -> camera::LiveAims {
    let aims = store.live_aims_since(id, target_id, cursor.classified, cursor.provisional);
    let run = |position: Option<camera::LivePosition>| position.map(|position| position.run);
    if run(aims.latest) != run(cursor.classified) {
        // The frame numbers of the former capture run do not apply.
        cursor.provisional = None;
    }
    cursor.classified = aims.latest;
    // The session actor records a version change before the first sample
    // of the new version (FR-CAL-015).
    let first = aims.samples.first().or(aims.provisional.as_ref());
    if let (Some(first), Some(version_id)) = (first, aims.calib_version_id.as_ref()) {
        if cursor.calib_version.as_ref() != Some(version_id) {
            cursor.calib_version = Some(version_id.clone());
            let _ = commands
                .send(Command::CalibrationVersion {
                    at: first.at,
                    version_id: version_id.clone(),
                })
                .await;
        }
    }
    for sample in &aims.samples {
        let _ = commands.send(Command::CameraSample(*sample)).await;
        cursor.forwarded.classified_at = cursor.forwarded.classified_at.max(Some(sample.at));
    }
    cursor.forwarded.newest_at = cursor
        .forwarded
        .newest_at
        .max(cursor.forwarded.classified_at);
    // The held sample is newer than every classified sample. It stays in
    // its slot until the next frame, so forward each one once.
    if let Some(held) = aims.provisional {
        if cursor.provisional != Some(held.sample.seq) {
            cursor.provisional = Some(held.sample.seq);
            let _ = commands.send(Command::CameraSample(held)).await;
            cursor.forwarded.newest_at = cursor.forwarded.newest_at.max(Some(held.at));
        }
    }
    aims
}

/// The vision thread wakes the input loop for each frame, so the aim latency
/// does not depend on the phase between the frames and this tick
/// (NFR-LAT-001). Shot decisions run every `INPUT_TICK`, so the wait adds at
/// most 5 ms to the shot latency (NFR-LAT-004). The tick also forwards the
/// samples of a wake that the loop did not see. The session snapshot and the capture control run
/// every `HOUSEKEEPING_TICKS` ticks (20 ms). An idle station has only the
/// housekeeping ticks.
pub(crate) const INPUT_TICK: Duration = Duration::from_millis(5);

pub(crate) const HOUSEKEEPING_TICKS: u32 = 4;

/// Forwards the new camera samples and reports a stall as a tracking loss.
pub(crate) async fn forward_and_watch(
    state: &AppState,
    id: &str,
    target_id: &str,
    cursor: &mut CameraCursor,
    visible: &mut bool,
) {
    // The actor's aiming machine finds a tracking loss from the
    // rejected samples. This loop reports a loss only when no
    // sample arrives for `trace.gap_break_ms` (a stall).
    let aims = forward_camera_samples(
        &state.camera_settings,
        &state.commands,
        id,
        target_id,
        cursor,
    )
    .await;
    if aims.samples.iter().any(|sample| sample.aim.is_some()) {
        *visible = true;
    }
    // In a replay, the stall check runs on the data clock (FR-DATA-009).
    let now = state
        .camera_settings
        .decision_clock(cursor.forwarded.newest_at, Instant::now());
    let stalled = aims
        .last_sample_at
        .is_none_or(|at| now.saturating_duration_since(at) > aims.gap_break);
    if *visible && stalled {
        *visible = false;
        let _ = state.commands.send(Command::TrackingLost).await;
    }
}

pub(crate) async fn run_inputs(state: AppState) {
    let mut ticker = time::interval(INPUT_TICK);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut decider = shot_decision::ShotDecider::default();
    let mut camera_cursor = CameraCursor::default();
    let mut camera_session = None;
    let mut camera_visible = false;
    let mut opener = camera_opener::CameraOpener::new();
    let mut tick = 0_u32;
    // The camera that the last housekeeping tick forwards from, with the
    // session target.
    let mut forwarding: Option<(String, String)> = None;
    // The input view, camera-session flag and camera of the last housekeeping tick.
    let mut last: Option<(session_actor::InputView, bool, Option<String>)> = None;
    loop {
        // The tick goes first: many frames cannot stop the shot decisions.
        tokio::select! {
            biased;
            _ = ticker.tick() => {}
            () = state.camera_settings.tracking.samples_ready.notified() => {
                if let Some((id, target_id)) = forwarding.as_ref() {
                    forward_and_watch(
                        &state,
                        id,
                        target_id,
                        &mut camera_cursor,
                        &mut camera_visible,
                    )
                    .await;
                }
                continue;
            }
        }
        let housekeeping = tick.is_multiple_of(HOUSEKEEPING_TICKS);
        tick = tick.wrapping_add(1);
        if !housekeeping {
            if let Some((id, target_id)) = forwarding.as_ref() {
                forward_and_watch(
                    &state,
                    id,
                    target_id,
                    &mut camera_cursor,
                    &mut camera_visible,
                )
                .await;
            }
            // Shot decisions every tick, with the snapshot of the last
            // housekeeping tick (at most 15 ms old).
            if let Some((snapshot, active, selected)) = last.as_ref() {
                let forwarded = camera_cursor.forwarded;
                if !audio_step(
                    &state,
                    &mut decider,
                    snapshot,
                    (*active, selected.as_deref()),
                    forwarded,
                )
                .await
                {
                    return;
                }
            }
            continue;
        }
        // Only the session fields: a copy of the whole snapshot would grow
        // with the session and stop the actor each 20 ms (NFR-REL-002).
        let (reply, result) = oneshot::channel();
        if state
            .commands
            .send(Command::InputView(reply))
            .await
            .is_err()
        {
            break;
        }
        let Ok(snapshot) = result.await else { break };
        let selected = state.camera_settings.selected_camera();
        let active = snapshot.needs_devices(decider.is_open(), Instant::now());
        forwarding = None;
        if camera_session != snapshot.session_id {
            camera_session.clone_from(&snapshot.session_id);
            camera_cursor = CameraCursor::default();
        }
        // The session target selects the calibration that locks the
        // tracker's expected radius (docs/08 §3, §6.1).
        let tracking_target = active.then(|| snapshot.target_id.clone());
        if state.camera_settings.tracking.target_id.load().as_deref() != tracking_target.as_ref() {
            state
                .camera_settings
                .tracking
                .target_id
                .store(tracking_target.map(Arc::new));
        }
        if active {
            state.audio.want_for_session();
            if let Some(id) = selected.as_ref() {
                state.camera_settings.stop_other_session_captures(id);
                let running = state.camera_settings.is_capturing(id);
                let settings = Arc::clone(&state.camera_settings);
                let camera_id = id.clone();
                let open = move || camera::ensure_session_capture(camera_id, settings);
                if let Err(error) = opener.keep_open(id, running, open).await {
                    // The camera is lost while a session wants it
                    // (FR-CAP-008): retry every second (docs/14 §10).
                    state.camera_settings.link.lost(id, &error, None);
                }
                forward_and_watch(
                    &state,
                    id,
                    &snapshot.target_id,
                    &mut camera_cursor,
                    &mut camera_visible,
                )
                .await;
                forwarding = Some((id.clone(), snapshot.target_id.clone()));
            }
        } else {
            opener.release();
            state.audio.release_session();
            state.camera_settings.stop_session_capture();
            camera_cursor = CameraCursor::default();
            camera_visible = false;
            // No session wants the camera, so a loss is not retried.
            if state.camera_settings.link.status() == device_link::LinkStatus::Lost {
                state.camera_settings.link.idle();
            }
        }
        let forwarded = camera_cursor.forwarded;
        if !audio_step(
            &state,
            &mut decider,
            &snapshot,
            (active, selected.as_deref()),
            forwarded,
        )
        .await
        {
            return;
        }
        last = Some((snapshot, active, selected));
        // Without a camera session, a microphone capture and a decision,
        // only the housekeeping has work.
        if !active && !decider.is_open() && !state.audio.is_running() {
            ticker.reset_after(INPUT_TICK * HOUSEKEEPING_TICKS);
            tick = 0;
        }
    }
}

/// The audio part of the input loop, every tick (NFR-LAT-004): envelope
/// records, shot decisions and snippets. False when the actor stopped.
pub(crate) async fn audio_step(
    state: &AppState,
    decider: &mut shot_decision::ShotDecider,
    snapshot: &session_actor::InputView,
    (active, selected): (bool, Option<&str>),
    forwarded: shot_decision::Forwarded,
) -> bool {
    // Envelope records go to the session store (FR-DATA-003). The
    // decider keeps a copy for the envelope windows (FR-SHOT-010).
    let envelope = state.audio.take_envelope();
    decider.observe_envelope(&envelope);
    if !decider
        .poll(state, snapshot, active, selected, forwarded)
        .await
    {
        return false;
    }
    // Snippets go to the session store (FR-SHOT-009).
    for (candidate_id, rate, pcm) in state.audio.take_snippets() {
        if state
            .commands
            .send(Command::AudioSnippet {
                candidate_id,
                rate,
                pcm,
            })
            .await
            .is_err()
        {
            return false;
        }
    }
    let envelope: Vec<_> = envelope
        .into_iter()
        .map(|entry| (state.audio.instant_at(entry.at_us), entry.record))
        .collect();
    envelope.is_empty()
        || state
            .commands
            .send(Command::AudioEnvelope(envelope))
            .await
            .is_ok()
}
