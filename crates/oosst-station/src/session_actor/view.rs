//! Session snapshot and record views (docs/17 §3.4, §3.6). The snapshot is
//! both the `state` message and the persisted `snapshot_json`: every field
//! added after the first schema has a serde default so older sessions stay
//! readable (A12).

use oosst_core::session::{
    AuditAction, PhaseKind, SessionSummary, Shot, ShotKind, ShotStatus, TimerView,
};
use oosst_core::vision::{AimingState, EpisodeEndReason};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn default_kind() -> ShotKind {
    ShotKind::Practice
}

fn default_status() -> ShotStatus {
    ShotStatus::Valid
}

fn one() -> u32 {
    1
}

/// The data of a `shot.created` or `shot.updated` message (docs/17 §3.6,
/// FR-NET-010): the shot record, the revision of the shot list after the
/// change, and for `shot.created` the index of the shot in the full list.
#[derive(Serialize)]
pub struct ShotEvent<'a> {
    #[serde(flatten)]
    pub shot: &'a ShotView,
    pub shots_revision: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<u32>,
    /// `shot.created` in a rapid-fire window with shots left (FR-TRK-006):
    /// the trace takes the next shot without a target exit up to this time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub more_shots_until_us: Option<i64>,
}

/// One shot in full form (docs/17 §3.6 `shot.created` data).
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ShotView {
    /// Engine shot id (`shot_id` in commands, docs/17 §3.7).
    #[serde(default)]
    pub id: u32,
    #[serde(default)]
    pub episode_start_us: i64,
    /// `t_shot_us` on the session clock (A7).
    pub t_us: i64,
    pub timing_approx: bool,
    /// Stable record number (`id + 1`): the history key and replay URL. It
    /// never changes; the renumbered display number is `display_number`.
    pub number: usize,
    pub x_mm: f64,
    pub y_mm: f64,
    pub score_int: u8,
    pub score_tenths: u16,
    pub inner_ten: bool,
    /// Position from the nearest sample, not bracketing interpolation
    /// (docs/09 §7 `pos_approx`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pos_approx: bool,
    /// Shot kind (FR-SES-005); older sessions are practice.
    #[serde(default = "default_kind")]
    pub kind: ShotKind,
    #[serde(default = "default_status")]
    pub status: ShotStatus,
    #[serde(default)]
    pub out_of_window: bool,
    /// Running number within the kind; `None` while deleted (docs/12 §4).
    #[serde(default)]
    pub display_number: Option<u32>,
    #[serde(default = "one")]
    pub series_index: u32,
    #[serde(default)]
    pub number_in_series: Option<u32>,
    /// The shots of a full series in the phase of the shot (preset
    /// `series_size`). `None` when the phase has no series size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series_size: Option<u32>,
    #[serde(default)]
    pub phase_index: usize,
    #[serde(default)]
    pub window_index: Option<u32>,
    /// Values counted in totals (docs/16 §4.3): 0 under the `zero` policy
    /// or when not valid.
    #[serde(default)]
    pub counted_int: u32,
    #[serde(default)]
    pub counted_tenths: u32,
    #[serde(default)]
    pub target_id: String,
    /// Aiming episode that contains the shot (FR-TRK-002).
    #[serde(default)]
    pub episode_id: Option<u64>,
    /// Sound event (or simulator/camera trigger) that produced the shot.
    #[serde(default)]
    pub sound_event_id: Option<u64>,
    /// `oosst_core::metrics::ShotMetrics`: pre-shot values at
    /// `shot.created`, follow-through added by `shot.updated` (FR-SHOT-006).
    #[serde(default)]
    pub metrics: Option<Value>,
    /// The post-shot window has been recorded (FR-TRK-004).
    #[serde(default)]
    pub followthrough_complete: bool,
    /// Engine run (phase occurrence) of the shot; `None` in sessions stored
    /// before it existed (docs/16 `series` key).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<usize>,
    /// docs/16 `shot.source`: `audio`, `promoted`, `manual` or
    /// `simulator`; `None` in sessions stored before it existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Fire mode of an audio shot (FR-SHOT-015): `dry` for a dry label,
    /// else the fire mode of the equipment profile. `None` for a shot of
    /// another source and in sessions stored before it existed: such a
    /// shot reads as the session fire mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire_mode: Option<oosst_core::audio::FireMode>,
    /// The audio onset on the session clock and the A/V offset of the
    /// decision, µs (docs/09 §7 step 5). `None` for a shot without a sound
    /// and in sessions stored before these values existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t_onset_us: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub av_offset_us: Option<i64>,
    /// The shot delay in `t_us` after a delay change of a stored session,
    /// µs, for a shot without the onset (FR-PAR-014). The shot can have
    /// another delay than the session when it has no sample at its new time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay_us: Option<i64>,
    /// Bracketing samples and weight of the shot position (docs/09 §7
    /// step 5); `None` without camera samples.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interp: Option<ShotInterp>,
}

