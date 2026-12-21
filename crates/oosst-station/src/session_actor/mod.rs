//! The session actor (docs/14 §3 T5, A5 single writer): the only owner of
//! session state. It drives the pure `oosst_core::session` engine (lifecycle,
//! phases, shot rules, totals), the core aiming state machine (episodes),
//! the live-trace re-arm latch and the simulator, persists through the
//! history writer before publishing (NFR-REL-001) and emits `ServerEvent`s.
//!
//! Requirements: FR-SES-002/003/005/006/007/010, FR-SCO-005/006, FR-MOD-001
//! (station runtime), FR-TRK-001..004, FR-SHOT-006, FR-PAR-008, FR-CAL-011.

mod episodes;
mod lifecycle;
mod metrics_job;
pub mod mpi;
pub mod notes;
mod patch_job;
mod shots;
mod simulator;
mod sound;
mod storage;
mod swap;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_fixture;
#[cfg(test)]
mod tests_flush;
#[cfg(test)]
mod tests_live_metrics;
#[cfg(test)]
mod tests_meta;
#[cfg(test)]
mod tests_modes;
#[cfg(test)]
mod tests_patch;
#[cfg(test)]
mod tests_rearm;
#[cfg(test)]
mod tests_revision;
#[cfg(test)]
mod tests_rows;
#[cfg(test)]
mod tests_runtime;
#[cfg(test)]
mod tests_sound;
#[cfg(test)]
mod tests_storage;
pub mod view;
mod what_if;
pub mod wizard;

use crate::{camera, diagnostics, history, ServerEvent};
use episodes::EpisodeTracker;
use oosst_core::{session::SessionState, settings::Settings, Target};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    sync::{broadcast, mpsc, oneshot},
    time::{self, MissedTickBehavior},
};
pub use view::{InputView, ShotView, Snapshot};
pub use wizard::{WizardReply, WizardRequest, WizardStart};

/// A refused session command with its docs/17 §3.7 rejection code. The
/// WebSocket `ack` sends the code; the REST API sends the message.
#[derive(Clone, Debug, PartialEq)]
pub struct CommandError {
    /// `unknown_command`, `invalid_args`, `invalid_state`, `not_found`,
    /// `storage_error`, `unavailable`, `internal_error`, `not_allowed`
    /// (the role, FR-NET-003) or `not_supported_in_hub_mode` (FR-HUB-001).
    pub code: &'static str,
    pub message: String,
    /// The refused argument, for `details.field` of a REST error
    /// (FR-SES-008). `None` when the error has no single argument.
    pub field: Option<&'static str>,
}

impl CommandError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            field: None,
        }
    }

    /// A metadata field that the core validator refused (FR-SES-008).
    pub fn meta(error: oosst_core::session::MetaError) -> Self {
        Self {
            field: Some(error.field),
            ..Self::args(error.message)
        }
    }

    /// The command does not agree with the session state.
    pub fn state(message: impl Into<String>) -> Self {
        Self::new("invalid_state", message)
    }

    /// An argument of the command is missing or not valid.
    pub fn args(message: impl Into<String>) -> Self {
        Self::new("invalid_args", message)
    }
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// Time before the flush deadline at which the actor commits trace
/// samples (one 33 ms tick plus the write; NFR-REL-001).
const FLUSH_MARGIN: Duration = Duration::from_millis(150);

/// Shot decisions kept in the snapshot; older ones stay counted.
const SOUND_EVENT_LIMIT: usize = 200;

/// Session parameters of `session.new` (docs/17 §3.7, FR-SES-001). The
/// REST handler checks the shooter and equipment ids against the library.
#[derive(Clone, Debug, Default)]
pub struct NewSessionSpec {
    pub title: String,
    pub target_id: String,
    pub input_mode: String,
    /// Preset id; `None` uses `session.default_preset` (free training).
    pub preset_id: Option<String>,
    /// The validated document of a custom preset (FR-MOD-005). `None`
    /// takes the built-in preset `preset_id`.
    pub preset: Option<Box<oosst_core::session::Preset>>,
    /// Projectile diameter override of the session, mm (FR-SCO-006).
    pub projectile_mm: Option<f64>,
    pub shooter_id: Option<String>,
    /// The shooter name at the session start, for the results board of
    /// the hub (FR-HUB-006). The REST handler reads it from the library.
    pub shooter_name: Option<String>,
    pub equipment_id: Option<String>,
    /// Projectile override of the equipment profile, mm (FR-SCO-006).
    pub equipment_projectile_mm: Option<f64>,
    /// Discipline id of `data/disciplines.json`.
    pub discipline_id: Option<String>,
    /// Session metadata (FR-SES-008). The caller validates it with the
    /// core validator.
    pub notes: String,
    pub tags: Vec<String>,
    pub conditions: BTreeMap<String, String>,
}

