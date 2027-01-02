//! The session actor (docs/14 §3 T5, A5 single writer): the only owner of
//! session state. It drives the pure `oosst_core::session` engine (lifecycle,
//! phases, shot rules, totals), the core aiming state machine (episodes),
//! the live-trace re-arm latch and the simulator, persists through the
//! history writer before publishing (NFR-REL-001) and emits `ServerEvent`s.
//!
//! Requirements: FR-SES-002/003/005/006/007/010, FR-SCO-005/006, FR-MOD-001
//! (station runtime), FR-TRK-001..004, FR-SHOT-006, FR-PAR-008, FR-CAL-011.

mod command;
mod correction;
mod derived;
mod drift;
mod episodes;
mod faces;
pub mod hole;
mod lifecycle;
mod metrics_job;
pub mod mpi;
pub mod notes;
mod outbox;
mod patch_job;
mod restore;
mod run;
mod sensors;
mod shot_metrics;
mod shots;
mod simulator;
mod sound;
mod storage;
mod swap;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_drift;
#[cfg(test)]
mod tests_flush;
#[cfg(test)]
mod tests_frames;
#[cfg(test)]
mod tests_live_metrics;
#[cfg(test)]
mod tests_meta;
#[cfg(test)]
mod tests_modes;
#[cfg(test)]
mod tests_outbox;
#[cfg(test)]
mod tests_patch;
#[cfg(test)]
mod tests_phase_end;
#[cfg(test)]
mod tests_rapid;
#[cfg(test)]
mod tests_rearm;
#[cfg(test)]
mod tests_revision;
#[cfg(test)]
mod tests_rows;
#[cfg(test)]
mod tests_runtime;
#[cfg(test)]
mod tests_sensors;
#[cfg(test)]
mod tests_sleep;
#[cfg(test)]
mod tests_sound;
#[cfg(test)]
mod tests_storage;
#[cfg(test)]
mod tests_zero;
pub mod view;
mod what_if;
pub mod wizard;
mod zero_proposal;

use crate::{camera, diagnostics, history, ServerEvent};
pub use command::{AudioMeta, Command, CommandError, LibraryJob, NewSessionSpec, StoredJob};
use episodes::EpisodeTracker;
use oosst_core::{audio::SoundVerdict, session::SessionState, settings::Settings, Target};
#[cfg(test)]
use outbox::{commit_history, light_write_allowed, periodic_write, Saved};
use outbox::{Outbox, HISTORY_WAIT_KINDS};
#[cfg(test)]
pub use run::run_actor;
pub use run::run_actor_with_history;
#[cfg(test)]
use run::run_stored_job;
pub(crate) use run::SESSION_OPEN;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::broadcast;
#[cfg(test)]
use tokio::{
    sync::{mpsc, oneshot},
    time,
};
pub use view::{InputView, ShotView, Snapshot};
pub use wizard::{SoundUse, WizardMeasured, WizardReply, WizardRequest, WizardStart};

/// Shot decisions kept in the snapshot; older ones stay counted.
const SOUND_EVENT_LIMIT: usize = 200;

/// Station-side context of the shot the engine is about to create.
struct PendingShot {
    x_mm: f64,
    y_mm: f64,
    score: oosst_core::Score,
    pos_approx: bool,
    interp: Option<view::ShotInterp>,
    zero: Option<oosst_core::AimPosition>,
    timing_approx: bool,
    episode_start_us: i64,
    episode_id: Option<u64>,
    sound_event_id: Option<u64>,
    metrics: Option<Value>,
    source: &'static str,
    fire_mode: Option<oosst_core::audio::FireMode>,
    /// The audio onset and the A/V offset of the decision (docs/09 §7).
    t_onset_us: Option<i64>,
    av_offset_us: Option<i64>,
}

/// The time span of one aiming run: a live trace or a held run
/// (FR-TRK-002). A promoted shot finds its run by its time.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RunSpan {
    pub start_us: i64,
    pub last_us: i64,
    /// The episode that the aiming machine started in this run.
    pub episode_id: Option<u64>,
}

/// The recorded samples that the actor keeps for the metrics of a
/// promoted shot: the `display.max_trace_s` maximum, 120 s.
pub(crate) const RUN_POINTS_US: i64 = 120_000_000;