/// The shot delay of each fire kind, µs (FR-PAR-014, docs/09 §6.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct ShotDelays {
    pub dry: i64,
    pub live: i64,
}

impl ShotDelays {
    /// The delay of `kind`.
    pub fn get(self, kind: oosst_core::audio::FireKind) -> i64 {
        match kind {
            oosst_core::audio::FireKind::Dry => self.dry,
            oosst_core::audio::FireKind::Live => self.live,
        }
    }

    /// Sets the delay of `kind`.
    pub fn set(&mut self, kind: oosst_core::audio::FireKind, delay_us: i64) {
        match kind {
            oosst_core::audio::FireKind::Dry => self.dry = delay_us,
            oosst_core::audio::FireKind::Live => self.live = delay_us,
        }
    }
}

impl Snapshot {
    /// Moves the aim of the logged sounds in the scope of `plan`. A
    /// rejected sound that the user promotes later then becomes a shot at
    /// the same place as its trace (FR-CAL-011, docs/09 §5.3).
    pub fn move_sound_events(&mut self, plan: &oosst_core::correction::CorrectionPlan) {
        for event in &mut self.sound_events {
            if let (Some(x_mm), Some(y_mm), true) =
                (event.x_mm, event.y_mm, plan.moves_sample(event.t_us))
            {
                event.x_mm = Some(x_mm + plan.dx_mm);
                event.y_mm = Some(y_mm + plan.dy_mm);
            }
        }
    }

    /// The fire mode of `shot`: its own, else the session fire mode when
    /// it is one value (a session stored before the shot labels,
    /// FR-SHOT-015).
    pub fn shot_fire_mode(&self, shot: &ShotView) -> Option<oosst_core::audio::FireMode> {
        shot.fire_mode.or_else(|| {
            self.fire_mode
                .and_then(oosst_core::audio::SessionFireMode::single)
        })
    }

    /// The fire kind of `shot`. A shot without a fire mode in a session
    /// without one counts as live.
    pub fn shot_fire_kind(&self, shot: &ShotView) -> oosst_core::audio::FireKind {
        self.shot_fire_mode(shot)
            .map_or(oosst_core::audio::FireKind::Live, |mode| mode.fire_kind())
    }

    /// The stored shot delays: `shot_delays_us`, else the one delay
    /// `shot_delay_us` of a session stored before this change for both
    /// fire kinds (FR-PAR-014 "Older session with one delay").
    pub fn stored_shot_delays(&self) -> Option<ShotDelays> {
        self.shot_delays_us
            .or(self.shot_delay_us.map(|delay| ShotDelays {
                dry: delay,
                live: delay,
            }))
    }

    /// Gives each shot of an older stored session the values that a reader
    /// needs: the counted values of a session without a summary (its shots
    /// all count with their score, but not a shot outside its window: the
    /// policy can count it as 0), and the session fire mode of a shot
    /// without a fire mode (FR-SHOT-015).
    pub fn label_older_shots(&mut self) {
        if self.summary.is_none() {
            for shot in &mut self.shots {
                if shot.counts_in_statistics() && !shot.out_of_window && shot.counted_tenths == 0 {
                    let shot = Arc::make_mut(shot);
                    shot.counted_int = u32::from(shot.score_int);
                    shot.counted_tenths = u32::from(shot.score_tenths);
                }
            }
        }
        let Some(mode) = self
            .fire_mode
            .and_then(oosst_core::audio::SessionFireMode::single)
        else {
            return;
        };
        for shot in &mut self.shots {
            if shot.fire_mode.is_none() {
                Arc::make_mut(shot).fire_mode = Some(mode);
            }
        }
    }
}

/// The interpolation record of a shot position (FR-SHOT-008, docs/09 §7
/// step 5): the frame seqs of the bracketing samples and the weight
/// `(t_shot − t_a)/(t_b − t_a)`. A `pos_approx` position has one sample:
/// `seq_a == seq_b` and weight 0.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct ShotInterp {
    pub seq_a: u64,
    pub seq_b: u64,
    pub weight: f64,
}

