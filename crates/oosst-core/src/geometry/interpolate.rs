//! Shot time and shot position by interpolation at t_shot (FR-SHOT-007,
//! FR-SHOT-008, docs/09 §6.1, §7).

use super::recoil::position_before_recoil;
use super::transform::{AimPosition, TransformError};
use crate::settings::{AutoOr, TraceSettings};
use std::fmt;

/// Linear interpolation between two aim points at `offset_us` into an
/// interval of `interval_us` (FR-SHOT-008, docs/09 §7).
pub fn interpolate_aim(
    before: &AimPosition,
    after: &AimPosition,
    offset_us: u64,
    interval_us: u64,
) -> Result<AimPosition, TransformError> {
    if interval_us == 0
        || offset_us > interval_us
        || !before.x_mm.is_finite()
        || !before.y_mm.is_finite()
        || !after.x_mm.is_finite()
        || !after.y_mm.is_finite()
    {
        return Err(TransformError::InvalidCoordinate);
    }
    let fraction = offset_us as f64 / interval_us as f64;
    Ok(AimPosition {
        x_mm: before.x_mm + (after.x_mm - before.x_mm) * fraction,
        y_mm: before.y_mm + (after.y_mm - before.y_mm) * fraction,
    })
}

/// Shot time `t_shot = t_onset + av_offset_us + shot_delay_us[fire_mode]`
/// (FR-SHOT-007, docs/09 §6.1). Saturates instead of overflowing.
pub fn shot_time_us(t_onset_us: i64, av_offset_us: i64, shot_delay_us: i64) -> i64 {
    t_onset_us
        .saturating_add(av_offset_us)
        .saturating_add(shot_delay_us)
}

/// Lower bound of the `auto` gap break, µs (appendix A `trace.gap_break_ms`).
const GAP_BREAK_AUTO_MIN_US: i64 = 40_000;

/// The largest age of the last valid sample that gives the position of a
/// shot while the camera gives no frames, µs (FR-SHOT-017, Q-SHOT-16).
pub const MISSING_FRAMES_MAX_US: i64 = 250_000;

/// Errors of shot-position interpolation (FR-SHOT-008).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpolationError {
    /// The frame period used to resolve `auto` limits is not positive.
    InvalidFramePeriod,
    /// Samples are not in non-decreasing time order.
    UnsortedSamples,
    /// A sample coordinate is not finite.
    InvalidCoordinate,
}

impl fmt::Display for InterpolationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidFramePeriod => "frame period must be positive",
            Self::UnsortedSamples => "samples must be sorted by time",
            Self::InvalidCoordinate => "sample coordinate is not finite",
        })
    }
}

/// Resolved `trace.gap_break_ms` and `trace.interp_max_ms` in µs
/// (FR-SHOT-008, docs/09 §7, appendix A).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InterpolationLimits {
    pub gap_break_us: i64,
    pub interp_max_us: i64,
}

impl InterpolationLimits {
    /// Resolves `auto`: gap break = max(40 ms, 3.5 × frame period), interp max
    /// = 2.5 × frame period (appendix A). Fractional µs are truncated.
    pub fn resolve(
        trace: &TraceSettings,
        frame_period_us: i64,
    ) -> Result<Self, InterpolationError> {
        if frame_period_us <= 0 {
            return Err(InterpolationError::InvalidFramePeriod);
        }
        let explicit = |value: u32| i64::from(value) * 1_000;
        Ok(Self {
            gap_break_us: match trace.gap_break_ms {
                AutoOr::Auto => GAP_BREAK_AUTO_MIN_US.max(frame_period_us.saturating_mul(7) / 2),
                AutoOr::Value(ms) => explicit(ms),
            },
            interp_max_us: match trace.interp_max_ms {
                AutoOr::Auto => frame_period_us.saturating_mul(5) / 2,
                AutoOr::Value(ms) => explicit(ms),
            },
        })
    }
}

/// A valid aim sample: sequence number, session time and position. Per
/// docs/09 §7 the position is the raw detection (u, v), transformed after
/// interpolation; any 2-D coordinate works.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimedSample {
    pub seq: u64,
    pub t_us: i64,
    pub x: f64,
    pub y: f64,
}