pub enum Command {
    /// Explicit `trace.gap_break_ms` (µs) for live traces; `None` = auto.
    GapBreak(Option<i64>),
    /// Effective app settings; new sessions resolve their rules from them.
    AppSettings(Arc<Settings>),
    TraceSettings {
        settings: oosst_core::trace::TraceSettings,
        reply: oneshot::Sender<Result<(), String>>,
    },
    /// The input loop saw no camera sample for `trace.gap_break_ms`.
    TrackingLost,
    /// One camera frame's tracker sample, valid or rejected (FR-TRK-001).
    CameraSample(camera::CameraSample),
    /// The camera samples from the frame at `at` use this calibration
    /// version (FR-CAL-015).
    CalibrationVersion {
        at: Instant,
        version_id: String,
    },
    AudioShot {
        at: Instant,
        aim: Result<camera::TriggerAim, String>,
        /// The audio candidate (stored with the sound event, docs/16).
        meta: Option<AudioMeta>,
        reply: oneshot::Sender<Result<(), String>>,
    },
    /// An audio candidate that a gate rejected (docs/09 §5.3): logged as a
    /// session sound event (A10) and stored.
    AudioRejected {
        at: Instant,
        meta: AudioMeta,
        reason: String,
        message: String,
    },
    /// The envelope window of an audio decision (FR-SHOT-010). The
    /// decider sends it when the window after the onset is complete.
    SoundEnvelope {
        candidate_id: u64,
        values: Vec<Option<u16>>,
    },
    /// The audio onset of a sound candidate. The tap-test step of the
    /// wizard takes it as a tap (FR-CAL-006). The reply is true when the
    /// sound is a tap: it is then not a shot candidate.
    WizardTap {
        onset_at: Instant,
        reply: oneshot::Sender<bool>,
    },
    /// A finished audio snippet (docs/09 §8, FR-SHOT-009).
    AudioSnippet {
        candidate_id: u64,
        rate: u32,
        pcm: Arc<Vec<i16>>,
    },
    /// `audio.env.v1` records with the instant of their first sample
    /// (FR-DATA-003).
    AudioEnvelope(Vec<(Instant, oosst_core::stream::AudioEnvRecord)>),
    /// One `sys.perf.v1` record of the `perf` task (FR-DATA-003). `drop`
    /// is not set: the actor counts drops from `drops_total`, the
    /// cumulative camera drop counter.
    Perf {
        at: Instant,
        record: oosst_core::stream::SysPerfRecord,
        drops_total: Option<u64>,
    },
    Snapshot(oneshot::Sender<Snapshot>),
    /// The session fields of the input loop (NFR-REL-002), without a copy
    /// of the shots.
    InputView(oneshot::Sender<InputView>),
    /// Stop the actor (Ctrl-C or the tray Quit, NFR-INST-002): commit the
    /// open session data, close the history library, reply and exit.
    Shutdown(oneshot::Sender<Result<(), String>>),
    Diagnostics(oneshot::Sender<diagnostics::ActorDiagnostics>),
    /// A what-if replay of the recorded audio events with `settings`
    /// (FR-SHOT-012). The session and the settings do not change.
    WhatIf {
        settings: Arc<Settings>,
        fingerprints:
            std::collections::BTreeMap<oosst_core::audio::FireKind, oosst_core::audio::Fingerprint>,
        /// The fire mode of a live shot (FR-SHOT-015).
        live_fire_mode: oosst_core::audio::FireMode,
        reply: oneshot::Sender<Value>,
    },
    /// Instant of session time 0, so the simulator can map its ground truth
    /// to session time (FR-SIM-002). `None` without a running clock.
    ClockOrigin(oneshot::Sender<Option<Instant>>),
    /// The simulated devices: a new session moves the script origin of the
    /// scenario to its session time 0 (docs/19 §4.5).
    Simulator(Arc<crate::sim::SimDevices>),
    /// The flag that makes the tracker measure the radius during the
    /// scale-lock step of the wizard (FR-CAL-004).
    MeasureRadius(Arc<std::sync::atomic::AtomicBool>),
    /// The camera settings: a target-swap break reads whether the selected
    /// camera has a scale for the new target (FR-MOD-008).
    CameraSettings(Arc<camera::CameraSettingsStore>),
    NewSession {
        spec: NewSessionSpec,
        reply: oneshot::Sender<Result<(), String>>,
    },
    /// A session command by its docs/17 §3.7 name with JSON args.
    Action {
        name: String,
        args: Value,
        reply: oneshot::Sender<Result<(), CommandError>>,
    },
    CameraShot {
        x_mm: f64,
        y_mm: f64,
        reply: oneshot::Sender<Result<(), String>>,
    },
    /// Move the last shot to (x, y) and apply the zero change to `scope`
    /// (FR-CAL-011, FR-CAL-014).
    CorrectShot {
        x_mm: f64,
        y_mm: f64,
        scope: oosst_core::correction::CorrectionScope,
        reply: oneshot::Sender<Result<oosst_core::correction::CorrectionPlan, String>>,
    },
    /// A History job on session `id`. When the actor holds `id` as an
    /// ended or recovered session, it runs the job and reloads the stored
    /// session, so its next save keeps the result (A5). Otherwise it replies
    /// `None` and the caller runs the job on the history writer.
    StoredJob {
        id: String,
        job: StoredJob,
        reply: oneshot::Sender<Option<Result<Value, String>>>,
    },
    /// A job on the whole library (FR-SET-009). The actor runs it, then
    /// closes the ended session that it holds, so its next save cannot
    /// write that session again. The reply is `None` when the actor has no
    /// history writer: the caller then runs the job on the writer.
    LibraryJob {
        job: LibraryJob,
        reply: oneshot::Sender<Option<Result<Value, String>>>,
    },
    /// An annotation change (FR-COACH-005). `session_id: None` is the
    /// session that the actor holds (the `annotation.*` commands). The
    /// reply is `None` when the actor does not hold `session_id`: the
    /// caller then runs the change on the history writer.
    Annotation {
        session_id: Option<String>,
        change: history::annotations::AnnotationChange,
        reply: oneshot::Sender<Option<Result<Value, CommandError>>>,
    },
    /// Manual zero change (FR-CAL-012) from `zero_old` to `zero_new`,
    /// applied through the correction path (`crate::zero`).
    ChangeZero {
        zero_old: oosst_core::AimPosition,
        zero_new: oosst_core::AimPosition,
        scope: oosst_core::correction::CorrectionScope,
        reply: oneshot::Sender<Result<oosst_core::correction::CorrectionPlan, String>>,
    },
    /// MPI zero of the selected shots from `zero_old` (FR-COACH-008,
    /// FR-CAL-010), applied through the path of `ChangeZero`.
    MpiZero {
        selection: mpi::MpiSelection,
        zero_old: oosst_core::AimPosition,
        scope: oosst_core::correction::CorrectionScope,
        reply: oneshot::Sender<Result<mpi::MpiZero, CommandError>>,
    },
    /// A calibration wizard request (FR-CAL-007).
    Wizard {
        request: WizardRequest,
        reply: oneshot::Sender<Result<WizardReply, String>>,
    },
}

