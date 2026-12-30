//! Scope-averaged scope graphs (FR-PAR-005, docs/11 §5): mean R, X, Y and
//! speed curves aligned at the shot, the mean shift curve, and the
//! Monte-Carlo probability estimate.

use super::window::max_gap;
use super::{shift_curve, timeline, TimelinePoint};
use crate::{score_shot, trace::TracePoint, Target};
use rand_chacha::ChaCha8Rng;
use rand_core::{Rng, SeedableRng};
use serde::Serialize;

/// The scope graph window around the shot and its step (docs/11 §5).
const FROM_MS: i64 = -2000;
const TO_MS: i64 = 500;
const STEP_MS: i64 = 10;

/// One shot of the scope: its time and its samples.
#[derive(Clone, serde::Deserialize)]
pub struct ScopeTrace {
    pub shot_us: i64,
    pub points: Vec<TracePoint>,
}

/// Mean curves over the shots of a scope, at each offset from the shot.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ScopeCurves {
    pub offsets_ms: Vec<i64>,
    pub r_mm: Vec<Option<f64>>,
    pub x_mm: Vec<Option<f64>>,
    pub y_mm: Vec<Option<f64>>,
    pub speed_mm_s: Vec<Option<f64>>,
    /// Shots with a value at each offset.
    pub n: Vec<usize>,
}

/// The values of one timeline at `t_us`: linear between two samples of one
/// run, none across a break or a gap. The first and the last sample are also
/// valid for `gap` outside of the timeline: a trace starts and ends up to one
/// frame inside of the window, and must stay in the mean there (FR-PAR-005).
fn at(line: &[TimelinePoint], gap: i64, t_us: i64) -> Option<[Option<f64>; 4]> {
    let right = line.partition_point(|p| p.t_us < t_us);
    let values = |p: &TimelinePoint| {
        [
            Some(p.distance_mm),
            Some(p.x_mm),
            Some(p.y_mm),
            p.speed_smooth_mm_s,
        ]
    };
    if let Some(p) = line.get(right).filter(|p| p.t_us == t_us) {
        return Some(values(p));
    }
    let (a, b) = match (
        right.checked_sub(1).and_then(|i| line.get(i)),
        line.get(right),
    ) {
        (Some(a), Some(b)) => (a, b),
        (Some(end), None) | (None, Some(end)) => {
            return ((end.t_us - t_us).abs() <= gap).then(|| values(end));
        }
        (None, None) => return None,
    };
    let span = b.t_us - a.t_us;
    if b.break_before || span <= 0 || span > gap {
        return None;
    }
    let f = (t_us - a.t_us) as f64 / span as f64;
    let (va, vb) = (values(a), values(b));
    let mut out = [None; 4];
    for i in 0..4 {
        out[i] = va[i].zip(vb[i]).map(|(x, y)| x + (y - x) * f);
    }
    Some(out)
}

/// The smallest number of values for a mean: half of the shots that have a
/// value at the best offset. The traces of the shots do not start and end at
/// the same time. A mean of the one or two shots that are left jumps, and no
/// shot has this movement (FR-PAR-005).
fn min_count(n: &[usize]) -> usize {
    n.iter().max().map_or(1, |most| most.div_ceil(2)).max(1)
}

/// The mean R, X, Y and speed curves of the scope (FR-PAR-005).
pub fn scope_curves(traces: &[ScopeTrace], target: &Target) -> ScopeCurves {
    let offsets: Vec<i64> = (FROM_MS..=TO_MS).step_by(STEP_MS as usize).collect();
    let lines: Vec<(i64, i64, Vec<TimelinePoint>)> = traces
        .iter()
        .map(|trace| {
            (
                trace.shot_us,
                max_gap(&trace.points),
                timeline(&trace.points, target, trace.shot_us),
            )
        })
        .collect();
    let mut sums = vec![[0.0; 4]; offsets.len()];
    let mut counts = vec![[0_usize; 4]; offsets.len()];
    let mut n = vec![0_usize; offsets.len()];
    for (shot_us, gap, line) in &lines {
        for (i, offset) in offsets.iter().enumerate() {
            if let Some(values) = at(line, *gap, shot_us + offset * 1000) {
                n[i] += 1;
                for k in 0..4 {
                    if let Some(v) = values[k] {
                        sums[i][k] += v;
                        counts[i][k] += 1;
                    }
                }
            }
        }
    }
    let least = min_count(&n);
    let mean = |k: usize| -> Vec<Option<f64>> {
        sums.iter()
            .zip(&counts)
            .map(|(s, c)| (c[k] >= least).then(|| s[k] / c[k] as f64))
            .collect()
    };
    ScopeCurves {
        offsets_ms: offsets,
        r_mm: mean(0),
        x_mm: mean(1),
        y_mm: mean(2),
        speed_mm_s: mean(3),
        n,
    }
}

/// The mean shift curve of the scope (FR-PAR-005).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MeanShift {
    pub offsets_ms: Vec<i64>,
    pub mean_tenths: Vec<Option<f64>>,
    pub n: Vec<usize>,
}

