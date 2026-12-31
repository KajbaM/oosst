//! Scale-lock step of the calibration wizard (FR-CAL-004, docs/10 §6.3).
//!
//! The user aims steadily at the target, with the circle fully inside the
//! frame. The step collects the black-disk radius of the valid detections.
//! When it has at least [`SCALE_LOCK_MIN_SAMPLES`] detections over at least
//! [`SCALE_LOCK_MIN_US`], it sets `s_locked = median(r) / R_ref` and
//! reports the spread IQR(r) / median(r). A spread above 2 % gives a
//! warning with advice. The warning does not block the result. The step
//! then continues to measure: a later window with a smaller spread replaces
//! the result. So a gun that comes up during the first second needs no
//! second try.
//!
//! A trigger replaces the result with a snapshot of the last samples before
//! the shot sound (FR-CAL-017), with the same two minimum values.

use super::{WizardSample, TRIGGER_HISTORY_US, TRIGGER_MAX_GAP_US};
use crate::geometry::{scale_lock, ScaleLockReport, SCALE_LOCK_MIN_SAMPLES, SCALE_LOCK_MIN_US};
use serde::Serialize;
use std::collections::VecDeque;

/// The advice of an unstable scale lock (FR-CAL-004).
pub const UNSTABLE_ADVICE: &str = "Unstable detection: the spread of the radius is more than 2 %. \
Hold the gun still on the target, or improve the lighting or the focus. The step continues to measure.";

/// The result of the step.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ScaleLockResult {
    #[serde(flatten)]
    pub report: ScaleLockReport,
    /// Time from the first to the last detection, µs.
    pub duration_us: i64,
    /// [`UNSTABLE_ADVICE`] when the spread is more than 2 %.
    pub warning: Option<&'static str>,
    /// Black-disk diameter, 2 × median radius, px.
    pub diameter_px: f64,
    /// The diameter is at least 60 px (NFR-ACC-003).
    pub in_range: bool,
}

/// The state of the scale-lock step.
#[derive(Clone, Debug, Default)]
pub struct ScaleLockStep {
    first_us: Option<i64>,
    radii_px: Vec<f64>,
    result: Option<ScaleLockResult>,
    /// Time of the last measurement, µs.
    measured_us: i64,
    /// The time and the radius of the last detections, for the snapshot.
    recent: VecDeque<(i64, f64)>,
}

impl ScaleLockStep {
    pub fn result(&self) -> Option<&ScaleLockResult> {
        self.result.as_ref()
    }

    /// Adds one detection. Returns true when the step used it: the radius
    /// is valid and the step has no stable result yet.
    pub fn feed(&mut self, sample: WizardSample, black_diameter_mm: f64) -> bool {
        if !sample.r_px.is_finite() || sample.r_px <= 0.0 {
            return false;
        }
        self.recent.push_back((sample.t_us, sample.r_px));
        while self
            .recent
            .front()
            .is_some_and(|&(t_us, _)| sample.t_us - t_us > TRIGGER_HISTORY_US)
        {
            self.recent.pop_front();
        }
        if let Some(result) = &self.result {
            if result.report.stable {
                return false;
            }
            if sample.t_us - self.measured_us >= SCALE_LOCK_MIN_US {
                self.measured_us = sample.t_us;
                let spread = result.report.spread;
                if let Some(newer) = self
                    .newest(sample.t_us, black_diameter_mm)
                    .filter(|newer| newer.report.spread < spread)
                {
                    self.result = Some(newer);
                }
            }
            return true;
        }
        let first_us = *self.first_us.get_or_insert(sample.t_us);
        self.radii_px.push(sample.r_px);
        let duration_us = sample.t_us - first_us;
        if self.radii_px.len() >= SCALE_LOCK_MIN_SAMPLES && duration_us >= SCALE_LOCK_MIN_US {
            self.result = measure(&self.radii_px, black_diameter_mm, duration_us);
            self.measured_us = sample.t_us;
        }
        true
    }

