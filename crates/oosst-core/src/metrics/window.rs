//! Time-weighted window sums over a trace (docs/11 §1). The analyzers in
//! `super::analyzers` share these sums through `ShotContext`.

use crate::{interpolate_aim, score_shot, trace::TracePoint, AimPosition, Target};

/// Duration-weighted mean distance from `center` over W[start, end], with
/// the forward-hold weighting and gap rules used for the AAP.
pub(super) fn weighted_mean_distance(
    points: &[TracePoint],
    start: i64,
    end: i64,
    center: (f64, f64),
) -> Option<f64> {
    let gap = max_gap(points);
    let mut covered = 0_i64;
    let mut sum = 0.0;
    for pair in points.windows(2) {
        let (before, after) = (pair[0], pair[1]);
        if after.t_us - before.t_us <= 0 {
            continue;
        }
        let duration =
            after.t_us.min(before.t_us.saturating_add(gap)).min(end) - before.t_us.max(start);
        if duration <= 0 {
            continue;
        }
        let dx = before.x_mm - center.0;
        let dy = before.y_mm - center.1;
        covered += duration;
        sum += libm::sqrt(dx * dx + dy * dy) * duration as f64;
    }
    (covered > 0).then_some(sum / covered as f64)
}

/// Duration-weighted population SDs of x and y about `center` over
/// W[start, end], with the same weights as [`weighted_mean_distance`].
/// Returns `(covered_us, sd_x, sd_y)`.
pub(super) fn weighted_spread(
    points: &[TracePoint],
    start: i64,
    end: i64,
    center: (f64, f64),
) -> Option<(i64, f64, f64)> {
    let gap = max_gap(points);
    let mut covered = 0_i64;
    let (mut sxx, mut syy) = (0.0, 0.0);
    for pair in points.windows(2) {
        let (before, after) = (pair[0], pair[1]);
        if after.t_us - before.t_us <= 0 {
            continue;
        }
        let duration =
            after.t_us.min(before.t_us.saturating_add(gap)).min(end) - before.t_us.max(start);
        if duration <= 0 {
            continue;
        }
        let dx = before.x_mm - center.0;
        let dy = before.y_mm - center.1;
        covered += duration;
        sxx += dx * dx * duration as f64;
        syy += dy * dy * duration as f64;
    }
    (covered > 0).then(|| {
        let c = covered as f64;
        (covered, libm::sqrt(sxx / c), libm::sqrt(syy / c))
    })
}

pub(super) fn max_gap(points: &[TracePoint]) -> i64 {
    let mut periods: Vec<_> = points
        .windows(2)
        .filter(|pair| !pair[1].break_before && pair[1].t_us > pair[0].t_us)
        .map(|pair| pair[1].t_us - pair[0].t_us)
        .collect();
    periods.sort_unstable();
    periods
        .get(periods.len() / 2)
        .copied()
        .unwrap_or(10_000)
        .saturating_mul(5)
        / 2
}

pub(super) struct Window {
    pub covered: i64,
    pub path: f64,
    pub x: f64,
    pub y: f64,
    pub p10: i64,
    pub p10a: i64,
    pub p105: i64,
    pub p10a5: i64,
}