impl ShotInterp {
    /// The record of a core shot position; `None` for `Unscored`.
    pub fn of(position: &oosst_core::geometry::ShotPosition) -> Option<Self> {
        use oosst_core::geometry::ShotPosition;
        match *position {
            ShotPosition::Interpolated {
                before_seq,
                after_seq,
                weight,
                ..
            } => Some(Self {
                seq_a: before_seq,
                seq_b: after_seq,
                weight,
            }),
            ShotPosition::Approx { seq, .. } => Some(Self {
                seq_a: seq,
                seq_b: seq,
                weight: 0.0,
            }),
            ShotPosition::Unscored => None,
        }
    }
}

impl ShotView {
    /// Valid shots enter statistics; deleted, unscored and excluded ones do
    /// not (docs/12 §1). The core status rule decides.
    pub fn counts_in_statistics(&self) -> bool {
        self.status.counts_in_statistics()
    }

    /// The shot delay that is in `t_us` (FR-PAR-014): `t_shot − t_onset −
    /// av_offset_us`, else the delay of the last delay change. `None` in a
    /// session stored before these values existed.
    pub fn used_delay_us(&self) -> Option<i64> {
        self.t_onset_us
            .zip(self.av_offset_us)
            .map(|(onset, offset)| self.t_us - onset - offset)
            .or(self.delay_us)
    }

    /// Valid shots that are not calibration shots: calibration shots are
    /// not in totals, statistics or metrics (FR-CAL-010, docs/10 §6.6).
    pub fn counts_in_results(&self) -> bool {
        self.counts_in_statistics() && self.kind != ShotKind::Calibration
    }

    /// True when the correction `plan` moves this shot. A counted shot
    /// moves by its shot time (docs/10 §6.7). A deleted, excluded or unscored
    /// shot moves with the trace at its time, so it has the correct place
    /// when the user restores or includes it.
    pub fn moved_by(&self, plan: &oosst_core::correction::CorrectionPlan) -> bool {
        if self.counts_in_statistics() {
            plan.moves_shot(self.t_us, self.number)
        } else {
            plan.moves_sample(self.t_us)
        }
    }

    /// The shot as the core correction planner sees it, with the session
    /// actor's series (run, kind, `series_index`; docs/12 §4).
    pub fn correction_shot(&self) -> oosst_core::correction::CorrectionShot {
        oosst_core::correction::CorrectionShot {
            number: self.number,
            t_us: self.t_us,
            episode_start_us: self.episode_start_us,
            x_mm: self.x_mm,
            y_mm: self.y_mm,
            run: self.run,
            kind: Some(self.kind),
            series_index: Some(self.series_index),
        }
    }

    /// Copies the engine's session-rule fields (kind, status, numbering,
    /// series, counted values) onto the view.
    pub fn apply_engine(&mut self, shot: &Shot) {
        self.id = shot.id.0;
        self.number = shot.id.0 as usize + 1;
        self.kind = shot.kind;
        self.status = shot.status;
        self.out_of_window = shot.out_of_window;
        self.display_number = shot.number;
        self.series_index = shot.series_index;
        self.number_in_series = shot.number_in_series;
        self.phase_index = shot.phase_index;
        self.window_index = shot.window_index;
        self.counted_int = shot.counted_int;
        self.counted_tenths = shot.counted_tenths;
        self.target_id.clone_from(&shot.target_id);
        self.run = Some(shot.run);
    }
}

/// Preset phase shown in the UI (label and kind only).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct PhaseInfo {
    pub label: String,
    pub kind: Option<PhaseKind>,
    pub shot_kind: Option<ShotKind>,
}

/// Commands the engine accepts right now, found by dry-running them on a
/// copy of the state, so the UI never re-implements the lifecycle rules
/// (A2).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct SessionActions {
    pub start: bool,
    pub cancel: bool,
    pub pause: bool,
    pub resume: bool,
    pub end: bool,
    pub preview: bool,
    pub sighter: bool,
    pub next_phase: bool,
    pub skip: bool,
    pub target_confirm: bool,
    pub undo: bool,
    /// Changes of a shot: delete, restore, exclude, include and correction.
    /// Older snapshots have no value and keep their form (A12).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shot_edit: Option<bool>,
    pub discard: bool,
    pub discard_undo: bool,
}

/// Shot edit audit entry (FR-SES-006, FR-SES-011).
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AuditRecord {
    pub action: AuditAction,
    pub shot_id: u32,
    pub t_us: i64,
    pub applied_unix_ms: u128,
}

/// Where a shot decision came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundSource {
    Simulator,
    Camera,
    Audio,
}

