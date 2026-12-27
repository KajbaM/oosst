//! Roll step of the calibration wizard (FR-CAL-005, docs/10 §6.4).
//!
//! 1. The user sweeps the muzzle horizontally left and right. The step sets
//!    φ from the principal axis of the a_cam samples of the sweep, folded
//!    into (−45°, 45°].
//! 2. The user does the same with a vertical sweep. After the roll
//!    correction by φ, its principal axis must be within 90° ± 5°. If it is
//!    not, the step rejects the result, but it continues to measure: a
//!    later correct vertical sweep replaces the rejected one (docs/21
//!    Q-CAL-1).
//!
//! A sweep is a motion along one line in the last [`SWEEP_WINDOW_US`]: it
//! is long enough for the black disc ([`SWEEP_MIN_RADII`]), it is narrow
//! ([`SWEEP_MIN_RATIO`]), it goes back at least one time, and all this stays
//! true for [`SWEEP_HOLD_US`]. The user does not have to hold the gun still:
//! the sway of a free hand is much larger than the noise of a camera.

use super::WizardSample;
use crate::geometry::{
    apply_roll, principal_axis_deg, roll_from_horizontal_sweep, vertical_sweep_ok, AimPosition,
    AimTransform,
};
use serde::Serialize;
use std::collections::VecDeque;

/// The samples of a sweep are not older than this time, µs.
pub const SWEEP_WINDOW_US: i64 = 4_000_000;
/// Shortest time of the samples of a sweep, µs (docs/10 §6.4: 3–5 s).
pub const SWEEP_MIN_US: i64 = 3_000_000;
/// Time that a motion must stay a sweep before the step uses it, µs.
pub const SWEEP_HOLD_US: i64 = 1_000_000;
/// The same time for a vertical sweep with a wrong direction, µs.
pub const SWEEP_REJECT_US: i64 = 1_500_000;
/// Time between the two sweeps, µs. The user reads the next instruction,
/// so the step does not use these samples.
pub const SWEEP_PAUSE_US: i64 = 3_000_000;
/// Smallest standard deviation along the sweep, in radii of the black disc.
pub const SWEEP_MIN_RADII: f64 = 0.5;
/// Smallest ratio of the standard deviations along and across the sweep.
pub const SWEEP_MIN_RATIO: f64 = 3.0;
/// A turn counts when the motion passes this distance on the two sides of
/// the centre, in standard deviations.
const TURN_SIGMAS: f64 = 0.7;
/// Period of the evaluation, µs. The result does not need each frame.
const EVALUATE_US: i64 = 50_000;

/// The advice of a rejected vertical verification (FR-CAL-005).
pub const REPEAT_ADVICE: &str = "The vertical sweep is not within 90° ± 5°. \
Continue with a vertical sweep, or do the step again. \
Keep the gun level in the horizontal sweep and vertical in the vertical sweep.";

/// The sweep that the step waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RollPhase {
    Horizontal,
    Vertical,
    Done,
}

/// The result of the step.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RollResult {
    /// φ from the horizontal sweep, degrees, in (−45°, 45°].
    pub roll_deg: f64,
    pub horizontal_samples: usize,
    /// Principal axis of the vertical sweep after the roll correction,
    /// degrees, in (−90°, 90°]. `None` until the vertical sweep ends.
    pub vertical_axis_deg: Option<f64>,
    pub vertical_samples: usize,
    /// The vertical axis is within 90° ± 5°. `None` until the vertical
    /// sweep ends.
    pub vertical_ok: Option<bool>,
    /// [`REPEAT_ADVICE`] when the vertical verification fails.
    pub warning: Option<&'static str>,
}

/// True when the points are a motion along one line that goes back at least
/// one time. `radius_px` is the radius of the black disc.
fn is_sweep(points: &[AimPosition], radius_px: f64) -> bool {
    let Ok(axis_deg) = principal_axis_deg(points) else {
        return false;
    };
    let count = points.len() as f64;
    let mean_x = points.iter().map(|a| a.x_mm).sum::<f64>() / count;
    let mean_y = points.iter().map(|a| a.y_mm).sum::<f64>() / count;
    let (sin, cos) = libm::sincos(axis_deg.to_radians());
    let along = |a: &AimPosition| (a.x_mm - mean_x) * cos + (a.y_mm - mean_y) * sin;
    let across = |a: &AimPosition| (a.y_mm - mean_y) * cos - (a.x_mm - mean_x) * sin;
    let sigma = |distance: &dyn Fn(&AimPosition) -> f64| {
        libm::sqrt(
            points
                .iter()
                .map(|a| distance(a) * distance(a))
                .sum::<f64>()
                / count,
        )
    };
    let (length, width) = (sigma(&along), sigma(&across));
    if length < SWEEP_MIN_RADII * radius_px || length < SWEEP_MIN_RATIO * width {
        return false;
    }
    let mut sides = points
        .iter()
        .map(&along)
        .filter(|distance| distance.abs() > TURN_SIGMAS * length)
        .map(|distance| distance > 0.0);
    let Some(mut side) = sides.next() else {
        return false;
    };
    let mut passes = 0;
    for next in sides {
        passes += usize::from(next != side);
        side = next;
    }
    // One pass goes to the other side; the second pass comes back.
    passes >= 2
}