/// A job on the whole library (FR-SET-009, docs/16 §8).
#[derive(Clone, Debug)]
pub enum LibraryJob {
    /// Delete every stored session after a safety backup.
    DeleteSessions(std::path::PathBuf),
    /// Restore the backup `name` after a safety backup.
    Restore {
        library: std::path::PathBuf,
        name: String,
    },
}

impl LibraryJob {
    /// Runs the job on the history writer.
    pub async fn run(self, writer: &history::HistoryWriter) -> Result<Value, String> {
        match self {
            LibraryJob::DeleteSessions(library) => writer.delete_sessions(library).await,
            LibraryJob::Restore { library, name } => writer.restore_backup(library, name).await,
        }
    }
}

/// A History job on a stored session (FR-CAL-011, FR-CAL-014,
/// FR-DATA-007, FR-REP-008). The history writer runs it.
#[derive(Clone, Debug)]
pub enum StoredJob {
    Correct(history::correction::ShotCorrection),
    Recompute {
        control_ms: u32,
    },
    Recalibrate(history::recalibration::Recalibration),
    /// Exclude or include a shot (FR-SES-005).
    ExcludeShot(history::exclusion::ShotExclusion),
    /// `POST /api/v1/sessions/{id}/shot-delay` (FR-PAR-014).
    ShotDelay {
        delay_us: i64,
        fire_kind: Option<oosst_core::audio::FireKind>,
    },
    /// Change the kind of a shot (FR-SES-011).
    SetKind(history::kind::ShotKindChange),
    /// Delete from History with an undo window (FR-REP-008).
    Delete {
        window: Duration,
    },
    /// Change the title, notes, tags and conditions (FR-SES-008). The
    /// actor runs it on each session that it holds, also an active one.
    Meta(oosst_core::session::SessionMetaPatch),
    /// Import a `.oosst` file of this session (FR-DATA-005). When the actor
    /// holds the ended session, it reloads the stored session after the
    /// import, so its next save cannot write the old content again (A5).
    /// The actor refuses to replace the session that it runs.
    Import {
        path: std::path::PathBuf,
        on_conflict: history::archive::OnConflict,
    },
}

impl StoredJob {
    /// Runs the job on the history writer.
    pub async fn run(self, writer: &history::HistoryWriter, id: String) -> Result<Value, String> {
        match self {
            Self::Correct(correction) => writer.correct_shot(id, correction).await,
            Self::Recompute { control_ms } => writer.recompute(id, control_ms).await,
            Self::Recalibrate(request) => writer.recalibrate(id, request).await,
            Self::ExcludeShot(request) => writer.exclude_shot(id, request).await,
            Self::ShotDelay {
                delay_us,
                fire_kind,
            } => writer.shot_delay(id, delay_us, fire_kind).await,
            Self::SetKind(request) => writer.set_kind(id, request).await,
            Self::Delete { window } => writer.delete_from_history(id, window).await,
            Self::Meta(patch) => writer.update_meta(id, patch).await,
            Self::Import { path, on_conflict } => {
                writer.import_session(path, id, on_conflict).await
            }
        }
    }
}

/// The audio candidate behind a decision (docs/16 `sound_event`).
#[derive(Clone, Debug)]
pub struct AudioMeta {
    pub candidate_id: u64,
    pub onset_at: Instant,
    pub features: Value,
    pub similarity: Option<f64>,
    /// The live or dry label and its similarities (FR-SHOT-015).
    pub label: Option<oosst_core::audio::Label>,
    /// The fire mode of the candidate: `dry` for a dry label, else the
    /// fire mode of the equipment profile (FR-SHOT-015).
    pub fire_mode: Option<oosst_core::audio::FireMode>,
    /// The inputs of the gate evaluation (FR-SHOT-012).
    pub gate_input: Option<oosst_core::audio::RecordedGateInput>,
    /// The result of the gates for `gate_input`, before a later rejection
    /// by the decider or the session actor. `None` is accepted.
    pub gate_reason: Option<oosst_core::audio::RejectReason>,
    /// The aim at the shot time, when the camera has samples (docs/09 §7).
    /// A gate-rejected event keeps it, so Promote can score the event.
    pub aim: Option<camera::TriggerAim>,
}