/// One shot decision, accepted or rejected (docs/09 §5.3 `SoundEvent`,
/// A10: every rejection is visible with its reason).
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SoundEventView {
    pub id: u64,
    pub t_us: i64,
    pub source: SoundSource,
    pub accepted: bool,
    /// docs/09 §5.3 code (`paused`, `preview`, `not_aiming`, …).
    pub reason: Option<String>,
    pub message: String,
    pub shot_id: Option<u32>,
    /// Aim at the decision time, kept so the event can be promoted.
    pub x_mm: Option<f64>,
    pub y_mm: Option<f64>,
    #[serde(default)]
    pub pos_approx: bool,
    /// The interpolation record of the aim (docs/09 §7 step 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interp: Option<ShotInterp>,
    #[serde(default)]
    pub promoted: bool,
    /// Audio onset on the session clock (docs/16 `sound_event.t_onset_us`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t_onset_us: Option<i64>,
    /// The A/V offset of the decision, µs (docs/09 §6.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub av_offset_us: Option<i64>,
    /// Audio candidate id (the snippet id, docs/09 §8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate_id: Option<u64>,
    /// docs/09 §4 features of an audio candidate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features: Option<Value>,
    /// Fingerprint similarity (G6), when a fingerprint exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub similarity: Option<f64>,
    /// The live or dry label of an audio candidate (FR-SHOT-015).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire_kind: Option<oosst_core::audio::FireKind>,
    /// `dry` for a dry label, else the fire mode of the equipment profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire_mode: Option<oosst_core::audio::FireMode>,
    /// Similarity to the dry and to the live fingerprint, when they exist
    /// (FR-SHOT-005, FR-SHOT-010).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub similarity_dry: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub similarity_live: Option<f64>,
    /// The envelope window of an audio decision (FR-SHOT-010). The `sound`
    /// message and `sound_event.features_json` carry it. The session state
    /// does not, because 200 windows make each `state` message too large.
    #[serde(skip_serializing, default)]
    pub envelope: Option<SoundEnvelope>,
    /// The gate input of an audio decision, for a what-if replay
    /// (FR-SHOT-012). It stays in the memory of the session actor.
    #[serde(skip)]
    pub gate_input: Option<oosst_core::audio::RecordedGateInput>,
    /// The result of the gates for `gate_input` (`None` is accepted). The
    /// what-if replays an event only when its recorded reason is this
    /// reason (FR-SHOT-012).
    #[serde(skip)]
    pub gate_reason: Option<oosst_core::audio::RejectReason>,
}

/// The envelope window of an audio decision (FR-SHOT-010, docs/09 §5.3):
/// the `audio.env.v1` levels at 500 Hz from 250 ms before to 250 ms after
/// the onset.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SoundEnvelope {
    pub rate_hz: u32,
    /// Session time of the first value, µs.
    pub t0_us: Option<i64>,
    /// Linear full scale × 65535. A bin without a record is `null`.
    pub values: Vec<Option<u16>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EpisodeKind {
    Shot,
    NonShot,
}

/// A completed aiming episode (docs/16 §4.3 `episode`, FR-TRK-002/003).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct EpisodeView {
    pub id: u64,
    pub t_start_us: i64,
    pub t_end_us: i64,
    pub kind: EpisodeKind,
    pub shot_ids: Vec<u32>,
    pub valid_samples: u64,
    pub end_reason: EpisodeEndReason,
    /// Recorded while preview mode was on (docs/12 §2).
    pub preview: bool,
}

/// A closed phase that accepted shots, as instants of the session clock. A
/// shot counts for the phase at its shot time, also when its decision comes
/// after the end of the phase or of the session (Q-SES-3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosedPhase {
    pub from: Instant,
    pub until: Instant,
    pub target_id: String,
}

impl ClosedPhase {
    pub fn contains(&self, at: Instant) -> bool {
        self.from <= at && at < self.until
    }
}

/// The session fields that the input loop and the shot decider read each
/// input tick (NFR-REL-002, NFR-LAT-004). The actor sends this small copy,
/// not the whole snapshot: the copy of all shots grows with the session,
/// and the camera samples wait in the command queue of the actor while it
/// copies.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputView {
    /// The newest closed phase that accepted shots (Q-SES-3).
    pub closed: Option<ClosedPhase>,
    pub session_id: Option<String>,
    pub status: String,
    pub input_mode: String,
    pub target_id: String,
    pub preview: bool,
    /// The start of the current preview. `None`: the preview is off, or it
    /// is on since the creation of the session.
    pub preview_from: Option<Instant>,
    pub phase_accepts_shots: Option<bool>,
    /// The end of the newest rapid-fire window (FR-TRK-006).
    pub rapid_until: Option<Instant>,
    pub now_us: i64,
}

