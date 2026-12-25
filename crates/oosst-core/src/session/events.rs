//! Inputs (events), outputs (effects), statuses and errors of the session
//! engine (docs/12 §2–§4, docs/16 §4.3, docs/17 §3.5 command names).

use super::preset::{PhaseKind, ShotKind, SignalType, MAX_DURATION_S};
use super::schedule::Schedule;
use super::validate::PresetError;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Session lifecycle states (docs/12 §2, FR-SES-002).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Created,
    Running,
    Paused,
    Ended,
    /// Terminal: found RUNNING/PAUSED after a crash (FR-SES-009).
    Recovered,
    /// Cancelled from CREATED; the session is deleted.
    Cancelled,
    /// Discard confirmed; the deletion commits when the undo window ends.
    Discarded,
    /// Discard committed.
    Deleted,
}

/// Engine-level rejection reasons, a subset of docs/09 §5.3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectReason {
    NoSession,
    Paused,
    Preview,
    PhaseClosed,
    OutOfWindow,
}

/// Shot status (docs/12 §1, FR-SES-005). The user sets `excluded` with
/// `shot.exclude` and clears it with `shot.include`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShotStatus {
    Valid,
    Deleted,
    Unscored,
    Excluded,
}

impl ShotStatus {
    /// The one rule for totals, statistics, scores and metrics (docs/12
    /// §1, docs/16 §4.6): only `valid` shots count. Deleted, unscored and
    /// excluded shots stay in the shot list but do not count.
    pub fn counts_in_statistics(self) -> bool {
        self == Self::Valid
    }

    /// The status of a shot that is not deleted or excluded: `valid` with
    /// a score, else `unscored`.
    pub fn scored(score: Option<ShotScore>) -> Self {
        if score.is_some() {
            Self::Valid
        } else {
            Self::Unscored
        }
    }
}

/// Engine-assigned shot id (index in [`super::SessionState::shots`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ShotId(pub u32);

/// A score computed by `oosst_core::score_shot` (integer tenths, A16).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotScore {
    pub score_int: u8,
    pub score_tenths: u16,
    pub inner_ten: bool,
}

impl From<&crate::Score> for ShotScore {
    fn from(s: &crate::Score) -> Self {
        Self {
            score_int: s.score_int,
            score_tenths: s.score_tenths,
            inner_ten: s.inner_ten,
        }
    }
}

/// An accepted sound decision with its (already computed) score. `None`
/// score means no position was available: the shot is `unscored`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShotInput {
    pub score: Option<ShotScore>,
    pub position_mm: Option<[f64; 2]>,
}

/// One recorded shot (docs/16 §4.3 `shot`, session-rule fields only).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub id: ShotId,
    pub t_us: i64,
    /// Index into [`super::SessionState::runs`].
    pub run: usize,
    /// Preset phase index.
    pub phase_index: usize,
    pub kind: ShotKind,
    pub status: ShotStatus,
    pub out_of_window: bool,
    pub target_id: String,
    pub score: Option<ShotScore>,
    pub position_mm: Option<[f64; 2]>,
    /// Running number within its kind; `None` while deleted (docs/12 §4).
    pub number: Option<u32>,
    pub series_index: u32,
    pub number_in_series: Option<u32>,
    /// Series (= window) index in windowed phases.
    pub window_index: Option<u32>,
    /// Schedule slot whose open period contains the shot time; whether it
    /// is in the window or an extra is `out_of_window` (derived by rank).
    pub slot: Option<usize>,
    /// Values used for totals (docs/16 §4.3): the score, or 0 under the
    /// `zero` policy, or 0 if not valid.
    pub counted_int: u32,
    pub counted_tenths: u32,
}