    /// Measures the last detections before `t_us`. Returns false, and keeps
    /// the result, when they are not sufficient.
    pub fn snapshot(&mut self, t_us: i64, black_diameter_mm: f64) -> bool {
        let result = self.newest(t_us, black_diameter_mm);
        let measured = result.is_some();
        if measured {
            self.result = result;
        }
        measured
    }

    /// The result of the newest detections before `t_us` that follow each
    /// other without a gap, as many as both minimum values need.
    fn newest(&self, t_us: i64, black_diameter_mm: f64) -> Option<ScaleLockResult> {
        let mut radii_px = Vec::with_capacity(SCALE_LOCK_MIN_SAMPLES);
        let (mut newest_us, mut before_us) = (None, t_us);
        for &(sample_us, r_px) in self.recent.iter().rev() {
            if sample_us > t_us {
                continue;
            }
            if before_us - sample_us > TRIGGER_MAX_GAP_US {
                return None;
            }
            before_us = sample_us;
            radii_px.push(r_px);
            let duration_us = *newest_us.get_or_insert(sample_us) - sample_us;
            if radii_px.len() >= SCALE_LOCK_MIN_SAMPLES && duration_us >= SCALE_LOCK_MIN_US {
                return measure(&radii_px, black_diameter_mm, duration_us);
            }
        }
        None
    }
}

/// The result for the radii. An invalid target diameter gives no result.
fn measure(radii_px: &[f64], black_diameter_mm: f64, duration_us: i64) -> Option<ScaleLockResult> {
    let report = scale_lock(radii_px, black_diameter_mm).ok()?;
    let diameter_px = 2.0 * report.median_r_px;
    Some(ScaleLockResult {
        warning: (!report.stable).then_some(UNSTABLE_ADVICE),
        diameter_px,
        in_range: crate::vision::quality::in_setup_range(diameter_px),
        report,
        duration_us,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed_radius(radius: f64) -> ScaleLockResult {
        let mut step = ScaleLockStep::default();
        for index in 0..120_i64 {
            step.feed(
                WizardSample {
                    t_us: index * 10_000,
                    raw_u_px: 320.0,
                    raw_v_px: 240.0,
                    r_px: radius,
                },
                59.5,
            );
        }
        step.result().cloned().expect("result")
    }

    /// The gun comes up during the first second: the radius is not steady.
    #[test]
    fn fr_cal_004_an_unstable_result_is_measured_again() {
        let mut step = ScaleLockStep::default();
        let mut feed = |from: i64, to: i64, radius: &dyn Fn(i64) -> f64| {
            let used = (from..to)
                .map(|index| {
                    let sample = WizardSample {
                        t_us: index * 10_000,
                        raw_u_px: 320.0,
                        raw_v_px: 240.0,
                        r_px: radius(index),
                    };
                    step.feed(sample, 59.5)
                })
                .filter(|used| *used)
                .count();
            (used, step.result().cloned().expect("result"))
        };
        let noisy = |index: i64| 50.0 + (index % 11) as f64 - 5.0;
        let (_, first) = feed(0, 150, &noisy);
        assert!(first.warning.is_some(), "{first:?}");
        // A steady hold: the next window replaces the result.
        let (_, steady) = feed(150, 400, &|_| 48.0);
        assert!(steady.report.stable && steady.warning.is_none());
        assert_eq!(steady.report.median_r_px, 48.0);
        // A stable result stays, also with a radius that changes later.
        let (used, last) = feed(400, 800, &noisy);
        assert_eq!((used, last), (0, steady));
    }

    #[test]
    fn nfr_acc_003_scale_lock_reports_the_diameter_and_the_minimum() {
        let inside = feed_radius(50.0);
        assert_eq!(inside.diameter_px, 100.0);
        assert!(inside.in_range);
        assert!(!feed_radius(29.0).in_range);
        assert!(feed_radius(30.0).in_range);
        assert!(feed_radius(169.5).in_range, "no upper limit");
    }
}