/// The mean of the shot shift curves at each Δ (FR-PAR-005).
pub fn mean_shift(traces: &[ScopeTrace], target: &Target) -> MeanShift {
    let curves: Vec<_> = traces
        .iter()
        .map(|trace| shift_curve(&trace.points, target, trace.shot_us))
        .collect();
    let offsets: Vec<i64> = curves
        .first()
        .map(|curve| curve.iter().map(|p| p.offset_ms).collect())
        .unwrap_or_default();
    let scores: Vec<Vec<f64>> = (0..offsets.len())
        .map(|i| {
            curves
                .iter()
                .filter_map(|curve| curve.get(i).and_then(|p| p.score_tenths).map(f64::from))
                .collect()
        })
        .collect();
    let n: Vec<usize> = scores.iter().map(Vec::len).collect();
    let least = min_count(&n);
    let mean_tenths = scores
        .iter()
        .map(|s| (s.len() >= least).then(|| s.iter().sum::<f64>() / s.len() as f64))
        .collect();
    MeanShift {
        offsets_ms: offsets,
        mean_tenths,
        n,
    }
}

/// The share of one integer score in the probability estimate.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ScoreShare {
    pub score: u8,
    pub share_pct: f64,
}

/// The Monte-Carlo probability estimate (FR-PAR-005, docs/11 §5).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Probability {
    pub expected_total: f64,
    pub shares: Vec<ScoreShare>,
}

fn uniform(rng: &mut ChaCha8Rng) -> f64 {
    (rng.next_u64() >> 11) as f64 * (1.0 / (1_u64 << 53) as f64)
}

/// A standard normal draw (Box–Muller).
fn normal(rng: &mut ChaCha8Rng) -> f64 {
    let radius = libm::sqrt(-2.0 * libm::log(1.0 - uniform(rng)));
    radius * libm::cos(core::f64::consts::TAU * uniform(rng))
}