impl Shot {
    /// Excludes the shot from statistics or includes it again (FR-SES-005,
    /// docs/17 §3.7 `shot.exclude` / `shot.include`). It changes only the
    /// status; the caller re-derives the counted values. Returns the audit
    /// action of the change. A deleted shot cannot change: restore it first.
    pub fn set_excluded(&mut self, excluded: bool) -> Result<AuditAction, SessionError> {
        match (self.status, excluded) {
            (ShotStatus::Deleted, _) => Err(SessionError::ShotAlreadyDeleted(self.id)),
            (ShotStatus::Excluded, true) => Err(SessionError::ShotAlreadyExcluded(self.id)),
            (ShotStatus::Excluded, false) => {
                self.status = ShotStatus::scored(self.score);
                Ok(AuditAction::Include)
            }
            (_, false) => Err(SessionError::ShotNotExcluded(self.id)),
            (_, true) => {
                self.status = ShotStatus::Excluded;
                Ok(AuditAction::Exclude)
            }
        }
    }

    /// Values used for totals (docs/16 §4.3): the score of a shot that
    /// counts in statistics, else 0. A shot outside its window counts 0
    /// under the `zero` policy (docs/12 §3.1).
    pub fn counted_values(&self, policy: crate::settings::OutOfWindowPolicy) -> (u32, u32) {
        let zeroed = self.out_of_window && policy == crate::settings::OutOfWindowPolicy::Zero;
        match self.score {
            Some(s) if self.status.counts_in_statistics() && !zeroed => {
                (u32::from(s.score_int), u32::from(s.score_tenths))
            }
            _ => (0, 0),
        }
    }

    /// Recompute (FR-DATA-007, docs/16 §6): sets a new score and keeps the
    /// stored counting decision. A valid out-of-window shot that counted 0
    /// with a non-zero score was zeroed by the phase policy and stays at 0;
    /// any other valid shot counts its new score. Shots that are not valid
    /// count 0. Use it only for a session without a stored preset: a shot
    /// with the old score 0 does not show if the policy zeroed it.
    pub fn rescore(&mut self, score: ShotScore) {
        let zeroed = self.status.counts_in_statistics()
            && self.out_of_window
            && self.counted_int == 0
            && self.counted_tenths == 0
            && self
                .score
                .is_some_and(|s| s.score_int > 0 || s.score_tenths > 0);
        let counts = self.status.counts_in_statistics() && !zeroed;
        self.score = Some(score);
        (self.counted_int, self.counted_tenths) = if counts {
            (u32::from(score.score_int), u32::from(score.score_tenths))
        } else {
            (0, 0)
        };
    }

    /// Recompute with the known out-of-window `policy` of the phase
    /// (FR-DATA-007, docs/16 §6): sets a new score and counts it by the
    /// policy. Unlike [`Self::rescore`], it is also correct for a shot with
    /// the old score 0.
    pub fn rescore_with(&mut self, score: ShotScore, policy: crate::settings::OutOfWindowPolicy) {
        self.score = Some(score);
        (self.counted_int, self.counted_tenths) = self.counted_values(policy);
    }
}

/// What a run of the plan is: a preset phase or an inserted target swap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Phase(PhaseKind),
    /// docs/12 §3.4; stored as phase kind `target_swap` (docs/16 §4.3).
    TargetSwap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaseEndReason {
    Time,
    /// The window schedule completed (docs/12 §3.2).
    ScheduleComplete,
    Shots,
    Manual,
    Skipped,
    TargetConfirmed,
    SessionEnded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditAction {
    Undo,
    Delete,
    Restore,
    ChangeKind,
    /// `shot.exclude`: the shot leaves the statistics (FR-SES-005).
    Exclude,
    /// `shot.include`: the excluded shot counts again (FR-SES-005).
    Include,
    /// A recalibration or placement correction rescored the shot.
    Rescore,
}

/// Why the session is not ISSF-conform (docs/12 §7, FR-MOD-007).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NonConformity {
    /// A timed match phase was paused (docs/12 §2).
    PausedTimedMatch {
        step: usize,
    },
    TimeExtended {
        step: usize,
    },
    WaitSkipped {
        step: usize,
    },
}