impl From<&Snapshot> for InputView {
    fn from(snapshot: &Snapshot) -> Self {
        Self {
            closed: None,
            session_id: snapshot.session_id.clone(),
            status: snapshot.status.clone(),
            input_mode: snapshot.input_mode.clone(),
            target_id: snapshot.target_id.clone(),
            preview: snapshot.preview,
            preview_from: None,
            phase_accepts_shots: snapshot.phase_accepts_shots,
            rapid_until: None,
            now_us: snapshot.now_us,
        }
    }
}

/// How long the camera and the microphone stay on after the end of a camera
/// session, for the decision of a last shot: the sound comes after its
/// onset, and the decision needs a frame after the shot (docs/09 §5.2).
const LAST_SHOT_TIME: Duration = Duration::from_millis(300);

impl InputView {
    /// True when the camera session needs its devices: it runs, or it
    /// ended not longer than [`LAST_SHOT_TIME`] ago. `open` is true while a
    /// sound waits for its decision.
    pub fn needs_devices(&self, open: bool, now: Instant) -> bool {
        self.input_mode == "camera"
            && match self.status.as_str() {
                "running" => true,
                "ended" => self.closed.as_ref().is_some_and(|phase| {
                    // An open decision has its own timeout.
                    now < phase.until + LAST_SHOT_TIME || open
                }),
                _ => false,
            }
    }

    /// True when a shot at `at` was in the current preview. A shot before
    /// the preview is a shot, also when its decision comes later (Q-SES-3).
    pub fn preview_at(&self, at: Instant) -> bool {
        self.preview && self.preview_from.is_none_or(|from| at >= from)
    }

    /// True when a shot at `at` was in a rapid-fire window (FR-TRK-006),
    /// also when its decision comes after the end of the window.
    pub fn rapid_fire_at(&self, at: Instant) -> bool {
        self.rapid_until.is_some_and(|until| at < until)
    }