pub struct Actor {
    pub(crate) recording: bool,
    pub(crate) recorded_points: Vec<history::RecordedPoint>,
    /// The camera frames that are not in `recorded_points` (A9).
    pub(crate) recorded_frames: Vec<history::RecordedFrame>,
    pub(crate) trace_settings: oosst_core::trace::TraceSettings,
    /// The clients got `trace_settings` (docs/17 §4.2).
    trace_settings_sent: bool,
    pub(crate) trace_gate: oosst_core::trace::LiveTrace,
    gap_break_us: Option<i64>,
    settings: Arc<Settings>,
    camera_state_tick: u32,
    pub(crate) accept_audio_after: Option<Instant>,
    pub(crate) snapshot: Snapshot,
    /// Live-fire A/V drift monitor of this session (FR-SHOT-014).
    drift: oosst_core::audio::drift::DriftMonitor,
    pub(crate) target: Option<Arc<Target>>,
    /// Pure session engine; `None` without a session (FR-SES-002).
    pub(crate) engine: Option<SessionState>,
    episodes: Option<EpisodeTracker>,
    /// Instant of session time 0 (creation); `None` = manual clock (tests).
    pub(crate) clock_origin: Option<Instant>,
    /// The end of the newest rapid-fire window (FR-TRK-006).
    last_rapid_until: Option<Instant>,
    /// Finds a sleep of the computer (NFR-REL-020).
    pub(crate) sleep_clock: crate::sleep_clock::SleepClock,
    /// Session clock, µs (A7). Includes pauses; the active time is the
    /// engine's.
    pub(crate) clock_us: i64,
    /// Latest aim sample time (follow-through completion, FR-TRK-004).
    last_aim_us: i64,
    pub(crate) aim_seq: u64,
    /// Camera samples received and rejected ones by reason (FR-TRK-001,
    /// A10).
    pub(crate) camera_counts: diagnostics::CameraSampleCounts,
    /// Frame time to `aim` emission of camera samples (FR-NET-005).
    pub(crate) aim_latency: crate::perf::AimLatency,
    /// The time that the actor waits for each History commit (NFR-REL-002,
    /// `history-write-timing`). Only the actor records it (A5).
    pub(crate) history_wait: crate::write_timing::WindowMax,
    /// The actor already reported the current tracking loss from rejected
    /// samples, so a stall report of the input loop does not repeat it.
    pub(crate) camera_loss_reported: bool,
    /// Time of the first rejected camera sample after the last aim point.
    pub(crate) camera_absent_since_us: Option<i64>,
    /// Frame seq of the provisional camera sample sent last (FR-DET-009).
    pub(crate) camera_provisional: Option<u64>,
    /// Frame seq of the newest sample that a client can wait for: it is
    /// confirmed, and no later `aim` message released it (FR-DET-009).
    pub(crate) camera_confirmed: Option<u64>,
    shot_seq: u64,
    state_seq: u64,
    timer_seq: u64,
    episode_seq: u64,
    sound_seq: u64,
    next_sound_event: u64,
    pub(crate) simulator_ticks: u64,
    /// Session time of the last simulator step; automatic shots planned in
    /// `(simulator_last_us, now]` fire at their planned time (FR-SIM-001).
    pub(crate) simulator_last_us: i64,
    /// Planned automatic shots the trace gate refused (A10).
    pub(crate) simulator_skipped_shots: u64,
    /// Corrections of samples already handed to the history writer, applied
    /// with the next commit (FR-CAL-014).
    pub(crate) pending_shifts: Vec<history::SampleShift>,
    pending_shot: Option<PendingShot>,
    /// The aiming runs of the session, in time order (FR-TRK-002).
    pub(crate) runs: Vec<RunSpan>,
    /// The recorded samples of the last `RUN_POINTS_US`.
    pub(crate) run_points: VecDeque<history::RecordedPoint>,
    /// Pre- and post-shot samples per shot id, kept in memory to recompute
    /// MPI-relative metrics (`shot.metrics_patch`). Shared with the patch
    /// input (`shot-work-flat` D2), so the input does not copy them.
    shot_points: BTreeMap<u32, Arc<oosst_core::trace::KeptSamples>>,
    /// A metrics patch is asked for (`patch_job`).
    patch_wanted: bool,
    /// Applied patch values that no full write stored yet. The next
    /// periodic write is then full (`shot-work-flat` D2).
    patch_unsaved: bool,
    /// The inputs of the last applied patch of each shot (`shot-work-flat`
    /// D2 step 1).
    patch_keys: BTreeMap<u32, patch_job::PatchKey>,
    /// Shots whose live metrics wait for a computation from the stored
    /// session (`live-metrics-consistency` D1).
    metrics_stale: std::collections::BTreeSet<u32>,
    /// Failed computations of live metrics from the stored session (A10).
    metrics_job_failures: u64,
    /// `signal.cue`s already sent ahead of time (docs/17 §3.5).
    announced_cues: BTreeSet<(i64, String)>,
    /// Projectile sources of the session; a target swap uses them again.
    projectile_sources: oosst_core::targets::ProjectileSources,
    /// The target faces of the session with the effective projectile, by
    /// target id (docs/12 §3.4).
    faces: BTreeMap<String, Arc<Target>>,
    last_timer_us: i64,
    /// Session ids whose stored data must be deleted (cancel, discard).
    pub(crate) pending_deletes: Vec<String>,
    /// The audio candidate of the decision being logged.
    pub(crate) pending_audio: Option<AudioMeta>,
    /// Audio sound events whose `sound` message waits for the envelope
    /// window (FR-SHOT-010): event id and the time of the decision.
    held_sounds: Vec<(u64, Instant)>,
    /// The verdicts of the user on the sounds of this session since the
    /// station start, for the shot decider (FR-SHOT-004).
    verdicts: Arc<Vec<SoundVerdict>>,
    /// Snippets to store with the next commit (FR-SHOT-009).
    pub(crate) pending_snippets: Vec<history::SnippetAttachment>,
    /// Stream records to store with the next commit (FR-DATA-003).
    pub(crate) pending_streams: history::StreamRecords,
    /// The `sys.perf.v1` drop counter of the session.
    pub(crate) perf_drops: storage::PerfDrops,
    /// The calibration version of the camera samples (FR-CAL-015), the
    /// time of its event and the events to store with the next commit.
    calibration_version: Option<String>,
    calibration_event_us: Option<i64>,
    pending_calibration_events: Vec<history::calibration::CalibrationEvent>,
    /// The calibration wizard of the session (FR-CAL-007).
    wizard: Option<wizard::WizardRun>,
    /// The wizard ran in this session, so its shots give no zero proposal
    /// (FR-CAL-018).
    wizard_used: bool,
    /// The simulated devices in simulator mode (docs/19 §4.5).
    simulator: Option<Arc<crate::sim::SimDevices>>,
    /// The external sensors (FR-SEN-001); `None` in unit tests.
    sensors: Option<Arc<crate::sensors::Sensors>>,
    sensor_state: sensors::SensorState,
    /// The newest camera frame time that reached the actor. In a replay,
    /// the session clock follows it (FR-DATA-009).
    newest_camera_at: Option<Instant>,
    /// Set while the scale-lock step runs (FR-CAL-004).
    measure_radius: Option<Arc<std::sync::atomic::AtomicBool>>,
    /// The queue of the hole detection (FR-CAL-013).
    hole_shots: Option<tokio::sync::mpsc::Sender<hole::HoleShot>>,
    /// The camera settings (FR-MOD-008); `None` in unit tests.
    camera: Option<Arc<camera::CameraSettingsStore>>,
    /// Calibration profiles (equipment, target) to create with the next
    /// commit: the profile of a target-swap break (FR-MOD-008).
    pending_profiles: Vec<(String, String)>,
    /// The raw detection of the camera sample being recorded, and the raw
    /// frame of the camera samples of the session (FR-DATA-007).
    pub(crate) raw_pixels: Option<history::RawPixels>,
    pub(crate) raw_frame: Option<history::RawFrame>,
    /// Snippets whose sound event is not logged yet (bounded).
    pub(crate) unmatched_snippets: VecDeque<(u64, u32, Arc<Vec<i16>>, Instant)>,
    /// Stored snippets of rejected candidates in this session (cap 300).
    pub(crate) rejected_snippets: u32,
    /// Session state changed since the last commit.
    dirty: bool,
    /// Session state changed since the last `state` message.
    publish_pending: bool,
    /// Totals and actions need recomputing.
    derived_stale: bool,
    events: broadcast::Sender<ServerEvent>,
}