/// The expected total and the score shares when each shot point gets a
/// Gaussian projectile dispersion `sigma_mm` (x and y), with `samples`
/// draws per shot and a seeded generator (A15). σ = 0 scores each shot one
/// time.
pub fn probability(
    shots: &[(f64, f64)],
    target: &Target,
    sigma_mm: f64,
    samples: u32,
    seed: u64,
) -> Probability {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let draws = if sigma_mm > 0.0 { samples.max(1) } else { 1 };
    let mut counts = [0_u64; 11];
    let mut expected_total = 0.0;
    let projectile = target.default_projectile_diameter_mm;
    for (x, y) in shots {
        let mut sum = 0_u64;
        for _ in 0..draws {
            let (dx, dy) = if sigma_mm > 0.0 {
                (normal(&mut rng) * sigma_mm, normal(&mut rng) * sigma_mm)
            } else {
                (0.0, 0.0)
            };
            let score = score_shot(target, x + dx, y + dy, projectile).map_or(0, |s| s.score_int);
            sum += u64::from(score);
            counts[usize::from(score.min(10))] += 1;
        }
        expected_total += sum as f64 / f64::from(draws);
    }
    let total = (shots.len() as u64 * u64::from(draws)).max(1) as f64;
    let shares = (0..=10_u8)
        .rev()
        .filter(|score| counts[usize::from(*score)] > 0)
        .map(|score| ScoreShare {
            score,
            share_pct: 100.0 * counts[usize::from(score)] as f64 / total,
        })
        .collect();
    Probability {
        expected_total,
        shares,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::TracePoint;

    fn target() -> Target {
        serde_json::from_str(include_str!(
            "../../../../data/targets/issf_10m_air_rifle.json"
        ))
        .expect("target")
    }

    /// Stationary at (x, 0) from `from_s` before the shot at 3 s.
    fn stationary(x: f64, from_s: f64) -> ScopeTrace {
        let start = ((3.0 - from_s) * 100.0) as i64;
        let points = (start..=350)
            .map(|i| TracePoint {
                x_mm: x,
                y_mm: 0.0,
                t_us: i * 10_000,
                seq: i as u64,
                break_before: i == start,
                interpolated_join: false,
            })
            .collect();
        ScopeTrace {
            shot_us: 3_000_000,
            points,
        }
    }

    #[test]
    fn fr_par_005_mean_distance_curve() {
        let curves = scope_curves(&[stationary(1.0, 2.5), stationary(3.0, 2.5)], &target());
        let at = |ms: i64| {
            curves
                .offsets_ms
                .iter()
                .position(|o| *o == ms)
                .expect("offset")
        };
        for ms in [-2000, -1000, -10, 0] {
            assert!((curves.r_mm[at(ms)].expect("r") - 2.0).abs() < 1e-9, "{ms}");
            assert!((curves.x_mm[at(ms)].expect("x") - 2.0).abs() < 1e-9);
            assert_eq!(curves.n[at(ms)], 2);
        }
        assert_eq!(curves.offsets_ms.first(), Some(&-2000));
        assert_eq!(curves.offsets_ms.last(), Some(&500));
    }

    #[test]
    fn fr_par_005_curve_counts_shots_with_samples() {
        let curves = scope_curves(&[stationary(1.0, 2.5), stationary(3.0, 0.5)], &target());
        let at = |ms: i64| {
            curves
                .offsets_ms
                .iter()
                .position(|o| *o == ms)
                .expect("offset")
        };
        assert_eq!(curves.n[at(-1000)], 1);
        assert!((curves.r_mm[at(-1000)].expect("r") - 1.0).abs() < 1e-9);
        assert_eq!(curves.n[at(-100)], 2);
    }

    /// One of three shots has samples at −1000 ms, so the curve does not show
    /// it as the mean of the scope.
    #[test]
    fn fr_par_005_no_mean_of_fewer_than_half_of_the_shots() {
        let traces = [
            stationary(1.0, 2.5),
            stationary(3.0, 0.8),
            stationary(5.0, 0.8),
        ];
        let curves = scope_curves(&traces, &target());
        let at = |ms: i64| {
            curves
                .offsets_ms
                .iter()
                .position(|o| *o == ms)
                .expect("offset")
        };
        assert_eq!(curves.n[at(-1000)], 1);
        assert_eq!(curves.r_mm[at(-1000)], None);
        assert_eq!(curves.speed_mm_s[at(-1000)], None);
        assert_eq!(curves.n[at(-500)], 3);
        assert!((curves.r_mm[at(-500)].expect("r") - 3.0).abs() < 1e-9);

        let shift = mean_shift(&traces, &target());
        let index = |ms: i64| {
            shift
                .offsets_ms
                .iter()
                .position(|o| *o == ms)
                .expect("offset")
        };
        assert_eq!(shift.n[index(-1000)], 1);
        assert_eq!(shift.mean_tenths[index(-1000)], None);
        assert!(shift.mean_tenths[index(-500)].is_some());
    }

    /// The last samples of the shots are at 500, 490 and 480 ms. The mean
    /// stays the mean of all three up to the end of the window.
    #[test]
    fn fr_par_005_the_mean_does_not_jump_where_a_trace_ends_one_frame_early() {
        let mut traces = [
            stationary(1.0, 2.5),
            stationary(3.0, 2.5),
            stationary(8.0, 2.5),
        ];
        traces[1].points.truncate(traces[1].points.len() - 1);
        traces[2].points.truncate(traces[2].points.len() - 2);
        let curves = scope_curves(&traces, &target());
        for (i, offset) in curves.offsets_ms.iter().enumerate() {
            assert_eq!(curves.n[i], 3, "{offset}");
            assert!((curves.r_mm[i].expect("r") - 4.0).abs() < 1e-9, "{offset}");
        }
        // More than one gap (25 ms) after its end, a trace gives no value.
        let len = traces[2].points.len();
        traces[2].points.truncate(len - 1);
        let curves = scope_curves(&traces, &target());
        assert_eq!(curves.n.last(), Some(&2));
    }

    #[test]
    fn fr_par_005_mean_shift() {
        // At Δ = −500 ms the first trace is at the centre and the second at
        // 2 mm: the AR scores are 10.9 and 10.1.
        let first = stationary(0.0, 2.5);
        let second = stationary(2.0, 2.5);
        let shift = mean_shift(&[first, second], &target());
        let index = shift
            .offsets_ms
            .iter()
            .position(|o| *o == -500)
            .expect("offset");
        let expected = (109.0
            + f64::from(
                crate::score_shot(&target(), 2.0, 0.0, 4.5)
                    .expect("score")
                    .score_tenths,
            ))
            / 2.0;
        assert!((shift.mean_tenths[index].expect("mean") - expected).abs() < 1e-9);
        assert_eq!(shift.n[index], 2);
    }

    #[test]
    fn fr_par_005_probability_without_dispersion() {
        let target = target();
        // Two shots in the 10 ring and one in the 9 ring of the AR target.
        let shots = [(0.0, 0.0), (0.2, 0.0), (3.0, 0.0)];
        let nine = crate::score_shot(&target, 3.0, 0.0, 4.5)
            .expect("score")
            .score_int;
        assert_eq!(nine, 9);
        let p = probability(&shots, &target, 0.0, 10_000, 1);
        assert!((p.expected_total - 29.0).abs() < 1e-9);
        let share = |score: u8| {
            p.shares
                .iter()
                .find(|s| s.score == score)
                .map_or(0.0, |s| s.share_pct)
        };
        assert!((share(10) - 200.0 / 3.0).abs() < 1e-9);
        assert!((share(9) - 100.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn fr_par_005_probability_is_deterministic() {
        let target = target();
        let shots = [(0.0, 0.0), (1.0, 1.0)];
        let a = probability(&shots, &target, 2.0, 10_000, 1);
        let b = probability(&shots, &target, 2.0, 10_000, 1);
        assert_eq!(a, b);
        assert!(
            a.expected_total < 21.0 && a.expected_total > 15.0,
            "{}",
            a.expected_total
        );
        let total: f64 = a.shares.iter().map(|s| s.share_pct).sum();
        assert!((total - 100.0).abs() < 1e-6);
    }
}
