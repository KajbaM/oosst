//! Configuration and per-frame output types of the tracker (FR-DET-007..010,
//! FR-TRK-001/002; docs/08 §3, §6, §8.1).

use super::aiming::{AimingConfig, AimingState, EpisodeEvent};
use super::types::{AimSample, Roi};
use crate::geometry::{AimTransform, InterpolationError, InterpolationLimits};
use crate::settings::{D1Settings, GateSettings, KalmanSettings, Settings, TrackingSettings};
use serde::{Deserialize, Serialize};

/// What the pipeline knows about the image scale (docs/10 §4.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ScaleHints {
    /// Expected black-disk radius, px (R_ref · s).
    pub r_expected: Option<f64>,
    /// `calibration.scale_mode = locked`: enables the radius gate; when
    /// false every sample carries `SCALE_UNLOCKED`.
    pub radius_locked: bool,
    /// Scale s in px/mm from any scale mode; enables the `v_max` term of
    /// the jump gate. `None` → only `gate.jump_pct` applies.
    pub px_per_mm: Option<f64>,
}

impl ScaleHints {
    /// The hints for a frame `width` px wide with the radius limits of the
    /// user (FR-DET-017). A recorded radius outside the limits is wrong for
    /// the disc that the user wants, so the tracker does not expect it: the
    /// samples get `SCALE_UNLOCKED`. The scale for the millimetres stays.
    pub fn with_limits(self, d1: &D1Settings, width: u32) -> Self {
        let outside = d1
            .manual_radius_px(width)
            .zip(self.r_expected)
            .is_some_and(|((r_min, r_max), r)| r < r_min || r > r_max);
        if outside {
            Self {
                r_expected: None,
                radius_locked: false,
                ..self
            }
        } else {
            self
        }
    }
}

/// Resolved tracker configuration (docs/08 §11, appendix A).
#[derive(Clone, Debug, PartialEq)]
pub struct TrackerConfig {
    pub gate: GateSettings,
    pub tracking: TrackingSettings,
    pub kf: KalmanSettings,
    pub limits: InterpolationLimits,
    pub aiming: AimingConfig,
    pub scale: ScaleHints,
    /// Nominal frame period, µs: timestamp repair and `auto` limits.
    pub frame_period_us: i64,
    /// When set, valid released samples get `x_mm`/`y_mm` (docs/10 §4.7).
    pub transform: Option<AimTransform>,
}

impl TrackerConfig {
    /// Builds the configuration from the settings (A3: no restated
    /// defaults). Fails only for a non-positive frame period.
    pub fn from_settings(
        settings: &Settings,
        frame_period_us: i64,
        scale: ScaleHints,
    ) -> Result<Self, InterpolationError> {
        let limits = InterpolationLimits::resolve(&settings.trace, frame_period_us)?;
        Ok(Self {
            gate: settings.gate.clone(),
            tracking: settings.tracking.clone(),
            kf: settings.kf.clone(),
            limits,
            aiming: AimingConfig::from_settings(
                &settings.tracking,
                &settings.trace,
                limits.gap_break_us,
            ),
            scale,
            frame_period_us,
            transform: None,
        })
    }

    pub(super) fn acquire_after_us(&self) -> i64 {
        i64::from(self.tracking.acquire_after_ms) * 1_000
    }
}

/// Search mode of one frame (FR-DET-007, docs/08 §3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchMode {
    #[default]
    Acquire,
    Track,
}

/// How the last frame was searched, for the debug overlay (docs/08 §8.2).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameReport {
    pub seq: u64,
    pub t_us: i64,
    pub mode: SearchMode,
    /// The ROI of the first search (full frame in acquire mode).
    pub roi: Roi,
    pub predicted: Option<(f64, f64)>,
    /// Track mode failed and the full frame was searched again.
    pub reacquired: bool,
}

/// A disc with a lower confidence is not a target (FR-DET-014, docs/08
/// §6.1): the noise and the light of blank paper give at most 0.02. A black
/// disc with 10 of 255 levels of contrast gives 0.08.
pub const FAINT_CONFIDENCE: f64 = 0.05;