/// Commands and inputs (docs/17 §3.5 names in brackets).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// `session.start`.
    Start,
    /// `session.cancel` (CREATED only).
    Cancel,
    Pause,
    Resume,
    /// `session.preview` (FR-PAR-008).
    SetPreview {
        on: bool,
    },
    /// `session.sighter` (free phases only).
    SetSighter {
        on: bool,
    },
    /// `session.phase.next`: ends a phase whose `end_when` lists `manual`.
    NextPhase,
    /// The calibration wizard starts during a session (docs/12 §3.5,
    /// FR-CAL-007): the free phase ends, a calibration phase runs, and then
    /// a new run of the free phase follows.
    EnterCalibration,
    /// `timer.skip`: skips a non-shooting wait.
    Skip,
    /// Shooter confirms the new target face (docs/12 §3.4).
    ConfirmTargetSwap,
    /// `timer.extend`, in µs.
    Extend {
        added_us: i64,
    },
    End,
    /// `session.discard` with `confirm: true`.
    Discard {
        confirm: bool,
    },
    /// `session.discard.undo`.
    UndoDiscard,
    /// Station startup found this session RUNNING/PAUSED (FR-SES-009).
    MarkRecovered,
    /// An accepted shot decision at the event's `t_us` (= `t_shot_us`).
    Shot(ShotInput),
    /// `shot.undo`.
    Undo,
    /// `shot.restore`.
    Restore {
        shot_id: ShotId,
    },
    /// `shot.delete`.
    Delete {
        shot_id: ShotId,
    },
    /// `shot.exclude` (FR-SES-005).
    Exclude {
        shot_id: ShotId,
    },
    /// `shot.include` (FR-SES-005).
    Include {
        shot_id: ShotId,
    },
    /// FR-SES-011.
    ChangeKind {
        shot_id: ShotId,
        kind: ShotKind,
    },
    /// Per-shot rescoring after recalibration or a placement correction
    /// (docs/12 §4, FR-CAL-011): new score and position, same time.
    Rescore {
        shot_id: ShotId,
        input: ShotInput,
    },
}

/// One persisted input of the event-sourced engine (docs/16 §4.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionEvent {
    /// Session monotonic time, µs (A7).
    pub t_us: i64,
    pub command: Command,
}

impl SessionEvent {
    pub fn new(t_us: i64, command: Command) -> Self {
        Self { t_us, command }
    }
}

/// Outputs of [`super::apply`] and [`super::tick`], in causal order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Effect {
    StatusChanged {
        from: SessionStatus,
        to: SessionStatus,
        t_us: i64,
    },
    PhaseStarted {
        step: usize,
        phase_index: Option<usize>,
        kind: StepKind,
        label: String,
        target_id: String,
        t_us: i64,
    },
    PhaseEnded {
        step: usize,
        reason: PhaseEndReason,
        t_us: i64,
    },
    /// Resolved window schedule including drawn random durations.
    ScheduleResolved {
        step: usize,
        schedule: Schedule,
    },
    /// docs/12 §3.4: load the calibration profile for `to` and re-lock scale.
    TargetSwapRequired {
        step: usize,
        from: String,
        to: String,
        t_us: i64,
    },
    SeriesStarted {
        step: usize,
        series_index: u32,
        t_us: i64,
    },
    WindowOpened {
        step: usize,
        series_index: u32,
        cycle: u32,
        capacity: u32,
        t_us: i64,
    },
    WindowClosed {
        step: usize,
        series_index: u32,
        cycle: u32,
        t_us: i64,
    },
    /// A signal cue (`signal.cue`, docs/12 §3.3). Audio is the client's job.
    Cue {
        step: usize,
        signal_type: SignalType,
        value: String,
        implicit: bool,
        t_us: i64,
    },
    ShotCreated {
        shot: Shot,
    },
    ShotRejected {
        t_us: i64,
        reason: RejectReason,
    },
    /// Renumbering, status or kind change of an existing shot.
    ShotUpdated {
        shot: Shot,
    },
    Audit {
        action: AuditAction,
        shot_id: ShotId,
        t_us: i64,
    },
    /// Informative final elimination marker (FR-MOD-006).
    EliminationPoint {
        after_shot: u32,
        t_us: i64,
    },
    PreviewChanged {
        on: bool,
        t_us: i64,
    },
    SighterChanged {
        on: bool,
        t_us: i64,
    },
    TimeExtended {
        step: usize,
        added_us: i64,
        t_us: i64,
    },
    WaitSkipped {
        step: usize,
        skipped_us: i64,
        t_us: i64,
    },
    DiscardScheduled {
        delete_at_us: i64,
    },
    DiscardUndone {
        t_us: i64,
    },
    DiscardCommitted {
        t_us: i64,
    },
}

