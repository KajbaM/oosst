//! The shot position when the recoil starts between two frames
//! (FR-SHOT-016, docs/09 §7).
//!
//! The recoil moves the muzzle after the shot. The first frame after the
//! shot then shows a target that is far from the aim at the shot, and an
//! interpolation to this frame gives a wrong position. The aim before the
//! shot follows a path, and the next frame of a hold is near this path. A
//! frame that is far from it shows a sudden movement.
//!
//! The camera cannot tell recoil from a trigger jerk between the last frame
//! and the shot. So the user turns on the rule (`trace.recoil_correction`),
//! and a dry shot never uses it.

use super::interpolate::{ShotPosition, TimedSample};

/// Time before the shot that the rule uses, µs: the usual errors and the
/// first path.
pub(crate) const HISTORY_US: i64 = USUAL_US + 2 * PATH_US;
/// Time before the last frame that gives the speed of the aim, µs.
const PATH_US: i64 = 25_000;
/// Time before the last frame that gives the usual error of the path, µs.
const USUAL_US: i64 = 400_000;
/// Fewest frames that give the usual error.
const MIN_ERRORS: usize = 8;
/// Recoil is an error of more than this multiple of the usual error. In the
/// hold of 478 shots with an air pistol, 0.03 % of the frames are above it.
const USUAL_FACTOR: f64 = 6.0;
/// Smallest error that is recoil, nominal mm (as in docs/09 §6.4).
const MIN_ERROR_MM: f64 = 1.0;

/// The first sample of the path that ends at `path`'s last sample: the
/// oldest one in the last [`PATH_US`], and at least the one before the last.
fn path_start(path: &[TimedSample]) -> Option<&TimedSample> {
    let last = path.last()?;
    let first = path.partition_point(|s| s.t_us < last.t_us - PATH_US);
    path.get(first.min(path.len().checked_sub(2)?))
}

/// The path of the last samples at `t_us`: the position, the sample where
/// the path starts, and the weight of the last sample.
fn follow(path: &[TimedSample], t_us: i64) -> Option<(f64, f64, u64, f64)> {
    let (start, last) = (path_start(path)?, path.last()?);
    let span = last.t_us - start.t_us;
    if span <= 0 {
        return None;
    }
    let weight = (t_us - start.t_us) as f64 / span as f64;
    Some((
        start.x + (last.x - start.x) * weight,
        start.y + (last.y - start.y) * weight,
        start.seq,
        weight,
    ))
}

/// Distance between `next` and the path of the samples before it.
fn path_error(before: &[TimedSample], next: &TimedSample) -> Option<f64> {
    let (x, y, ..) = follow(before, next.t_us)?;
    Some(libm::hypot(next.x - x, next.y - y))
}

/// The aim at `t_shot_us` on the path of the samples `before` the shot, when
/// the sample `after` the shot shows the recoil. `None` without recoil, and
/// without sufficient samples before the shot. `gap_us` is the longest time
/// between two samples of one path.
pub(crate) fn position_before_recoil(
    before: &[TimedSample],
    after: &TimedSample,
    t_shot_us: i64,
    gap_us: i64,
    units_per_mm: f64,
) -> Option<ShotPosition> {
    let last = before.last()?;
    // The path starts again after a gap.
    let run = before
        .windows(2)
        .rposition(|pair| pair[1].t_us - pair[0].t_us > gap_us)
        .map_or(0, |index| index + 1);
    let path = &before[run..];
    let first = path.partition_point(|s| s.t_us < last.t_us - USUAL_US);
    // Errors for each µs: a lost frame makes the step longer.
    let mut usual: Vec<f64> = (first.max(2)..path.len())
        .filter_map(|index| {
            let step_us = path[index].t_us - path[index - 1].t_us;
            let error = path_error(&path[..index], &path[index])?;
            (step_us > 0).then_some(error / step_us as f64)
        })
        .collect();
    if usual.len() < MIN_ERRORS {
        return None;
    }
    usual.sort_by(f64::total_cmp);
    let error = path_error(path, after)?;
    let step_us = (after.t_us - last.t_us) as f64;
    let limit = (USUAL_FACTOR * usual[usual.len() / 2] * step_us).max(MIN_ERROR_MM * units_per_mm);
    if error <= limit {
        return None;
    }
    let (x, y, start_seq, weight) = follow(path, t_shot_us)?;
    Some(ShotPosition::Interpolated {
        x,
        y,
        before_seq: start_seq,
        after_seq: last.seq,
        weight,
    })
}

#[cfg(test)]
mod tests {
    use super::super::interpolate::{shot_position, InterpolationLimits};
    use super::*;

    const LIMITS: InterpolationLimits = InterpolationLimits {
        gap_break_us: 40_000,
        interp_max_us: 25_000,
    };