    /// The closed phase of a shot at `at`, when that phase accepted shots.
    pub fn closed_at(&self, at: Instant) -> Option<&ClosedPhase> {
        self.closed.as_ref().filter(|phase| phase.contains(at))
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Snapshot {
    pub session_id: Option<String>,
    pub status: String,
    pub title: String,
    pub target_id: String,
    pub input_mode: String,
    /// Active session time, excluding pauses (FR-SES-010, from the core).
    pub elapsed_us: i64,
    /// The shot delay of a stored session set after the fact (FR-PAR-014);
    /// `None` uses the session settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_delay_us: Option<i64>,
    /// The shot delay of each fire kind of a stored session set after the
    /// fact (FR-PAR-014); `None` uses the session settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_delays_us: Option<ShotDelays>,
    /// The metric settings of the session, from its creation (FR-MET-002):
    /// a later change of the station settings does not change them. `None`
    /// in a session stored before 0.8.7.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metric_settings: Option<oosst_core::metrics::MetricSettings>,
    /// Shared rows: a copy of the snapshot copies pointers, and a changed
    /// shot gets a new allocation (`Arc::make_mut`), so the writer finds
    /// the changed rows by pointer (`shot-work-flat` D5, D6). The JSON is
    /// the same as of `Vec<ShotView>`.
    pub shots: Vec<Arc<ShotView>>,
    /// The number of earlier shots that a bounded `state` message leaves
    /// out (FR-NET-010, docs/17 §3.4). The full snapshot (REST, History)
    /// has 0.
    #[serde(default)]
    pub shots_offset: u32,
    /// The revision of the shot list (FR-NET-010). Each change of the shot
    /// list increments it and sends one `shot.*` message with the new
    /// value (`Actor::emit_shot`). A new session starts at 0.
    #[serde(default)]
    pub shots_revision: u64,
    /// Session zero offset Z added to simulated aims (docs/10 §4.6); camera
    /// sessions keep Z in the camera calibration instead.
    #[serde(default)]
    pub zero_x_mm: f64,
    #[serde(default)]
    pub zero_y_mm: f64,
    /// Audit log of shot placement corrections (FR-CAL-014).
    #[serde(default)]
    pub corrections: Vec<CorrectionRecord>,
    /// Session clock (µs since the session was created, A7): the time base
    /// of every `t_us`, including pauses.
    #[serde(default)]
    pub now_us: i64,
    #[serde(default)]
    pub preset_id: Option<String>,
    #[serde(default)]
    pub preset_name: Option<String>,
    #[serde(default)]
    pub phases: Vec<PhaseInfo>,
    /// Phase timer and windows (docs/17 §3.5 `timer`).
    #[serde(default)]
    pub timer: Option<TimerView>,
    /// Totals per kind, phase and series, ring counts and counters
    /// (FR-SCO-005, FR-SES-007, docs/12 §7).
    #[serde(default)]
    pub summary: Option<SessionSummary>,
    /// Informative final elimination points (FR-MOD-006): the match shot
    /// numbers after which the core emitted an elimination point. A client
    /// that connects late or reloads gets them here. The field is left out
    /// when it is empty, so stored snapshots keep their form (A12).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elimination_points: Vec<u32>,
    #[serde(default)]
    pub preview: bool,
    #[serde(default)]
    pub sighter: bool,
    /// The kind that a shot gets now, also in the phases of a match. The
    /// field is left out when the session accepts no shots, so stored
    /// snapshots keep their form (A12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_kind: Option<ShotKind>,
    #[serde(default)]
    pub actions: SessionActions,
    #[serde(default)]
    pub audit: Vec<AuditRecord>,
    /// The most recent shot decisions (bounded; counts are in `rejections`).
    #[serde(default)]
    pub sound_events: Vec<SoundEventView>,
    /// The number of earlier sound events that a bounded `state` message
    /// leaves out (FR-NET-011, docs/17 §3.4). The full snapshot has 0.
    #[serde(default)]
    pub sound_events_offset: u32,
    /// Rejected decisions per reason, engine and station gates (A10).
    #[serde(default)]
    pub rejections: BTreeMap<String, u32>,
    /// Shot episodes and stored non-shot episodes (FR-TRK-003).
    #[serde(default)]
    pub episodes: Vec<EpisodeView>,
    /// The number of earlier episodes that a bounded `state` message
    /// leaves out (FR-NET-011, docs/17 §3.4). The full snapshot has 0.
    #[serde(default)]
    pub episodes_offset: u32,
    /// Non-shot episodes shorter than `trace.trace_min_duration_ms`.
    #[serde(default)]
    pub episodes_discarded: u32,
    #[serde(default)]
    pub aiming_state: Option<AimingState>,
    /// The current phase accepts shots (G1 `phase_closed` when false);
    /// `None` without a session engine.
    #[serde(default)]
    pub phase_accepts_shots: Option<bool>,
    /// The open aiming episode (docs/17 §3.4).
    #[serde(default)]
    pub current_episode_id: Option<u64>,
    /// Effective projectile diameter (FR-SCO-006).
    #[serde(default)]
    pub projectile_mm: Option<f64>,
    /// Shooter, equipment profile and discipline of the session (FR-SES-001).
    #[serde(default)]
    pub shooter_id: Option<String>,
    /// The shooter name at the session start (FR-HUB-006). A later rename
    /// of the shooter does not change it.
    #[serde(default)]
    pub shooter_name: Option<String>,
    #[serde(default)]
    pub equipment_id: Option<String>,
    #[serde(default)]
    pub discipline_id: Option<String>,
    /// Fire mode of the session (FR-SHOT-015): the fire mode of its shots
    /// when all have the same one, `mixed` when they differ, `None`
    /// without a shot. The session actor derives it.
    #[serde(default)]
    pub fire_mode: Option<oosst_core::audio::SessionFireMode>,
    /// Discard commits at this session time unless undone (FR-SES-002).
    #[serde(default)]
    pub discard_at_us: Option<i64>,
    /// Audio snippets stored as attachments (FR-SHOT-009).
    #[serde(default)]
    pub snippets_stored: u32,
    /// Rejected-candidate snippets not stored: the 300-per-session cap
    /// (docs/09 §8, A10).
    #[serde(default)]
    pub snippets_capped: u32,
    /// Snippets dropped because their decision was not logged in time.
    #[serde(default)]
    pub snippets_dropped: u32,
    /// The target-swap break that runs now (FR-MOD-008); left out when no
    /// break runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_swap: Option<TargetSwapView>,
    /// `timer.skip` ended a target-swap break without a scale for the new
    /// target (FR-MOD-008, A10). Left out when it is 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub swap_skips_without_scale: u32,
    /// The library did not store the calibration profile of the new target
    /// at a target-swap break (FR-MOD-008, A10). Left out when it is 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub swap_profile_failures: u32,
    /// The faces of a session with a target swap, the first one first
    /// (docs/12 §3.4). Left out when the session has one face: its face is
    /// then `session.target_json`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<SessionFace>,
    /// The targets of all phases of the open session. The target library
    /// refuses a change or a delete of these targets (FR-SCO-008).
    #[serde(skip)]
    pub plan_targets: Vec<String>,
    /// The warnings of the session (A10). Left out when it is empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<SessionWarning>,
    /// The hole detection of the session (FR-CAL-013, A10). Left out
    /// without a result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hole_detection: Option<super::hole::HoleDetectionView>,
    /// Session notes, tags and conditions (FR-SES-008, docs/16 §4.3).
    /// Each one is left out when it is empty, so stored snapshots keep
    /// their form (A12).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub conditions: BTreeMap<String, String>,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde passes a reference.
fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// A face of a session with a target swap (docs/12 §3.4). It keeps the
/// document that scored the shots, so a later change of a custom target
/// does not change the stored session (A9).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SessionFace {
    pub target_id: String,
    /// Effective projectile diameter on this face (FR-SCO-006).
    pub projectile_mm: f64,
    /// The target document (docs/07 §3).
    pub target: Value,
}

/// A target-swap break (FR-MOD-008, docs/12 §3.4).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct TargetSwapView {
    pub from: String,
    pub to: String,
    /// The calibration profile of the equipment and the new target; `None`
    /// until it is stored, and in a session without equipment.
    pub profile_id: Option<String>,
    /// The new target has a scale: always in a simulator session, else
    /// when the selected camera has a calibration for the target. Confirm
    /// needs it.
    pub scale: bool,
}

/// A warning of the session (A10).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SessionWarning {
    /// `swap_without_scale`: `timer.skip` ended a target-swap break
    /// without a scale for the new target. `swap_profile_failed`: the
    /// library did not store the calibration profile of the new target.
    /// `av_drift`: the recoil of the live shots does not start with the
    /// shot sound (FR-SHOT-014).
    pub code: String,
    pub target_id: String,
    pub t_us: i64,
    pub message: String,
    /// `av_drift`: the median time from the shot sound to the recoil, µs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay_us: Option<i64>,
}