/// Station-side context of the shot the engine is about to create.
struct PendingShot {
    x_mm: f64,
    y_mm: f64,
    score: oosst_core::Score,
    pos_approx: bool,
    interp: Option<view::ShotInterp>,
    timing_approx: bool,
    episode_start_us: i64,
    episode_id: Option<u64>,
    sound_event_id: Option<u64>,
    metrics: Option<Value>,
    source: &'static str,
    fire_mode: Option<oosst_core::audio::FireMode>,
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
    pub(crate) trace_settings: oosst_core::trace::TraceSettings,
    pub(crate) trace_gate: oosst_core::trace::LiveTrace,
    gap_break_us: Option<i64>,
    settings: Arc<Settings>,
    camera_state_tick: u32,
    pub(crate) accept_audio_after: Option<Instant>,
    pub(crate) snapshot: Snapshot,
    pub(crate) target: Option<Arc<Target>>,
    /// Pure session engine; `None` without a session (FR-SES-002).
    pub(crate) engine: Option<SessionState>,
    episodes: Option<EpisodeTracker>,
    /// Instant of session time 0 (creation); `None` = manual clock (tests).
    pub(crate) clock_origin: Option<Instant>,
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
    /// Frame seq of the provisional camera sample sent last (FR-DET-009).
    pub(crate) camera_provisional: Option<u64>,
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
    last_timer_us: i64,
    /// Session ids whose stored data must be deleted (cancel, discard).
    pub(crate) pending_deletes: Vec<String>,
    /// The audio candidate of the decision being logged.
    pub(crate) pending_audio: Option<AudioMeta>,
    /// Audio sound events whose `sound` message waits for the envelope
    /// window (FR-SHOT-010): event id and the time of the decision.
    held_sounds: Vec<(u64, Instant)>,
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
    /// The simulated devices in simulator mode (docs/19 §4.5).
    simulator: Option<Arc<crate::sim::SimDevices>>,
    /// The newest camera frame time that reached the actor. In a replay,
    /// the session clock follows it (FR-DATA-009).
    newest_camera_at: Option<Instant>,
    /// Set while the scale-lock step runs (FR-CAL-004).
    measure_radius: Option<Arc<std::sync::atomic::AtomicBool>>,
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
            recorded_points: Vec::new(),
            trace_settings: oosst_core::trace::TraceSettings::default(),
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
            clock_us: 0,
            last_aim_us: 0,
            aim_seq: 0,
            camera_counts: diagnostics::CameraSampleCounts::default(),
            aim_latency: crate::perf::AimLatency::default(),
            history_wait: crate::write_timing::WindowMax::default(),
            camera_loss_reported: false,
            camera_provisional: None,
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
            last_timer_us: i64::MIN,
            pending_deletes: Vec::new(),
            pending_audio: None,
            held_sounds: Vec::new(),
            pending_snippets: Vec::new(),
            pending_streams: history::StreamRecords::default(),
            perf_drops: storage::PerfDrops::default(),
            calibration_version: None,
            calibration_event_us: None,
            pending_calibration_events: Vec::new(),
            wizard: None,
            simulator: None,
            newest_camera_at: None,
            measure_radius: None,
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