    /// Frames 0 to 29 every 10 ms. The aim moves 0.1 mm to the right for
    /// each frame, with an error of ±0.05 mm. Frame 29 is at 290 ms.
    fn hold() -> Vec<TimedSample> {
        (0..30)
            .map(|seq| TimedSample {
                seq,
                t_us: seq as i64 * 10_000,
                x: seq as f64 * 0.1,
                y: if seq % 2 == 0 { 0.05 } else { -0.05 },
            })
            .collect()
    }

    fn position(mut samples: Vec<TimedSample>, next: (f64, f64)) -> ShotPosition {
        samples.push(TimedSample {
            seq: 30,
            t_us: 300_000,
            x: next.0,
            y: next.1,
        });
        shot_position(&samples, 295_000, LIMITS, Some(1.0)).expect("samples")
    }

    /// Scenario "Muzzle flip in the next frame".
    #[test]
    fn fr_shot_016_a_flip_in_the_next_frame_gives_the_path_before_the_shot() {
        let ShotPosition::Interpolated {
            x,
            y,
            before_seq,
            after_seq,
            weight,
        } = position(hold(), (3.0, 60.0))
        else {
            panic!("no position");
        };
        // The path is from frame 27 (270 ms) to frame 29 (290 ms).
        assert_eq!((before_seq, after_seq, weight), (27, 29, 1.25));
        assert!(
            (x - 2.95).abs() < 1e-9 && (y + 0.05).abs() < 1e-9,
            "{x} {y}"
        );
    }

    /// Scenario "Normal motion": the next frame is near the path.
    #[test]
    fn fr_shot_016_normal_motion_keeps_the_interpolation() {
        for next in [(3.0, 0.05), (3.0, 0.9), (2.2, -0.3)] {
            let ShotPosition::Interpolated {
                x,
                before_seq,
                after_seq,
                weight,
                ..
            } = position(hold(), next)
            else {
                panic!("no position");
            };
            assert_eq!((before_seq, after_seq, weight), (29, 30, 0.5));
            assert!((x - (2.9 + next.0) / 2.0).abs() < 1e-9);
        }
    }

    /// Scenario "Restless hold": a jump that is usual for this hold is not
    /// recoil.
    #[test]
    fn fr_shot_016_the_limit_follows_the_usual_motion_of_the_hold() {
        let mut restless = hold();
        for sample in &mut restless {
            sample.y *= 40.0;
        }
        let ShotPosition::Interpolated { weight, .. } = position(restless, (3.0, 8.0)) else {
            panic!("no position");
        };
        assert_eq!(weight, 0.5);
    }

    /// Scenario "The correction is off": the default.
    #[test]
    fn fr_shot_016_without_the_correction_the_next_frame_counts() {
        assert!(!crate::settings::TraceSettings::default().recoil_correction);
        let mut samples = hold();
        samples.push(TimedSample {
            seq: 30,
            t_us: 300_000,
            x: 3.0,
            y: 60.0,
        });
        let result = shot_position(&samples, 295_000, LIMITS, None).expect("samples");
        let ShotPosition::Interpolated { y, weight, .. } = result else {
            panic!("no position");
        };
        assert_eq!(weight, 0.5);
        assert!((y - 29.975).abs() < 1e-9, "{y}");
    }

    /// Too few frames after the start or after a gap: the interpolation.
    #[test]
    fn fr_shot_016_a_short_path_keeps_the_interpolation() {
        let short = hold().split_off(21);
        let mut after_gap = hold();
        after_gap.drain(15..22);
        for samples in [short, after_gap] {
            let ShotPosition::Interpolated { weight, .. } = position(samples, (3.0, 60.0)) else {
                panic!("no position");
            };
            assert_eq!(weight, 0.5);
        }
    }

    /// The smallest recoil is in nominal mm, so the result does not depend
    /// on the unit of the samples.
    #[test]
    fn fr_shot_016_the_smallest_recoil_uses_the_scale_of_the_image() {
        let weight_at = |scale: f64, flip_mm: f64| {
            let mut samples = hold();
            samples.push(TimedSample {
                seq: 30,
                t_us: 300_000,
                x: 3.0,
                y: 0.05 + flip_mm,
            });
            for sample in &mut samples {
                sample.x *= scale;
                sample.y *= scale;
            }
            match shot_position(&samples, 295_000, LIMITS, Some(scale)).expect("samples") {
                ShotPosition::Interpolated { weight, .. } => weight,
                other => panic!("{other:?}"),
            }
        };
        for scale in [1.0, 1.7, 9.0] {
            assert_eq!(weight_at(scale, 0.8), 0.5, "scale {scale}");
            assert_eq!(weight_at(scale, 1.5), 1.25, "scale {scale}");
        }
    }
}