/// Outcome of shot-position interpolation (FR-SHOT-008, docs/09 §7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShotPosition {
    /// Normal case: bracketing samples within `gap_break`. `weight` is
    /// `(t_shot − t_a)/(t_b − t_a)`; a sample at t_shot gives weight 0 and
    /// `before_seq == after_seq`. When the frame after the shot shows the
    /// recoil, both samples are before the shot and `weight` is at least 1
    /// (FR-SHOT-016).
    Interpolated {
        x: f64,
        y: f64,
        before_seq: u64,
        after_seq: u64,
        weight: f64,
    },
    /// Gap or one-sided edge: nearest sample within `interp_max` (`pos_approx`).
    Approx { x: f64, y: f64, seq: u64 },
    /// No valid sample within `interp_max` (`unscored`).
    Unscored,
}

/// Finds the shot position at `t_shot_us` from time-sorted valid samples
/// (FR-SHOT-008, docs/09 §7). A tie for the nearest sample picks the earlier.
/// `recoil_scale` turns on the recoil correction (FR-SHOT-016): when the
/// sample after the shot shows a sudden movement, the position is on the
/// path of the samples before the shot. Its value is the number of sample
/// units in one nominal mm: the scale of the image for raw detections.
pub fn shot_position(
    samples: &[TimedSample],
    t_shot_us: i64,
    limits: InterpolationLimits,
    recoil_scale: Option<f64>,
) -> Result<ShotPosition, InterpolationError> {
    if samples.windows(2).any(|pair| pair[1].t_us < pair[0].t_us) {
        return Err(InterpolationError::UnsortedSamples);
    }
    if samples.iter().any(|s| !s.x.is_finite() || !s.y.is_finite()) {
        return Err(InterpolationError::InvalidCoordinate);
    }
    let split = samples.partition_point(|s| s.t_us <= t_shot_us);
    let before = split.checked_sub(1).map(|index| samples[index]);
    let after = samples.get(split).copied();
    if let Some(a) = before.filter(|a| a.t_us == t_shot_us) {
        return Ok(ShotPosition::Interpolated {
            x: a.x,
            y: a.y,
            before_seq: a.seq,
            after_seq: a.seq,
            weight: 0.0,
        });
    }
    if let (Some(a), Some(b)) = (before, after) {
        let span = b.t_us.abs_diff(a.t_us);
        if i64::try_from(span).is_ok_and(|span| span <= limits.gap_break_us) {
            let recoil_free = recoil_scale.and_then(|units_per_mm| {
                position_before_recoil(
                    &samples[..split],
                    &b,
                    t_shot_us,
                    limits.gap_break_us,
                    units_per_mm,
                )
            });
            if let Some(position) = recoil_free {
                return Ok(position);
            }
            let weight = t_shot_us.abs_diff(a.t_us) as f64 / span as f64;
            return Ok(ShotPosition::Interpolated {
                x: a.x + (b.x - a.x) * weight,
                y: a.y + (b.y - a.y) * weight,
                before_seq: a.seq,
                after_seq: b.seq,
                weight,
            });
        }
    }
    let nearest = match (before, after) {
        (Some(a), Some(b)) if b.t_us.abs_diff(t_shot_us) < t_shot_us.abs_diff(a.t_us) => Some(b),
        (Some(a), _) => Some(a),
        (None, b) => b,
    };
    Ok(match nearest {
        Some(s)
            if i64::try_from(s.t_us.abs_diff(t_shot_us))
                .is_ok_and(|distance| distance <= limits.interp_max_us) =>
        {
            ShotPosition::Approx {
                x: s.x,
                y: s.y,
                seq: s.seq,
            }
        }
        _ => ShotPosition::Unscored,
    })
}

/// The position of a shot that [`shot_position`] gives as `Unscored`, when
/// the camera gave no frame at the shot (FR-SHOT-017, docs/09 §7).
///
/// The position is the last valid sample before the shot, at most
/// [`MISSING_FRAMES_MAX_US`] old. The sample after the gap is not used,
/// because it can show the recoil. `frames_us` has the times of all frames.
/// A frame between the sample and the shot shows that the target was not
/// visible: then there is no position. Both lists are sorted by time.
pub fn position_without_frames(
    samples: &[TimedSample],
    frames_us: &[i64],
    t_shot_us: i64,
) -> Option<ShotPosition> {
    let split = samples.partition_point(|s| s.t_us <= t_shot_us);
    let last = samples[..split].last()?;
    let seen = |t: &i64| *t > last.t_us && *t <= t_shot_us;
    let age = i64::try_from(last.t_us.abs_diff(t_shot_us)).ok()?;
    if age > MISSING_FRAMES_MAX_US || frames_us.iter().any(seen) {
        return None;
    }
    Some(ShotPosition::Approx {
        x: last.x,
        y: last.y,
        seq: last.seq,
    })
}

#[cfg(test)]
#[path = "interpolate_tests.rs"]
mod tests;
