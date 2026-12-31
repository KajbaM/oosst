//! A shot of the session snapshot: its values, its delays and the way its
//! position was found.

use oosst_core::session::{Shot, ShotKind, ShotStatus};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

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