impl Actor {
    pub fn new(events: broadcast::Sender<ServerEvent>) -> Self {
        Self {
            recording: false,
            drift: Default::default(),
            recorded_points: Vec::new(),
            recorded_frames: Vec::new(),
            trace_settings: oosst_core::trace::TraceSettings::default(),
            trace_settings_sent: false,
            trace_gate: oosst_core::trace::LiveTrace::default(),
            gap_break_us: None,
            settings: Arc::new(Settings::default()),
            camera_state_tick: 0,
            accept_audio_after: None,
            snapshot: Snapshot::default(),
            target: None,
            engine: None,
            episodes: None,
            clock_origin: None,
            last_rapid_until: None,
            sleep_clock: crate::sleep_clock::SleepClock::default(),
            clock_us: 0,
            last_aim_us: 0,
            aim_seq: 0,
            camera_counts: diagnostics::CameraSampleCounts::default(),
            aim_latency: crate::perf::AimLatency::default(),
            history_wait: crate::write_timing::WindowMax::default(),
            camera_loss_reported: false,
            camera_absent_since_us: None,
            camera_provisional: None,
            camera_confirmed: None,
            shot_seq: 0,
            state_seq: 0,
            timer_seq: 0,
            episode_seq: 0,
            sound_seq: 0,
            next_sound_event: 0,
            simulator_ticks: 0,
            simulator_last_us: 0,
            simulator_skipped_shots: 0,
            pending_shifts: Vec::new(),
            pending_shot: None,
            runs: Vec::new(),
            run_points: VecDeque::new(),
            shot_points: BTreeMap::new(),
            patch_wanted: false,
            patch_unsaved: false,
            patch_keys: BTreeMap::new(),
            metrics_stale: std::collections::BTreeSet::new(),
            metrics_job_failures: 0,
            announced_cues: BTreeSet::new(),
            projectile_sources: oosst_core::targets::ProjectileSources::default(),
            faces: BTreeMap::new(),
            last_timer_us: i64::MIN,
            pending_deletes: Vec::new(),
            pending_audio: None,
            held_sounds: Vec::new(),
            verdicts: Arc::default(),
            pending_snippets: Vec::new(),
            pending_streams: history::StreamRecords::default(),
            perf_drops: storage::PerfDrops::default(),
            calibration_version: None,
            calibration_event_us: None,
            pending_calibration_events: Vec::new(),
            wizard: None,
            wizard_used: false,
            simulator: None,
            sensors: None,
            sensor_state: sensors::SensorState::default(),
            newest_camera_at: None,
            measure_radius: None,
            hole_shots: None,
            camera: None,
            pending_profiles: Vec::new(),
            raw_pixels: None,
            raw_frame: None,
            unmatched_snippets: VecDeque::new(),
            rejected_snippets: 0,
            dirty: false,
            publish_pending: false,
            derived_stale: true,
            events,
        }
    }