/// Errors of the session engine. On error the state is unchanged.
#[derive(Clone, Debug, PartialEq)]
pub enum SessionError {
    InvalidPreset(PresetError),
    /// The command is not allowed in this status (docs/12 §2).
    InvalidTransition {
        status: SessionStatus,
        command: &'static str,
    },
    /// Commands and ticks must not go back in time.
    TimeWentBackwards {
        now_us: i64,
        t_us: i64,
    },
    NoActivePhase,
    ManualEndNotAllowed,
    NotATargetSwap,
    NothingToSkip,
    NotExtendable,
    InvalidExtension,
    SighterToggleOutsideFree,
    NothingToUndo,
    UnknownShot(ShotId),
    ShotNotDeleted(ShotId),
    ShotAlreadyDeleted(ShotId),
    ShotNotExcluded(ShotId),
    ShotAlreadyExcluded(ShotId),
    /// Restoring the shot would exceed its window under the `reject` policy.
    WindowFull(ShotId),
    DiscardNotConfirmed,
    DiscardWindowExpired,
    /// Only a free phase can change to a calibration phase.
    CalibrationNotAllowed,
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPreset(e) => write!(f, "{e}"),
            Self::InvalidTransition { status, command } => {
                write!(
                    f,
                    "{command} is not allowed while the session is {status:?}"
                )
            }
            Self::TimeWentBackwards { now_us, t_us } => {
                write!(
                    f,
                    "event at {t_us} µs is before the engine time {now_us} µs"
                )
            }
            Self::NoActivePhase => f.write_str("no phase is active"),
            Self::ManualEndNotAllowed => {
                f.write_str("the active phase cannot be ended manually (end_when lacks manual)")
            }
            Self::NotATargetSwap => f.write_str("no target swap is waiting for confirmation"),
            Self::NothingToSkip => f.write_str("there is no non-shooting wait to skip"),
            Self::NotExtendable => f.write_str("only phases with duration_s can be extended"),
            Self::InvalidExtension => write!(
                f,
                "an extension must be positive, and at most {MAX_DURATION_S} s together for one phase"
            ),
            Self::SighterToggleOutsideFree => {
                f.write_str("the sighter toggle is only available in free phases")
            }
            Self::NothingToUndo => f.write_str("there is no valid shot to undo"),
            Self::UnknownShot(id) => write!(f, "unknown shot {}", id.0),
            Self::ShotNotDeleted(id) => write!(f, "shot {} is not deleted", id.0),
            Self::ShotAlreadyDeleted(id) => write!(f, "shot {} is already deleted", id.0),
            Self::ShotNotExcluded(id) => write!(f, "shot {} is not excluded", id.0),
            Self::ShotAlreadyExcluded(id) => write!(f, "shot {} is already excluded", id.0),
            Self::WindowFull(id) => write!(
                f,
                "restoring shot {} would exceed the shot count of its window or phase under the reject policy",
                id.0
            ),
            Self::DiscardNotConfirmed => f.write_str("discard needs confirm: true"),
            Self::DiscardWindowExpired => f.write_str("the discard undo window has expired"),
            Self::CalibrationNotAllowed => {
                f.write_str("a calibration phase can only start from a free phase")
            }
        }
    }
}

impl std::error::Error for SessionError {}