/// Counters for diagnostics (A10, FR-DET-014). After [`Tracker::flush`],
/// `processed == valid + rejected + spikes`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackerCounters {
    pub processed: u64,
    pub valid: u64,
    /// Samples that failed a gate or had no candidate.
    pub rejected: u64,
    pub spikes: u64,
    /// Samples that are not valid between two valid samples at most
    /// `trace.trace_gap_ms` apart: the part of `rejected` and `spikes` while
    /// the gun is on the target (FR-TRK-005).
    #[serde(default)]
    pub lost_in_aim: u64,
    /// Per-reason counts (a sample may fail several gates).
    pub rej_confidence: u64,
    /// The part of `rej_confidence` with a confidence below
    /// [`FAINT_CONFIDENCE`]: the image has no target.
    #[serde(default)]
    pub rej_faint: u64,
    pub rej_radius: u64,
    pub rej_jump: u64,
    pub rej_no_candidate: u64,
    /// Candidates ignored because a coordinate was not finite (reported
    /// as `REJ_NO_CANDIDATE`).
    pub non_finite_candidates: u64,
    /// Frames missing from the sequence numbers (docs/08 §1).
    pub dropped_frames: u64,
    /// Sequence numbers that did not increase.
    pub seq_anomalies: u64,
    pub ts_repaired: u64,
    pub acquire_frames: u64,
    pub reacquire_attempts: u64,
    /// Full-frame searches for a better disc in track mode, and the changes
    /// to another disc (FR-TRK-008).
    #[serde(default)]
    pub rival_searches: u64,
    #[serde(default)]
    pub rival_changes: u64,
    /// Trace polyline segments started (docs/08 §6.3: every gap counted).
    pub segments: u64,
}

/// One released sample with its aiming-machine result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackedSample {
    pub sample: AimSample,
    /// Aiming state after the sample.
    pub state: AimingState,
    /// Valid and starts a new polyline segment: never join it to the
    /// previous point (docs/08 §6.3).
    pub segment_start: bool,
    /// Episode boundaries caused by this sample, in order end → start.
    pub ended: Option<EpisodeEvent>,
    pub started: Option<EpisodeEvent>,
    /// Set on a spike (docs/08 §6.2): the `seq` of the sample that
    /// [`Released::held`] gave as provisional one frame earlier. A live
    /// client without `display.spike_delay` must remove it (protocol
    /// `aim.retract`, docs/17). Implements FR-DET-009.
    pub retract_seq: Option<u64>,
    /// Valid, and joins the previous valid sample across one or more
    /// frames without a valid sample, within `interp_max` (docs/08 §6.3).
    /// Metrics interpolate this gap; the live and replay views draw the
    /// join dashed (`display.show_interpolated`). Implements FR-DET-010.
    pub interpolated_join: bool,
}

/// Samples released by one call: zero, one or two, in stream order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Released {
    items: [Option<TrackedSample>; 2],
    /// The valid sample that the tracker holds for look-ahead after this
    /// call (docs/08 §6.2), with `x_mm`/`y_mm` set. It is provisional: the
    /// next call releases it, or releases it as a spike with
    /// [`TrackedSample::retract_seq`]. A client with `display.spike_delay`
    /// off can draw it at once. Implements FR-DET-009.
    pub held: Option<AimSample>,
    /// The [`TrackedSample::interpolated_join`] that the held sample will
    /// have when the next call releases it as valid (FR-DET-010). A live
    /// client draws the provisional join as the classified one.
    pub held_interpolated_join: bool,
}

impl Released {
    pub(super) fn push(&mut self, item: TrackedSample) {
        if let Some(slot) = self.items.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(item);
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &TrackedSample> {
        self.items.iter().flatten()
    }

    pub fn len(&self) -> usize {
        self.iter().count()
    }

    pub fn is_empty(&self) -> bool {
        self.items[0].is_none()
    }
}

/// Fills `x_mm`/`y_mm` of a valid sample through the calibrated transform
/// (FR-CAL-001, docs/08 §8.1, docs/10 §4.7); NaN when the sample is not
/// valid or the transform rejects it.
pub fn fill_mm(sample: &mut AimSample, transform: &AimTransform) {
    let aim = sample
        .is_valid()
        .then(|| transform.raw_to_aim(f64::from(sample.u_px), f64::from(sample.v_px)))
        .and_then(Result::ok);
    (sample.x_mm, sample.y_mm) = match aim {
        Some(aim) => (aim.x_mm as f32, aim.y_mm as f32),
        None => (f32::NAN, f32::NAN),
    };
}