    fn diagnostics(
        &self,
        events_broadcast: u64,
        internal_lagged_events: u64,
    ) -> diagnostics::ActorDiagnostics {
        diagnostics::ActorDiagnostics {
            session_id: self.snapshot.session_id.clone(),
            status: self.snapshot.status.clone(),
            input_mode: self.snapshot.input_mode.clone(),
            elapsed_us: self.snapshot.elapsed_us,
            shots: self.snapshot.shots.len(),
            trace_points_pending: self.recorded_points.len(),
            recording: self.recording,
            aim_events: self.aim_seq,
            camera_samples: self.camera_counts.samples,
            camera_rejected: self.camera_counts.rejected.clone(),
            shot_events: self.shot_seq,
            state_events: self.state_seq,
            events_broadcast,
            internal_lagged_events,
            aim_latency_ms: self.aim_latency.percentiles(Instant::now()),
            aim_latency_stages_ms: self.aim_latency.stages(Instant::now()),
            metrics_job_failures: self.metrics_job_failures,
            history_wait_us: self
                .history_wait
                .report(Instant::now(), &HISTORY_WAIT_KINDS),
            history_outbox: diagnostics::OutboxDiagnostics::default(),
        }
    }

    /// Session time of an instant (µs since creation, A7).
    pub(crate) fn session_time(&self, at: Instant) -> Option<i64> {
        let origin = self.clock_origin?;
        Some(
            at.checked_duration_since(origin)
                .unwrap_or_default()
                .as_micros() as i64,
        )
    }