/// One applied shot placement correction (FR-CAL-011/014 audit entry).
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CorrectionRecord {
    pub shot_number: usize,
    pub scope: oosst_core::correction::CorrectionScope,
    pub dx_mm: f64,
    pub dy_mm: f64,
    /// Samples at or after this session time moved; `None` = whole session.
    pub from_us: Option<i64>,
    /// First repositioned shot.
    pub first_shot: usize,
    /// Session time when the correction was applied.
    pub applied_us: i64,
    pub applied_unix_ms: u128,
}

impl CorrectionRecord {
    /// The record as the core uses it for the zero of a shot.
    pub fn applied(&self) -> oosst_core::correction::AppliedCorrection {
        oosst_core::correction::AppliedCorrection {
            delta: oosst_core::AimPosition {
                x_mm: self.dx_mm,
                y_mm: self.dy_mm,
            },
            from_us: self.from_us,
            first_shot: self.first_shot,
            applied_us: self.applied_us,
        }
    }
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            session_id: None,
            status: "idle".to_owned(),
            title: String::new(),
            target_id: "issf_10m_air_pistol".to_owned(),
            input_mode: "simulator".to_owned(),
            elapsed_us: 0,
            shot_delay_us: None,
            shot_delays_us: None,
            metric_settings: None,
            shots: Vec::new(),
            shots_offset: 0,
            shots_revision: 0,
            zero_x_mm: 0.0,
            zero_y_mm: 0.0,
            corrections: Vec::new(),
            now_us: 0,
            preset_id: None,
            preset_name: None,
            phases: Vec::new(),
            timer: None,
            summary: None,
            elimination_points: Vec::new(),
            preview: false,
            sighter: false,
            shot_kind: None,
            actions: SessionActions::default(),
            audit: Vec::new(),
            sound_events: Vec::new(),
            sound_events_offset: 0,
            rejections: BTreeMap::new(),
            episodes: Vec::new(),
            episodes_offset: 0,
            episodes_discarded: 0,
            aiming_state: None,
            current_episode_id: None,
            phase_accepts_shots: None,
            projectile_mm: None,
            shooter_id: None,
            shooter_name: None,
            equipment_id: None,
            discipline_id: None,
            fire_mode: None,
            discard_at_us: None,
            snippets_stored: 0,
            snippets_capped: 0,
            snippets_dropped: 0,
            target_swap: None,
            swap_skips_without_scale: 0,
            swap_profile_failures: 0,
            faces: Vec::new(),
            plan_targets: Vec::new(),
            warnings: Vec::new(),
            hole_detection: None,
            notes: String::new(),
            tags: Vec::new(),
            conditions: BTreeMap::new(),
        }
    }
}

