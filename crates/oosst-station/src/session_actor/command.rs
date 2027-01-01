//! The messages to the session actor (docs/14 §3 T5, A5): the commands, the
//! jobs on the stored sessions and the error of a refused command.

use super::{hole, mpi, SoundUse, WizardReply, WizardRequest};
use super::{InputView, Snapshot};
use crate::{camera, diagnostics, history};
use oosst_core::settings::Settings;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::oneshot;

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
        /// The verdict of the actor, before the commit. The decider makes
        /// the next decision after it (NFR-REL-023).
        verdict: oneshot::Sender<Result<(), String>>,
        /// The result after the commit (NFR-REL-001).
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
    /// wizard takes it as a tap (FR-CAL-006), and other steps take it as
    /// the trigger that accepts the step (FR-CAL-017). The reply tells if
    /// the sound is still a shot candidate.
    WizardSound {
        onset_at: Instant,
        /// `None`: the sound does not pass the audio gates of a shot. Else
        /// true when the image quality has no failed check.
        trigger: Option<bool>,
        reply: oneshot::Sender<SoundUse>,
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
    /// The external sensors: the actor empties their queues on its tick
    /// (FR-SEN-001).
    Sensors(Arc<crate::sensors::Sensors>),
    /// The flag that makes the tracker measure the radius during the
    /// scale-lock step of the wizard (FR-CAL-004).
    MeasureRadius(Arc<std::sync::atomic::AtomicBool>),
    /// The queue of the hole detection: each live shot goes into it
    /// (FR-CAL-013).
    HoleShots(tokio::sync::mpsc::Sender<hole::HoleShot>),
    /// The running camera session, for the hole detection.
    HoleSession(oneshot::Sender<Option<hole::HoleSession>>),
    /// The result of the hole detection for one shot (A10).
    HoleResult {
        session_id: String,
        result: hole::HoleResult,
    },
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
    /// (FR-CAL-011, FR-CAL-014). `shot_number` is the shot that the client
    /// shows as the last one. `zero_old` is Z of the camera calibration in
    /// a camera session.
    CorrectShot {
        zero_old: Option<oosst_core::AimPosition>,
        shot_number: Option<usize>,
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
    /// Change the title, notes, tags, conditions and the shooter
    /// (FR-SES-008, FR-SES-013). The actor runs it on each session that it
    /// holds, also an active one.
    Meta(history::metadata::MetaUpdate),
    /// Import a `.oosst` file of this session (FR-DATA-005). When the actor
    /// holds the ended session, it closes it after a replace, so its next
    /// save cannot write the old content again (A5).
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
            Self::Meta(update) => writer.update_meta(id, update).await,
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
    /// The A/V offset of the shot time of this decision, µs (docs/09 §6.1).
    pub av_offset_us: i64,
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