    /// Uses the value of `trace.outside_hold_ms`, also in the running
    /// session, and tells it to the clients (FR-TRK-002, docs/17 §4.2).
    fn use_trace_hold(&mut self, outside_hold_ms: u32) {
        let settings = oosst_core::trace::TraceSettings { outside_hold_ms };
        let equal = self.trace_settings.outside_hold_ms == outside_hold_ms;
        if equal && self.trace_settings_sent {
            return;
        }
        self.refresh_clock();
        self.trace_gate.advance(self.clock_us);
        if let Err(error) = self.trace_gate.set_settings(settings) {
            // The settings document has only valid values.
            tracing::error!(%error, "trace.outside_hold_ms refused");
            return;
        }
        self.trace_settings = settings;
        self.trace_settings_sent = true;
        self.emit("trace_settings", "state", self.clock_us, json!(settings));
    }

    /// Advances the session clock and the engine to now.
    pub(crate) fn refresh_clock(&mut self) {
        if let Some(slept) = self.sleep_clock.slept() {
            self.pause_after_sleep(slept);
        }
        if let Some(origin) = self.clock_origin {
            // In a replay, the session clock follows the data, so a slow
            // pipeline does not time out an episode (FR-DATA-009).
            let now = self
                .simulator
                .as_ref()
                .map_or_else(Instant::now, |simulator| {
                    simulator.replay_clock(self.newest_camera_at, Instant::now())
                });
            self.clock_us = self
                .clock_us
                .max(now.saturating_duration_since(origin).as_micros() as i64);
        }
        self.tick_engine();
    }

    /// Test hook: a manual session clock set to `t_us` (never backwards).
    #[cfg(test)]
    pub(crate) fn set_manual_clock(&mut self, t_us: i64) {
        self.clock_origin = None;
        self.clock_us = self.clock_us.max(t_us);
        self.tick_engine();
    }

    pub(crate) fn emit(&mut self, kind: &'static str, ch: &'static str, t_us: i64, data: Value) {
        self.send_event(kind, ch, t_us, data, None, None);
    }

    /// Sends one event: `data`, or the JSON `text` of a `state` message
    /// with its `session_id` (FR-NET-011, design D2).
    fn send_event(
        &mut self,
        kind: &'static str,
        ch: &'static str,
        t_us: i64,
        data: Value,
        text: Option<Arc<str>>,
        session_id: Option<Value>,
    ) {
        let seq = match ch {
            "shot" => {
                self.shot_seq += 1;
                self.shot_seq
            }
            "timer" => {
                self.timer_seq += 1;
                self.timer_seq
            }
            "episode" => {
                self.episode_seq += 1;
                self.episode_seq
            }
            "sound" => {
                self.sound_seq += 1;
                self.sound_seq
            }
            _ => {
                self.state_seq += 1;
                self.state_seq
            }
        };
        let _ = self.events.send(ServerEvent {
            kind,
            ch,
            seq,
            t_us,
            data,
            audience: crate::access::Class::Public,
            text,
            frame: None,
            session_id,
        });
    }

    /// Sends one `shot.*` message (FR-NET-010). It increments
    /// `shots_revision` first; `data` gets the snapshot and the new
    /// revision. Each change of `snapshot.shots` goes through this method.
    pub(crate) fn emit_shot(
        &mut self,
        kind: &'static str,
        t_us: i64,
        data: impl FnOnce(&Snapshot, u64) -> Value,
    ) {
        self.snapshot.shots_revision += 1;
        let value = data(&self.snapshot, self.snapshot.shots_revision);
        self.emit(kind, "shot", t_us, value);
    }

    /// Sends `shot.created` or `shot.updated` for the shot at `index`.
    /// The callers give the index of a shot that they have just inserted or
    /// found in `snapshot.shots` (a proven invariant for the indexing).
    pub(crate) fn emit_shot_record(&mut self, kind: &'static str, t_us: i64, index: usize) {
        let created = kind == "shot.created";
        let more_shots_until_us = self
            .trace_gate
            .more_shots_until_us()
            .filter(|_| created && self.trace_gate.shot_t_us() == Some(t_us));
        self.emit_shot(kind, t_us, |snapshot, shots_revision| {
            json!(view::ShotEvent {
                shot: &snapshot.shots[index],
                shots_revision,
                index: created.then_some(index as u32),
                more_shots_until_us,
            })
        });
    }

