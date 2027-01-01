//! Time-weighted window sums over a trace (docs/11 §1). The analyzers in
//! `super::analyzers` share these sums through `ShotContext`.

use crate::{interpolate_aim, score_shot, trace::TracePoint, AimPosition, Target};

/// The samples of one trace with the values that each window needs. One
/// shot has about 15 windows, so the median of the sample periods is
/// computed only one time (NFR-PERF-014).
#[derive(Clone, Copy)]
pub(super) struct Samples<'a> {
    pub points: &'a [TracePoint],
    /// The longest time that a sample counts: [`max_gap`] of the points.
    pub gap: i64,
    /// The points are in time order, so a window is one part of the list.
    ordered: bool,
}

impl<'a> Samples<'a> {
    pub fn new(points: &'a [TracePoint]) -> Self {
        Self {
            points,
            gap: max_gap(points),
            ordered: points.windows(2).all(|pair| pair[0].t_us <= pair[1].t_us),
        }
    }

    /// The samples of W[start, end], with one sample more on each side. All
    /// other samples have no weight in the window.
    pub fn around(&self, start: i64, end: i64) -> &'a [TracePoint] {
        if !self.ordered {
            return self.points;
        }
        let first = self.points.partition_point(|point| point.t_us < start);
        let after = self.points.partition_point(|point| point.t_us <= end);
        self.points
            .get(first.saturating_sub(1)..(after + 1).min(self.points.len()))
            .unwrap_or_default()
    }

    /// The time of the first sample at or after `t_us`.
    pub fn next_time(&self, t_us: i64) -> Option<i64> {
        if self.ordered {
            let index = self.points.partition_point(|point| point.t_us < t_us);
            return self.points.get(index).map(|point| point.t_us);
        }
        let times = self.points.iter().map(|point| point.t_us);
        times.filter(|time| *time >= t_us).min()
    }

    /// Calls `f` for each sample that has weight in W[start, end], with its
    /// forward-hold duration (docs/11 §1, the AAP weights). Returns the
    /// covered time.
    pub fn for_each_weighted(
        &self,
        start: i64,
        end: i64,
        mut f: impl FnMut(&TracePoint, i64),
    ) -> i64 {
        let mut covered = 0_i64;
        for pair in self.around(start, end).windows(2) {
            let (before, after) = (&pair[0], &pair[1]);
            if after.t_us - before.t_us <= 0 {
                continue;
            }
            let held_until = after.t_us.min(before.t_us.saturating_add(self.gap));
            let duration = held_until.min(end) - before.t_us.max(start);
            if duration <= 0 {
                continue;
            }
            covered += duration;
            f(before, duration);
        }
        covered
    }
}

/// Duration-weighted mean distance from `center` over W[start, end], with
/// the forward-hold weighting and gap rules used for the AAP.
pub(super) fn weighted_mean_distance(
    samples: &Samples<'_>,
    start: i64,
    end: i64,
    center: (f64, f64),
) -> Option<f64> {
    let mut sum = 0.0;
    let covered = samples.for_each_weighted(start, end, |point, duration| {
        let dx = point.x_mm - center.0;
        let dy = point.y_mm - center.1;
        sum += libm::sqrt(dx * dx + dy * dy) * duration as f64;
    });
    (covered > 0).then_some(sum / covered as f64)
}

/// Duration-weighted population SDs of x and y about `center` over
/// W[start, end], with the same weights as [`weighted_mean_distance`].
/// Returns `(sd_x, sd_y)`.
pub(super) fn weighted_spread(
    samples: &Samples<'_>,
    start: i64,
    end: i64,
    center: (f64, f64),
) -> Option<(f64, f64)> {
    let (mut sxx, mut syy) = (0.0, 0.0);
    let covered = samples.for_each_weighted(start, end, |point, duration| {
        let dx = point.x_mm - center.0;
        let dy = point.y_mm - center.1;
        sxx += dx * dx * duration as f64;
        syy += dy * dy * duration as f64;
    });
    (covered > 0).then(|| {
        let c = covered as f64;
        (libm::sqrt(sxx / c), libm::sqrt(syy / c))
    })
}