/// The number of shots in a `state` message, the `welcome` snapshot and
/// the `snapshot` reply (docs/17 §3.4 "the last 20 shots", FR-NET-010).
/// It is not a setting: no user sees it, and docs/17 gives the number.
pub const STATE_SHOTS: usize = 20;

/// The number of episodes and of sound events in a `state` message, the
/// `welcome` snapshot and the `snapshot` reply (FR-NET-011, docs/17 §3.4).
/// It is not a setting, for the same reason as `STATE_SHOTS`.
pub const STATE_EVENTS: usize = 20;

/// Puts a copy of the last `keep` entries of `list` in its place and
/// returns the full list and the number of entries left out.
fn take_last<T: Clone>(list: &mut Vec<T>, keep: usize) -> (Vec<T>, u32) {
    let all = std::mem::take(list);
    let start = all.len().saturating_sub(keep);
    *list = all[start..].to_vec();
    (all, u32::try_from(start).unwrap_or(u32::MAX))
}

impl Snapshot {
    /// The wire form of `state` as JSON text (FR-NET-010, FR-NET-011,
    /// design D1 and D2 of the OpenSpec change `state-bounded-lists`): the
    /// last `STATE_SHOTS` shots, the last `STATE_EVENTS` episodes and sound
    /// events, and their offsets. The full lists move out and back without
    /// a copy; only the last entries are copied. The snapshot keeps all
    /// entries. One serialization, no `Value` tree.
    pub fn wire_json(&mut self) -> std::sync::Arc<str> {
        let (shots, shots_offset) = take_last(&mut self.shots, STATE_SHOTS);
        let (episodes, episodes_offset) = take_last(&mut self.episodes, STATE_EVENTS);
        let (sound_events, sound_offset) = take_last(&mut self.sound_events, STATE_EVENTS);
        self.shots_offset = shots_offset;
        self.episodes_offset = episodes_offset;
        self.sound_events_offset = sound_offset;
        let text = serde_json::to_string(&*self).unwrap_or_else(|_| "null".to_owned());
        self.shots = shots;
        self.episodes = episodes;
        self.sound_events = sound_events;
        self.shots_offset = 0;
        self.episodes_offset = 0;
        self.sound_events_offset = 0;
        text.into()
    }

    /// `wire_json` as a `Value`, for the `welcome` of a station without a
    /// `state` message yet, and for tests.
    pub fn wire_value(&mut self) -> Value {
        serde_json::from_str(&self.wire_json()).unwrap_or(Value::Null)
    }

    /// Applies a metadata change (FR-SES-008). A field that the patch
    /// does not give keeps its value. The caller validates the patch.
    pub fn apply_meta(&mut self, patch: oosst_core::session::SessionMetaPatch) {
        if let Some(title) = patch.title {
            self.title = title;
        }
        if let Some(notes) = patch.notes {
            self.notes = notes;
        }
        if let Some(tags) = patch.tags {
            self.tags = tags;
        }
        if let Some(conditions) = patch.conditions {
            self.conditions = conditions;
        }
    }

    /// The metadata fields as JSON (`PATCH /api/v1/sessions/{id}`).
    pub fn meta_json(&self) -> Value {
        serde_json::json!({"id": self.session_id, "title": self.title, "notes": self.notes,
            "tags": self.tags, "conditions": self.conditions,
            "shooter_id": self.shooter_id, "shooter_name": self.shooter_name})
    }
}

pub fn unix_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis())
}

/// The previous shot of a shot at `t_us` for `interval_s`, with the core
/// rule (FR-MET-002, Q-MET-5): the live session and History use it.
pub fn previous_shot_us(shots: &[Arc<ShotView>], t_us: i64) -> Option<i64> {
    oosst_core::metrics::previous_shot_us(
        shots
            .iter()
            .map(|shot| (shot.t_us, shot.counts_in_results())),
        t_us,
    )
}

/// The shots as the core centre computation sees them (FR-MET-002, docs/11
/// §2.2): the series key is the (run, kind, series index) of the shot.
pub fn center_shots(shots: &[Arc<ShotView>]) -> Vec<oosst_core::metrics::CenterShot> {
    let mut series_keys: std::collections::BTreeMap<String, u32> = Default::default();
    shots
        .iter()
        .map(|shot| {
            let key = format!("{:?}|{:?}|{}", shot.run, shot.kind, shot.series_index);
            let next = series_keys.len() as u32;
            oosst_core::metrics::CenterShot {
                x_mm: shot.x_mm,
                y_mm: shot.y_mm,
                kind: shot.kind,
                series: *series_keys.entry(key).or_insert(next),
                valid: shot.counts_in_statistics(),
            }
        })
        .collect()
}