    /// Marks the session state as changed: commit, then publish.
    pub(crate) fn mark_changed(&mut self) {
        self.dirty = true;
        self.publish_pending = true;
        self.derived_stale = true;
    }

    /// True when a periodic save has something to write: the session is not
    /// ended, or rows wait for the writer. The actor does not write an ended
    /// or recovered session again when it did not change, so the stored
    /// session stays equal to a file exported from it (FR-DATA-005).
    fn periodic_save_due(&self) -> bool {
        !matches!(self.snapshot.status.as_str(), "ended" | "recovered")
            || !self.recorded_points.is_empty()
            || !self.recorded_frames.is_empty()
            || !self.pending_shifts.is_empty()
            || !self.pending_deletes.is_empty()
            || !self.pending_snippets.is_empty()
            || !self.pending_streams.audio_env.is_empty()
            || !self.pending_streams.perf.is_empty()
            || !self.pending_streams.sensors.is_empty()
            || !self.pending_calibration_events.is_empty()
            || !self.pending_profiles.is_empty()
            || self.patch_unsaved
    }

    pub(crate) fn publish_state(&mut self) {
        self.publish_pending = false;
        self.sync_snapshot();
        // FR-NET-010, FR-NET-011: the last shots, episodes and sound events,
        // written once as JSON text.
        let text = self.snapshot.wire_json();
        let session_id = Value::from(self.snapshot.session_id.clone());
        self.send_event(
            "state",
            "state",
            self.clock_us,
            Value::Null,
            Some(text),
            Some(session_id),
        );
    }

    /// The full snapshot for `GET /api/v1/session` and the other readers
    /// of `Command::Snapshot`: all shots, `shots_offset` 0 (FR-NET-010).
    pub(crate) fn rest_snapshot(&mut self) -> Snapshot {
        self.sync_for_read();
        self.snapshot.clone()
    }

    /// The session fields of the input loop, as [`rest_snapshot`] gives
    /// them, without a copy of the shots (NFR-REL-002).
    ///
    /// [`rest_snapshot`]: Self::rest_snapshot
    pub(crate) fn input_view(&mut self) -> InputView {
        self.sync_for_read();
        if let Some(until) = self.rapid_until() {
            self.last_rapid_until = Some(until);
        }
        InputView {
            closed: self.closed_phase(),
            preview_from: self.preview_from(),
            rapid_until: self.last_rapid_until,
            verdicts: Arc::clone(&self.verdicts),
            ..InputView::from(&self.snapshot)
        }
    }

    /// The start of the current preview as an instant (A7).
    fn preview_from(&self) -> Option<Instant> {
        let since_us = self.engine.as_ref()?.preview_since()?;
        Some(self.clock_origin? + Duration::from_micros(u64::try_from(since_us).ok()?))
    }

    /// The end of the open rapid-fire window as an instant (A7).
    fn rapid_until(&self) -> Option<Instant> {
        let window = self.rapid_window(self.snapshot.now_us)?;
        Some(self.clock_origin? + Duration::from_micros(u64::try_from(window.end_us).ok()?))
    }

    /// The newest closed phase that accepted shots, with instants (A7).
    fn closed_phase(&self) -> Option<view::ClosedPhase> {
        let origin = self.clock_origin?;
        let (from_us, until_us, target_id) = self.engine.as_ref()?.last_closed_phase()?;
        let at = |us: i64| origin + Duration::from_micros(u64::try_from(us).unwrap_or(0));
        Some(view::ClosedPhase {
            from: at(from_us),
            until: at(until_us),
            target_id: target_id.to_owned(),
        })
    }

    /// Brings the snapshot up to date for a reader: the clock views always,
    /// the derived views only after a change.
    fn sync_for_read(&mut self) {
        self.refresh_clock();
        if self.derived_stale {
            self.sync_snapshot();
        } else {
            self.sync_clock_views();
        }
    }
}