/// The longest time that a sample counts (docs/11 §1): 2.5 × the median
/// period of the connected samples.
pub(crate) fn max_gap(points: &[TracePoint]) -> i64 {
    let mut periods: Vec<_> = points
        .windows(2)
        .filter(|pair| !pair[1].break_before && pair[1].t_us > pair[0].t_us)
        .map(|pair| pair[1].t_us - pair[0].t_us)
        .collect();
    let middle = periods.len() / 2;
    let median = if periods.is_empty() {
        10_000
    } else {
        *periods.select_nth_unstable(middle).1
    };
    median.saturating_mul(5) / 2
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
    samples: &Samples<'_>,
    target: &Target,
    start: i64,
    end: i64,
    center: (f64, f64),
    smoothing_ms: u32,
) -> Window {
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
    result.covered = samples.for_each_weighted(start, end, |before, duration| {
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
    });
    let (within, smoothed, _) = smoothed_within(samples, start, end, smoothing_ms);
    for (index, pair) in within.windows(2).enumerate() {
        let dt = pair[1].t_us - pair[0].t_us;
        if pair[1].break_before || dt <= 0 || dt > samples.gap {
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
/// window edges and does not cross a break. The last list has the mean time
/// of the samples of each average, in µs from `start`. This time is not the
/// time of the sample when the samples in the kernel are not symmetric, for
/// example for the last frame before the shot.
pub(super) fn smoothed_within(
    samples: &Samples<'_>,
    start: i64,
    end: i64,
    smoothing_ms: u32,
) -> (Vec<TracePoint>, Vec<AimPosition>, Vec<f64>) {
    let smoothing_half_us = i64::from(smoothing_ms) * 500;
    let points = samples.points;
    let mut within: Vec<_> = samples
        .around(start, end)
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
        if after.break_before || dt <= 0 || dt > samples.gap {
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
    let (smoothed, mean_times) = within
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
            let position = AimPosition {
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
            };
            let time_us: i64 = within[left..=right]
                .iter()
                .map(|point| point.t_us - start)
                .sum();
            (position, time_us as f64 / count)
        })
        .unzip();
    (within, smoothed, mean_times)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Steps of a trace: the time since the sample before, the position and
    /// a break. A step of 0 gives two samples with the same time.
    fn trace() -> impl Strategy<Value = Vec<TracePoint>> {
        let step = (0..40_000_i64, -30.0..30.0_f64, -30.0..30.0_f64, 0..20_u8);
        prop::collection::vec(step, 0..80).prop_map(|steps| {
            let mut t_us = 1_000_000;
            steps
                .into_iter()
                .enumerate()
                .map(|(index, (dt_us, x_mm, y_mm, kind))| {
                    t_us += if kind == 0 { 0 } else { dt_us };
                    TracePoint {
                        x_mm,
                        y_mm,
                        t_us,
                        seq: index as u64,
                        break_before: kind == 1,
                        interpolated_join: false,
                    }
                })
                .collect()
        })
    }

    fn values(samples: &Samples<'_>, target: &Target, start: i64, end: i64) -> impl PartialEq {
        let w = window(samples, target, start, end, (0.5, -0.5), 30);
        (
            (w.covered, w.path.to_bits(), w.x.to_bits(), w.y.to_bits()),
            (w.p10, w.p10a, w.p105, w.p10a5),
            weighted_mean_distance(samples, start, end, (1.0, 0.0)).map(f64::to_bits),
            weighted_spread(samples, start, end, (1.0, 0.0))
                .map(|(x, y)| (x.to_bits(), y.to_bits())),
        )
    }

    proptest! {
        /// The part of the list around a window gives the same values, bit
        /// for bit, as a walk over all samples. A window can also be empty,
        /// have its end before its start, or be outside the trace.
        #[test]
        fn nfr_perf_014_a_window_reads_only_its_own_samples(
            points in trace(),
            start in 900_000..2_500_000_i64,
            length in -20_000..900_000_i64,
        ) {
            let target: Target = serde_json::from_str(include_str!(
                "../../../../data/targets/issf_10m_air_rifle.json"
            ))
            .expect("a target");
            let samples = Samples::new(&points);
            let all = Samples { ordered: false, ..samples };
            let end = start + length;
            prop_assert!(samples.ordered);
            prop_assert!(
                values(&samples, &target, start, end) == values(&all, &target, start, end)
            );
            let inside = points.iter().filter(|p| (start..=end).contains(&p.t_us)).count();
            prop_assert!(samples.around(start, end).len() <= inside + 2);
        }
    }

    #[test]
    fn nfr_perf_014_samples_that_are_not_in_time_order_are_all_read() {
        let point = |t_us| TracePoint {
            x_mm: 0.0,
            y_mm: 0.0,
            t_us,
            seq: 0,
            break_before: false,
            interpolated_join: false,
        };
        let points = [point(50_000), point(10_000), point(20_000), point(5_000)];
        let samples = Samples::new(&points);
        assert_eq!(samples.around(10_000, 20_000).len(), points.len());
        assert_eq!(samples.for_each_weighted(10_000, 20_000, |_, _| ()), 10_000);
    }
}