pub(super) fn window(
    points: &[TracePoint],
    target: &Target,
    start: i64,
    end: i64,
    center: (f64, f64),
    smoothing_ms: u32,
) -> Window {
    let gap = max_gap(points);
    let mut result = Window {
        covered: 0,
        path: 0.0,
        x: 0.0,
        y: 0.0,
        p10: 0,
        p10a: 0,
        p105: 0,
        p10a5: 0,
    };
    let (within, smoothed) = smoothed_within(points, start, end, smoothing_ms, gap);
    for pair in points.windows(2) {
        let before = pair[0];
        let after = pair[1];
        let dt = after.t_us - before.t_us;
        if dt <= 0 {
            continue;
        }
        let duration =
            after.t_us.min(before.t_us.saturating_add(gap)).min(end) - before.t_us.max(start);
        if duration <= 0 {
            continue;
        }
        result.covered += duration;
        result.x += before.x_mm * duration as f64;
        result.y += before.y_mm * duration as f64;
        let score = score_shot(
            target,
            before.x_mm,
            before.y_mm,
            target.default_projectile_diameter_mm,
        )
        .map_or(0, |score| score.score_tenths);
        let absolute = score_shot(
            target,
            before.x_mm - center.0,
            before.y_mm - center.1,
            target.default_projectile_diameter_mm,
        )
        .map_or(0, |score| score.score_tenths);
        if score >= 100 {
            result.p10 += duration;
        }
        if score >= 105 {
            result.p105 += duration;
        }
        if absolute >= 100 {
            result.p10a += duration;
        }
        if absolute >= 105 {
            result.p10a5 += duration;
        }
    }
    for (index, pair) in within.windows(2).enumerate() {
        let dt = pair[1].t_us - pair[0].t_us;
        if pair[1].break_before || dt <= 0 || dt > gap {
            continue;
        }
        let dx = smoothed[index + 1].x_mm - smoothed[index].x_mm;
        let dy = smoothed[index + 1].y_mm - smoothed[index].y_mm;
        result.path += libm::sqrt(dx * dx + dy * dy);
    }
    result
}

/// The samples of W[start, end], with interpolated samples at the window
/// edges, and their positions after the centred moving average of
/// `smoothing_ms` (docs/11 §1). The kernel shrinks symmetrically at the
/// window edges and does not cross a break.
pub(super) fn smoothed_within(
    points: &[TracePoint],
    start: i64,
    end: i64,
    smoothing_ms: u32,
    gap: i64,
) -> (Vec<TracePoint>, Vec<AimPosition>) {
    let smoothing_half_us = i64::from(smoothing_ms) * 500;
    let mut within: Vec<_> = points
        .iter()
        .copied()
        .filter(|point| point.t_us >= start && point.t_us <= end)
        .collect();
    for boundary in [start, end] {
        let right = points.partition_point(|point| point.t_us < boundary);
        if right == 0 || right >= points.len() || points[right].t_us == boundary {
            continue;
        }
        let before = points[right - 1];
        let after = points[right];
        let dt = after.t_us - before.t_us;
        if after.break_before || dt <= 0 || dt > gap {
            continue;
        }
        if let Ok(aim) = interpolate_aim(
            &AimPosition {
                x_mm: before.x_mm,
                y_mm: before.y_mm,
            },
            &AimPosition {
                x_mm: after.x_mm,
                y_mm: after.y_mm,
            },
            (boundary - before.t_us) as u64,
            dt as u64,
        ) {
            within.push(TracePoint {
                x_mm: aim.x_mm,
                y_mm: aim.y_mm,
                t_us: boundary,
                break_before: false,
                ..after
            });
        }
    }
    within.sort_by_key(|point| point.t_us);
    let smoothed: Vec<_> = within
        .iter()
        .enumerate()
        .map(|(index, point)| {
            let half = smoothing_half_us
                .min(point.t_us - start)
                .min(end - point.t_us);
            let mut left = index;
            let mut right = index;
            while left > 0
                && !within[left].break_before
                && point.t_us - within[left - 1].t_us <= half
            {
                left -= 1;
            }
            while right + 1 < within.len()
                && !within[right + 1].break_before
                && within[right + 1].t_us - point.t_us <= half
            {
                right += 1;
            }
            let count = (right - left + 1) as f64;
            AimPosition {
                x_mm: within[left..=right]
                    .iter()
                    .map(|point| point.x_mm)
                    .sum::<f64>()
                    / count,
                y_mm: within[left..=right]
                    .iter()
                    .map(|point| point.y_mm)
                    .sum::<f64>()
                    / count,
            }
        })
        .collect();
    (within, smoothed)
}
