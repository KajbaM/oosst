//! Roll step of the calibration wizard (FR-CAL-005, docs/10 §6.4).
//!
//! 1. The user holds still, sweeps the muzzle horizontally left and right
//!    for 3–5 s, and holds still again. The step sets φ from the principal
//!    axis of the a_cam samples of the sweep, folded into (−45°, 45°].
//! 2. The user does the same with a vertical sweep. After the roll
//!    correction by φ, its principal axis must be within 90° ± 5°. If it is
//!    not, the step rejects the result and asks the user to do the step
//!    again (docs/21 Q-CAL-1).
//!
//! A sweep is the motion between two still periods: the target centre
//! moves by at least [`MOVE_MIN_PX`] and then stays within
//! [`SWEEP_STILL_PX`] for [`SWEEP_STILL_US`]. A motion shorter than
//! [`SWEEP_MIN_US`] is not a sweep, for example the move from the end of
//! the horizontal sweep to the start of the vertical sweep. The step
//! ignores it.

use super::{WizardSample, MOVE_MIN_PX, STILL_FRACTION};
use crate::geometry::{
    apply_roll, principal_axis_deg, roll_from_horizontal_sweep, vertical_sweep_ok, AimPosition,
    AimTransform,
};
use serde::Serialize;
use std::collections::VecDeque;

/// Time that the target centre must stay still before and after a sweep,
/// µs.
pub const SWEEP_STILL_US: i64 = 500_000;
/// Largest spread of the still samples, oriented px.
pub const SWEEP_STILL_PX: f64 = STILL_FRACTION * MOVE_MIN_PX;
/// Shortest sweep, µs (docs/10 §6.4: 3–5 s).
pub const SWEEP_MIN_US: i64 = 3_000_000;

/// The advice of a rejected vertical verification (FR-CAL-005).
pub const REPEAT_ADVICE: &str = "The vertical sweep is not within 90° ± 5°. \
Do the step again. Keep the gun level in the horizontal sweep and vertical in the vertical sweep.";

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

/// Finds one sweep in a stream of a_cam samples.
#[derive(Clone, Debug, Default)]
struct Sweep {
    points: Vec<AimPosition>,
    recent: VecDeque<(i64, AimPosition)>,
    moved_at: Option<i64>,
}

impl Sweep {
    /// Adds one sample. Returns the samples of the sweep when it ends.
    fn feed(&mut self, t_us: i64, point: AimPosition) -> Option<Vec<AimPosition>> {
        let distance =
            |a: &AimPosition, b: &AimPosition| libm::hypot(a.x_mm - b.x_mm, a.y_mm - b.y_mm);
        self.points.push(point);
        self.recent.push_back((t_us, point));
        while self
            .recent
            .front()
            .is_some_and(|(first, _)| *first < t_us - SWEEP_STILL_US)
        {
            self.recent.pop_front();
        }
        if self.moved_at.is_none() && distance(&point, &self.points[0]) >= MOVE_MIN_PX {
            self.moved_at = Some(t_us);
        }
        let still_from = self.recent.front().map_or(t_us, |(first, _)| *first);
        let covered = t_us - still_from >= SWEEP_STILL_US * 9 / 10;
        let still = covered
            && self
                .recent
                .iter()
                .all(|(_, other)| distance(other, &point) <= SWEEP_STILL_PX);
        let moved_at = self.moved_at?;
        if !still {
            return None;
        }
        if still_from - moved_at >= SWEEP_MIN_US {
            return Some(std::mem::take(self).points);
        }
        // A short motion: the still period starts a new sweep.
        self.points = self.recent.iter().map(|(_, p)| *p).collect();
        self.moved_at = None;
        None
    }
}

/// The state of the roll step.
#[derive(Clone, Debug)]
pub struct RollStep {
    phase: RollPhase,
    sweep: Sweep,
    result: Option<RollResult>,
}

impl Default for RollStep {
    fn default() -> Self {
        Self {
            phase: RollPhase::Horizontal,
            sweep: Sweep::default(),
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
        if self.phase == RollPhase::Done {
            return false;
        }
        let Ok(point) = camera.raw_to_aim(sample.raw_u_px, sample.raw_v_px) else {
            return false;
        };
        let Some(points) = self.sweep.feed(sample.t_us, point) else {
            return true;
        };
        match (self.phase, &mut self.result) {
            (RollPhase::Horizontal, _) => {
                // A sweep without a direction is not a sweep.
                if let Ok(roll_deg) = roll_from_horizontal_sweep(&points) {
                    self.result = Some(RollResult {
                        roll_deg,
                        horizontal_samples: points.len(),
                        vertical_axis_deg: None,
                        vertical_samples: 0,
                        vertical_ok: None,
                        warning: None,
                    });
                    self.phase = RollPhase::Vertical;
                }
            }
            (RollPhase::Vertical, Some(result)) => {
                let corrected: Vec<AimPosition> = points
                    .iter()
                    .map(|a| apply_roll(*a, result.roll_deg))
                    .collect();
                if let (Ok(axis), Ok(ok)) = (
                    principal_axis_deg(&corrected),
                    vertical_sweep_ok(&points, result.roll_deg),
                ) {
                    result.vertical_axis_deg = Some(axis);
                    result.vertical_samples = points.len();
                    result.vertical_ok = Some(ok);
                    result.warning = (!ok).then_some(REPEAT_ADVICE);
                    self.phase = RollPhase::Done;
                }
            }
            _ => {}
        }
        true
    }
}