/// The state of the roll step.
#[derive(Clone, Debug)]
pub struct RollStep {
    phase: RollPhase,
    recent: VecDeque<(i64, AimPosition)>,
    /// Samples before this time belong to the change between the sweeps.
    from_us: Option<i64>,
    evaluated_us: Option<i64>,
    /// The kind of the current sweep and its start: the horizontal sweep
    /// and a correct vertical sweep are `true`.
    since: Option<(bool, i64)>,
    result: Option<RollResult>,
}

impl Default for RollStep {
    fn default() -> Self {
        Self {
            phase: RollPhase::Horizontal,
            recent: VecDeque::new(),
            from_us: None,
            evaluated_us: None,
            since: None,
            result: None,
        }
    }
}

impl RollStep {
    pub fn phase(&self) -> RollPhase {
        self.phase
    }

    pub fn result(&self) -> Option<&RollResult> {
        self.result.as_ref()
    }

    /// Adds one detection. `camera` maps a raw centre to a_cam: the
    /// transform of the accepted parameters with scale 1, no roll and no
    /// zero. Returns true when the step used the detection.
    pub fn feed(&mut self, sample: WizardSample, camera: &AimTransform) -> bool {
        let verified = self.result.as_ref().and_then(|result| result.vertical_ok);
        if verified == Some(true) {
            return false;
        }
        let Ok(point) = camera.raw_to_aim(sample.raw_u_px, sample.raw_v_px) else {
            return false;
        };
        let t_us = sample.t_us;
        if self.from_us.is_some_and(|from_us| t_us < from_us) {
            return true;
        }
        self.recent.push_back((t_us, point));
        while self
            .recent
            .front()
            .is_some_and(|(first, _)| *first < t_us - SWEEP_WINDOW_US)
        {
            self.recent.pop_front();
        }
        let covered = self
            .recent
            .front()
            .is_some_and(|(first, _)| t_us - first >= SWEEP_MIN_US);
        let due = self
            .evaluated_us
            .is_none_or(|last| t_us - last >= EVALUATE_US);
        if covered && due {
            self.evaluated_us = Some(t_us);
            self.evaluate(t_us, sample.r_px);
        }
        true
    }

    /// Looks for a sweep in the recent samples.
    fn evaluate(&mut self, t_us: i64, radius_px: f64) {
        let points: Vec<AimPosition> = self.recent.iter().map(|(_, a)| *a).collect();
        if !is_sweep(&points, radius_px) {
            self.since = None;
            return;
        }
        let good = match &self.result {
            None => true,
            Some(result) => vertical_sweep_ok(&points, result.roll_deg).unwrap_or(false),
        };
        let start_us = match self.since {
            Some((kind, start_us)) if kind == good => start_us,
            _ => t_us,
        };
        self.since = Some((good, start_us));
        let hold_us = if good { SWEEP_HOLD_US } else { SWEEP_REJECT_US };
        if t_us - start_us < hold_us {
            return;
        }
        match &mut self.result {
            None => {
                let Ok(roll_deg) = roll_from_horizontal_sweep(&points) else {
                    return;
                };
                self.result = Some(RollResult {
                    roll_deg,
                    horizontal_samples: points.len(),
                    vertical_axis_deg: None,
                    vertical_samples: 0,
                    vertical_ok: None,
                    warning: None,
                });
                self.phase = RollPhase::Vertical;
                self.recent.clear();
                self.since = None;
                self.from_us = Some(t_us + SWEEP_PAUSE_US);
            }
            Some(result) => {
                let corrected: Vec<AimPosition> = points
                    .iter()
                    .map(|a| apply_roll(*a, result.roll_deg))
                    .collect();
                let Ok(axis) = principal_axis_deg(&corrected) else {
                    return;
                };
                result.vertical_axis_deg = Some(axis);
                result.vertical_samples = points.len();
                result.vertical_ok = Some(good);
                result.warning = (!good).then_some(REPEAT_ADVICE);
                self.phase = RollPhase::Done;
            }
        }
    }
}