    /// Advances the session clock and the engine to now.
    pub(crate) fn refresh_clock(&mut self) {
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
        self.emit_shot(kind, t_us, |snapshot, shots_revision| {
            json!(view::ShotEvent {
                shot: &snapshot.shots[index],
                shots_revision,
                index: created.then_some(index as u32),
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
            || !self.pending_shifts.is_empty()
            || !self.pending_deletes.is_empty()
            || !self.pending_snippets.is_empty()
            || !self.pending_streams.audio_env.is_empty()
            || !self.pending_streams.perf.is_empty()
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
        InputView::from(&self.snapshot)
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

#[cfg(test)]
pub async fn run_actor(commands: mpsc::Receiver<Command>, events: broadcast::Sender<ServerEvent>) {
    run_actor_with_history(commands, events, None).await;
}

/// What the last successful commit wrote, for rollback on a failed write.
/// The state of the last full write: the rollback state after a failed
/// write (NFR-REL-001). The snapshot is the one that the writer stored
/// (`actor-flush-load` design D3).
#[derive(Default)]
struct Saved {
    snapshot: Arc<Snapshot>,
    engine: Option<SessionState>,
    /// Light periodic writes since the last full write (design D2).
    light_writes: u32,
}

/// A periodic write without a state change is light, except each
/// `FULL_WRITE_EVERY`-th one, which is full. A recovered snapshot is then
/// at most `FULL_WRITE_EVERY` × `storage.stream_flush_ms` old (FR-DATA-002,
/// docs/16 §5).
const FULL_WRITE_EVERY: u32 = 10;

/// The kinds of [`Actor::history_wait`]: a full write and a light write.
const HISTORY_WAIT_KINDS: [&str; 2] = ["full", "light"];

/// Sends `request` to the History writer and records the time that the
/// actor waits for the commit (NFR-REL-002, `history-write-timing`).
async fn timed_commit(
    wait: &crate::write_timing::WindowMax,
    writer: &history::HistoryWriter,
    request: history::SaveRequest,
) -> Result<(), String> {
    let kind = u8::from(request.light.is_some());
    let started = Instant::now();
    let result = writer.commit(request).await;
    let now = Instant::now();
    wait.record(now, now.saturating_duration_since(started), kind);
    result
}

async fn commit_history(
    actor: &mut Actor,
    writer: Option<&history::HistoryWriter>,
    saved: &mut Saved,
) -> Result<(), String> {
    let Some(writer) = writer else {
        actor.dirty = false;
        actor.patch_unsaved = false;
        actor.pending_deletes.clear();
        actor.pending_profiles.clear();
        return Ok(());
    };
    swap::create_profiles(actor, writer).await;
    for id in std::mem::take(&mut actor.pending_deletes) {
        // Cancel and committed discard delete what was saved (docs/12 §2).
        if let Err(error) = writer.delete(id.clone()).await {
            tracing::warn!(%id, %error, "session delete failed");
            actor.pending_deletes.push(id);
        }
    }
    actor.sync_snapshot();
    let points = std::mem::take(&mut actor.recorded_points);
    let shifts = std::mem::take(&mut actor.pending_shifts);
    let snippets = std::mem::take(&mut actor.pending_snippets);
    let calibration_events = std::mem::take(&mut actor.pending_calibration_events);
    let streams = std::mem::take(&mut actor.pending_streams);
    // One copy for the writer and the rollback state (design D3).
    let snapshot = Arc::new(actor.snapshot.clone());
    let request = history::SaveRequest {
        snapshot: Arc::clone(&snapshot),
        points: points.clone(),
        shifts: shifts.clone(),
        extra: actor.storage_extra(),
        snippets: snippets.clone(),
        calibration_events: calibration_events.clone(),
        raw_frame: actor.raw_frame,
        streams: streams.clone(),
        settings: Arc::clone(&actor.settings),
        preset_json: actor.preset_json(),
        light: None,
    };
    if let Err(error) = timed_commit(&actor.history_wait, writer, request).await {
        actor.recorded_points = points;
        actor.pending_shifts = shifts;
        actor.pending_snippets = snippets;
        actor.pending_calibration_events = calibration_events;
        actor.pending_streams = streams;
        actor.rollback((*saved.snapshot).clone(), saved.engine.clone());
        return Err(format!("History write failed; session stopped: {error}"));
    }
    actor.dirty = false;
    saved.snapshot = snapshot;
    saved.engine.clone_from(&actor.engine);
    saved.light_writes = 0;
    actor.patch_unsaved = false;
    Ok(())
}

/// True when the next periodic write can be light (FR-DATA-002, design D2
/// of `actor-flush-load`): the session state did not change since the last
/// full write, and no row waits that only a full write stores. Snippets
/// update `sound_event` rows, which only a full write stores.
fn light_write_allowed(actor: &Actor, saved: &Saved) -> bool {
    let status = actor
        .engine
        .as_ref()
        .map(|engine| lifecycle::status_name(engine.status));
    !actor.dirty
        && !actor.patch_unsaved
        && saved.light_writes + 1 < FULL_WRITE_EVERY
        && saved.snapshot.session_id.is_some()
        && saved.snapshot.session_id == actor.snapshot.session_id
        && saved.snapshot.input_mode == actor.snapshot.input_mode
        && status == Some(saved.snapshot.status.as_str())
        && actor.pending_shifts.is_empty()
        && actor.pending_deletes.is_empty()
        && actor.pending_snippets.is_empty()
        && actor.pending_calibration_events.is_empty()
        && actor.pending_profiles.is_empty()
}

/// The periodic write of the actor loop (FR-DATA-002, docs/16 §5): light
/// when [`light_write_allowed`], else a full [`commit_history`]. A light
/// write stores the new stream samples and the session duration only, and
/// sends the snapshot of the last full write, without a copy.
async fn periodic_write(
    actor: &mut Actor,
    writer: Option<&history::HistoryWriter>,
    saved: &mut Saved,
) -> Result<(), String> {
    let Some(writer) = writer.filter(|_| light_write_allowed(actor, saved)) else {
        return commit_history(actor, writer, saved).await;
    };
    let duration_us = actor.engine.as_ref().map_or(0, |engine| {
        oosst_core::session::active_and_paused_us(engine).0
    });
    let points = std::mem::take(&mut actor.recorded_points);
    let streams = std::mem::take(&mut actor.pending_streams);
    let request = history::SaveRequest {
        snapshot: Arc::clone(&saved.snapshot),
        points: points.clone(),
        shifts: Vec::new(),
        extra: history::Extra::default(),
        snippets: Vec::new(),
        calibration_events: Vec::new(),
        raw_frame: actor.raw_frame,
        streams: streams.clone(),
        settings: Arc::clone(&actor.settings),
        preset_json: None,
        light: Some(history::LightWrite { duration_us }),
    };
    if let Err(error) = timed_commit(&actor.history_wait, writer, request).await {
        actor.recorded_points = points;
        actor.pending_streams = streams;
        actor.rollback((*saved.snapshot).clone(), saved.engine.clone());
        return Err(format!("History write failed; session stopped: {error}"));
    }
    saved.light_writes += 1;
    Ok(())
}

/// Runs a History job on the ended session that the actor holds, then
/// reloads the stored session (A5, docs/16 §4.7a). After a delete the actor
/// closes the session, so its next save cannot write the session again
/// (FR-REP-008).
async fn run_stored_job(
    actor: &mut Actor,
    writer: &history::HistoryWriter,
    saved: &mut Saved,
    id: String,
    job: StoredJob,
) -> Result<Value, String> {
    if actor.dirty || actor.periodic_save_due() {
        commit_history(actor, Some(writer), saved).await?;
    }
    // The engine of the held session makes a shot change (A5), as in Live.
    let shot_change = match &job {
        StoredJob::ExcludeShot(request) => Some((
            request.shot_number,
            if request.excluded {
                "shot.exclude"
            } else {
                "shot.include"
            },
            serde_json::json!({}),
        )),
        StoredJob::SetKind(request) => Some((
            request.shot_number,
            "shot.set_kind",
            serde_json::json!({ "kind": request.kind }),
        )),
        _ => None,
    };
    if let Some((number, name, mut args)) = shot_change {
        let shot = |actor: &Actor| {
            actor
                .snapshot
                .shots
                .iter()
                .find(|shot| shot.number == number)
                .map(|shot| (shot.id, shot.status, shot.kind))
        };
        let Some((shot_id, _, _)) = shot(actor) else {
            return Err(format!("Shot {number} not found"));
        };
        args["shot_id"] = serde_json::json!(shot_id);
        actor
            .action(name, &args)
            .map_err(|e| format!("Invalid shot change: {}", e.message))?;
        commit_history(actor, Some(writer), saved).await?;
        let after = shot(actor);
        let mut result = serde_json::json!({ "session_id": id, "shot_number": number });
        if matches!(job, StoredJob::SetKind(_)) {
            result["kind"] = serde_json::json!(after.map(|(_, _, kind)| kind));
        } else {
            result["status"] = serde_json::json!(after.map(|(_, status, _)| status));
        }
        return Ok(result);
    }
    if let StoredJob::Meta(patch) = job {
        actor
            .set_meta(patch)
            .map_err(|error| format!("Invalid metadata: {}", error.message))?;
        commit_history(actor, Some(writer), saved).await?;
        return Ok(actor.snapshot.meta_json());
    }
    let delete = matches!(job, StoredJob::Delete { .. });
    let result = job.run(writer, id.clone()).await?;
    if delete {
        actor.close_session();
        actor.publish_pending = true;
        saved.snapshot = Arc::new(actor.snapshot.clone());
        saved.engine = None;
    } else if let Some(stored) = writer.stored_snapshot(id).await? {
        actor.reload_stored(stored);
        saved.snapshot = Arc::new(actor.snapshot.clone());
        saved.engine.clone_from(&actor.engine);
    }
    Ok(result)
}

/// Runs a library job, then closes the ended session that the actor holds.
/// Without the close, the next periodic save writes the deleted or replaced
/// session again (FR-SET-009).
async fn run_library_job(
    actor: &mut Actor,
    writer: &history::HistoryWriter,
    saved: &mut Saved,
    job: LibraryJob,
) -> Result<Value, String> {
    commit_history(actor, Some(writer), saved).await?;
    let result = job.run(writer).await?;
    if matches!(actor.snapshot.status.as_str(), "ended" | "recovered") {
        actor.close_session();
        actor.publish_pending = true;
        saved.snapshot = Arc::new(actor.snapshot.clone());
        saved.engine = None;
    }
    Ok(result)
}

pub async fn run_actor_with_history(
    mut commands: mpsc::Receiver<Command>,
    events: broadcast::Sender<ServerEvent>,
    writer: Option<history::HistoryWriter>,
) {
    let (pending_events, mut pending) = broadcast::channel(4096);
    let mut actor = Actor::new(pending_events);
    actor.recording = writer.is_some();
    let mut saved = Saved {
        snapshot: Arc::new(actor.snapshot.clone()),
        ..Saved::default()
    };
    let mut last_flush = Instant::now();
    let mut events_broadcast = 0_u64;
    let mut internal_lagged = 0_u64;
    let mut ticker = time::interval(Duration::from_millis(33));
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut metrics_job: Option<metrics_job::MetricsJob> = None;
    let mut patch_job: Option<tokio::task::JoinHandle<patch_job::PatchResult>> = None;
    loop {
        // A command that failed must not publish what it staged.
        let mut failed = false;
        tokio::select! {
            command = commands.recv() => match command {
                Some(Command::GapBreak(gap_break_us)) => {
                    actor.gap_break_us = gap_break_us;
                    actor.trace_gate.set_gap_break_us(gap_break_us);
                }
                Some(Command::AppSettings(settings)) => actor.settings = settings,
                Some(Command::TraceSettings { settings, reply }) => {
                    actor.refresh_clock();
                    actor.trace_gate.advance(actor.clock_us);
                    let result = actor.trace_gate.set_settings(settings);
                    if result.is_ok() {
                        actor.trace_settings = settings;
                        let t_us = actor.clock_us;
                        actor.emit("trace_settings", "state", t_us, json!(settings));
                    }
                    let _ = reply.send(result);
                }
                Some(Command::TrackingLost) => actor.tracking_lost(),
                Some(Command::CameraSample(sample)) => actor.camera_sample(sample),
                Some(Command::CalibrationVersion { at, version_id }) => {
                    actor.calibration_version(at, version_id);
                }
                Some(Command::AudioShot { at, aim, meta, reply }) => {
                    actor.pending_audio = meta;
                    let mut result = actor.record_audio_shot(at, aim);
                    actor.pending_audio = None;
                    if result.is_ok() {
                        result = commit_history(&mut actor, writer.as_ref(), &mut saved).await;
                    }
                    failed = result.as_ref().is_err_and(|e| e.starts_with("History write failed"));
                    let _ = reply.send(result);
                }
                Some(Command::AudioRejected { at, meta, reason, message }) => {
                    actor.record_audio_rejection(at, meta, reason, message);
                }
                Some(Command::SoundEnvelope { candidate_id, values }) => {
                    actor.sound_envelope(candidate_id, values);
                }
                Some(Command::AudioSnippet { candidate_id, rate, pcm }) => {
                    actor.audio_snippet(candidate_id, rate, pcm);
                }
                Some(Command::AudioEnvelope(records)) => actor.audio_envelope(records),
                Some(Command::Perf { at, record, drops_total }) => {
                    actor.perf_record(at, record, drops_total);
                }
                Some(Command::Snapshot(reply)) => {
                    let _ = reply.send(actor.rest_snapshot());
                }
                Some(Command::InputView(reply)) => {
                    let _ = reply.send(actor.input_view());
                }
                Some(Command::Diagnostics(reply)) => {
                    actor.refresh_clock();
                    let _ = reply.send(actor.diagnostics(events_broadcast, internal_lagged));
                }
                Some(Command::WhatIf { settings, fingerprints, live_fire_mode, reply }) => {
                    let _ = reply.send(actor.what_if(&settings, &fingerprints, live_fire_mode));
                }
                Some(Command::ClockOrigin(reply)) => {
                    let _ = reply.send(actor.clock_origin);
                }
                Some(Command::Simulator(simulator)) => actor.simulator = Some(simulator),
                Some(Command::MeasureRadius(flag)) => actor.measure_radius = Some(flag),
                Some(Command::CameraSettings(camera)) => actor.camera = Some(camera),
                Some(Command::NewSession { spec, reply }) => {
                    let mut result = commit_history(&mut actor, writer.as_ref(), &mut saved).await;
                    if result.is_ok() {
                        result = actor.new_session(spec);
                    }
                    if result.is_ok() {
                        result = commit_history(&mut actor, writer.as_ref(), &mut saved).await;
                    }
                    failed = result.is_err();
                    let _ = reply.send(result);
                }
                Some(Command::Action { name, args, reply }) => {
                    let mut result = actor.action(&name, &args);
                    if result.is_ok() {
                        result = commit_history(&mut actor, writer.as_ref(), &mut saved)
                            .await
                            .map_err(|message| CommandError::new("storage_error", message));
                    } else if actor.dirty {
                        // Rejected decisions are logged (A10) even when the
                        // command itself fails.
                        let _ = commit_history(&mut actor, writer.as_ref(), &mut saved).await;
                    }
                    failed = result
                        .as_ref()
                        .is_err_and(|e| e.message.starts_with("History write failed"));
                    let _ = reply.send(result);
                }
                Some(Command::CorrectShot { x_mm, y_mm, scope, reply }) => {
                    let mut result = actor.correct_last_shot(x_mm, y_mm, scope);
                    if result.is_ok() {
                        if let Err(error) = commit_history(&mut actor, writer.as_ref(), &mut saved).await {
                            result = Err(error);
                            failed = true;
                        }
                    }
                    let _ = reply.send(result);
                }
                Some(Command::ChangeZero { zero_old, zero_new, scope, reply }) => {
                    let mut result = actor.change_zero(zero_old, zero_new, scope);
                    if result.is_ok() {
                        if let Err(error) = commit_history(&mut actor, writer.as_ref(), &mut saved).await {
                            result = Err(error);
                            failed = true;
                        }
                    }
                    let _ = reply.send(result);
                }
                Some(Command::MpiZero { selection, zero_old, scope, reply }) => {
                    let mut result = actor.mpi_zero(&selection, zero_old, scope);
                    if result.is_ok() {
                        if let Err(error) = commit_history(&mut actor, writer.as_ref(), &mut saved).await {
                            result = Err(CommandError::new("storage_error", error));
                            failed = true;
                        }
                    }
                    let _ = reply.send(result);
                }
                Some(Command::Wizard { request, reply }) => {
                    let _ = reply.send(actor.wizard_request(request));
                }
                Some(Command::WizardTap { onset_at, reply }) => {
                    let _ = reply.send(actor.wizard_tap(onset_at));
                }
                Some(Command::StoredJob { id, job, reply }) => {
                    let status = actor.snapshot.status.as_str();
                    let same = actor.snapshot.session_id.as_deref() == Some(id.as_str());
                    // The file must not replace the rows that the actor
                    // still writes (A5, FR-DATA-005).
                    let replaces_active = same
                        && matches!(status, "created" | "running" | "paused")
                        && matches!(
                            job,
                            StoredJob::Import {
                                on_conflict: history::archive::OnConflict::Replace,
                                ..
                            }
                        );
                    let held = same
                        && (matches!(status, "ended" | "recovered")
                            || (matches!(job, StoredJob::Meta(_)) && status != "discarded"));
                    let result = if replaces_active {
                        Some(Err(history::archive::ACTIVE.to_owned()))
                    } else {
                        match writer.as_ref().filter(|_| held) {
                            Some(writer) => {
                                Some(run_stored_job(&mut actor, writer, &mut saved, id, job).await)
                            }
                            None => None,
                        }
                    };
                    let _ = reply.send(result);
                }
                Some(Command::LibraryJob { job, reply }) => {
                    let result = match writer.as_ref() {
                        Some(writer) => {
                            Some(run_library_job(&mut actor, writer, &mut saved, job).await)
                        }
                        None => None,
                    };
                    let _ = reply.send(result);
                }
                Some(Command::Annotation { session_id, change, reply }) => {
                    let result = notes::annotate(
                        &mut actor, writer.as_ref(), &mut saved, session_id, change,
                    )
                    .await;
                    failed = matches!(&result, Some(Err(error))
                        if error.message.starts_with("History write failed"));
                    let _ = reply.send(result);
                }
                Some(Command::CameraShot { x_mm, y_mm, reply }) => {
                    let mut result = actor.record_camera_shot(x_mm, y_mm);
                    if result.is_ok() {
                        result = commit_history(&mut actor, writer.as_ref(), &mut saved).await;
                    }
                    failed = result.as_ref().is_err_and(|e| e.starts_with("History write failed"));
                    let _ = reply.send(result);
                }
                Some(Command::Shutdown(reply)) => {
                    let mut result = commit_history(&mut actor, writer.as_ref(), &mut saved).await;
                    if let Some(writer) = writer.as_ref() {
                        let closed = writer.close().await;
                        result = result.and(closed);
                    }
                    let _ = reply.send(result);
                    break;
                }
                None => {
                    let _ = commit_history(&mut actor, writer.as_ref(), &mut saved).await;
                    break;
                }
            },
            _ = ticker.tick() => actor.tick(),
            Some(answer) = async {
                let job = metrics_job.as_mut()?;
                Some((&mut job.answer).await.unwrap_or_else(|error| Err(error.to_string())))
            }, if metrics_job.is_some() => {
                if let Some(job) = metrics_job.take() {
                    actor.finish_metrics_job(job, answer);
                }
            }
            Some(result) = async {
                let job = patch_job.as_mut()?;
                Some(job.await)
            }, if patch_job.is_some() => {
                patch_job = None;
                match result {
                    Ok(result) => actor.finish_patch(result),
                    Err(error) => actor.fail_patch(&error.to_string()),
                }
            }
        }
        if failed {
            // Nothing of a failed command is published (NFR-REL-001).
            while pending.try_recv().is_ok() {}
            let _ = events.send(ServerEvent {
                kind: "error",
                ch: "state",
                seq: actor.state_seq,
                t_us: actor.clock_us,
                data: json!({"message": "History write failed; session stopped"}),
                audience: crate::access::Class::Public,
                text: None,
                session_id: None,
            });
            actor.publish_state();
        } else if actor.publish_pending {
            actor.publish_state();
        }
        let mut outgoing = Vec::new();
        loop {
            match pending.try_recv() {
                Ok(event) => outgoing.push(event),
                // A10: count staging-queue overruns instead of skipping them.
                Err(broadcast::error::TryRecvError::Lagged(count)) => internal_lagged += count,
                Err(_) => break,
            }
        }
        // Shots, edits and lifecycle changes commit before they are
        // published (NFR-REL-001). Trace samples are durable at least every
        // `storage.stream_flush_ms`: the commit starts one flush margin
        // early, so the actor tick and the write fit in the interval.
        let flush = Duration::from_millis(u64::from(actor.settings.storage.stream_flush_ms))
            .saturating_sub(FLUSH_MARGIN);
        let periodic = last_flush.elapsed() >= flush && actor.periodic_save_due();
        if actor.dirty || periodic {
            let result = if actor.dirty {
                commit_history(&mut actor, writer.as_ref(), &mut saved).await
            } else {
                periodic_write(&mut actor, writer.as_ref(), &mut saved).await
            };
            match result {
                Ok(()) => last_flush = Instant::now(),
                Err(error) => {
                    outgoing.retain(|event| event.ch != "shot" && event.kind != "state");
                    let _ = events.send(ServerEvent {
                        kind: "error",
                        ch: "state",
                        seq: actor.state_seq,
                        t_us: actor.clock_us,
                        data: json!({"message": error}),
                        audience: crate::access::Class::Public,
                        text: None,
                        session_id: None,
                    });
                    actor.publish_state();
                    while let Ok(event) = pending.try_recv() {
                        outgoing.push(event);
                    }
                }
            }
        }
        for event in outgoing {
            events_broadcast += 1;
            let _ = events.send(event);
        }
        // Live metrics from the stored session, after the full write that
        // stored the change (`live-metrics-consistency` D1).
        if metrics_job.is_none() {
            if let Some(writer) = writer.as_ref() {
                metrics_job = actor.start_metrics_job(writer);
            }
        }
        // The metrics patch in the blocking pool (`shot-work-flat` D2).
        if patch_job.is_none() {
            if let Some(input) = actor.start_patch() {
                patch_job = Some(tokio::task::spawn_blocking(move || input.compute()));
            }
        }
    }
}
