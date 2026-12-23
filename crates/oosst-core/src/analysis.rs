use crate::group::{elliptical_factor, min_enclosing_circle, Circle};
use crate::{interpolate_aim, trace::TracePoint, AimPosition};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Deserialize, Serialize)]
pub struct AnalysisShot {
    pub x_mm: f64,
    pub y_mm: f64,
    pub score_int: u8,
    pub score_tenths: u16,
    pub inner_ten: bool,
    /// The values of the shot in the totals (docs/07 §4.5): 0 for a shot
    /// out of the window under the `zero` policy. `None` is the score.
    #[serde(default)]
    pub counted_int: Option<u32>,
    #[serde(default)]
    pub counted_tenths: Option<u32>,
}

impl AnalysisShot {
    /// The integer value in the totals (FR-SCO-005).
    fn total_int(&self) -> u64 {
        self.counted_int
            .map_or(u64::from(self.score_int), u64::from)
    }

    /// The value in tenths in the totals (FR-SCO-005).
    fn total_tenths(&self) -> u64 {
        self.counted_tenths
            .map_or(u64::from(self.score_tenths), u64::from)
    }
}

#[derive(Serialize)]
pub struct GroupAnalysis {
    pub r50_mm: Option<f64>,
    pub sd_x_mm: Option<f64>,
    pub sd_y_mm: Option<f64>,
    pub sd_radial_mm: Option<f64>,
    pub score_sd_tenths: Option<f64>,
    pub shots: usize,
    pub total_int: u64,
    pub total_tenths: u64,
    pub average_tenths: Option<f64>,
    pub inner_tens: usize,
    pub mpi_x_mm: Option<f64>,
    pub mpi_y_mm: Option<f64>,
    pub extreme_spread_mm: Option<f64>,
    /// Indices (into the input shots) of the two shots farthest apart,
    /// the extreme-spread line of the composite overlay (FR-COACH-003).
    pub extreme_spread_pair: Option<[usize; 2]>,
    pub mean_radius_mm: Option<f64>,
    pub series_tenths: Vec<u64>,
    /// Mean integer score (`avg_int`).
    pub average_int: Option<f64>,
    /// Shots per integer ring, 0 = miss (`ring_counts`).
    pub ring_counts: BTreeMap<u8, usize>,
    /// Distance of the MPI from the centre (`mpi_off`).
    pub mpi_off_mm: Option<f64>,
    /// Direction of the MPI from the centre, clockwise from 12 o'clock
    /// (`mpi_dir`, the same convention as the shot `dir_deg`).
    pub mpi_dir_deg: Option<f64>,
    /// Minimum enclosing circle of the shot centres (`mec_*`).
    pub enclosing_circle: Option<Circle>,
    /// (max x − min x)/(max y − min y) (`ef_shots`).
    pub elliptical_factor: Option<f64>,
    /// 1-based display series with the highest/lowest decimal total.
    pub best_series: Option<usize>,
    pub worst_series: Option<usize>,
}

impl GroupAnalysis {
    /// Sets the series totals, with the best and the worst series. Without
    /// it, the series are groups of 10 shots.
    pub fn set_series(&mut self, series_tenths: Vec<u64>) {
        (self.best_series, self.worst_series) = best_and_worst(&series_tenths);
        self.series_tenths = series_tenths;
    }
}

/// The 1-based series with the highest and the lowest total. Ties go to
/// the earliest series; a single series is both best and worst.
fn best_and_worst(series_tenths: &[u64]) -> (Option<usize>, Option<usize>) {
    let numbered = || series_tenths.iter().enumerate();
    // `max_by_key` gives the last maximum, `min_by_key` the first minimum.
    let best = numbered().rev().max_by_key(|(_, total)| **total);
    let worst = numbered().min_by_key(|(_, total)| **total);
    let number = |(index, _): (usize, &u64)| index + 1;
    (best.map(number), worst.map(number))
}

pub fn group_analysis(shots: &[AnalysisShot]) -> GroupAnalysis {
    let count = shots.len();
    let total_tenths = shots.iter().map(AnalysisShot::total_tenths).sum::<u64>();
    let center = if count == 0 {
        None
    } else {
        Some((
            shots.iter().map(|shot| shot.x_mm).sum::<f64>() / count as f64,
            shots.iter().map(|shot| shot.y_mm).sum::<f64>() / count as f64,
        ))
    };
    let mut spread_squared = 0.0_f64;
    let mut spread_pair = None;
    for (index, shot) in shots.iter().enumerate() {
        for (other_index, other) in shots[..index].iter().enumerate() {
            let dx = shot.x_mm - other.x_mm;
            let dy = shot.y_mm - other.y_mm;
            if dx * dx + dy * dy > spread_squared {
                spread_squared = dx * dx + dy * dy;
                spread_pair = Some([other_index, index]);
            }
        }
    }
    let variance = center.filter(|_| count > 1).map(|center| {
        (
            shots
                .iter()
                .map(|shot| (shot.x_mm - center.0) * (shot.x_mm - center.0))
                .sum::<f64>()
                / (count - 1) as f64,
            shots
                .iter()
                .map(|shot| (shot.y_mm - center.1) * (shot.y_mm - center.1))
                .sum::<f64>()
                / (count - 1) as f64,
        )
    });
    let r50 = center.map(|center| {
        let mut radii: Vec<_> = shots
            .iter()
            .map(|shot| {
                let dx = shot.x_mm - center.0;
                let dy = shot.y_mm - center.1;
                libm::sqrt(dx * dx + dy * dy)
            })
            .collect();
        radii.sort_by(f64::total_cmp);
        if count.is_multiple_of(2) {
            (radii[count / 2 - 1] + radii[count / 2]) * 0.5
        } else {
            radii[count / 2]
        }
    });
    let centres: Vec<(f64, f64)> = shots.iter().map(|shot| (shot.x_mm, shot.y_mm)).collect();
    let series_tenths: Vec<u64> = shots
        .chunks(10)
        .map(|series| series.iter().map(AnalysisShot::total_tenths).sum())
        .collect();
    let (best_series, worst_series) = best_and_worst(&series_tenths);
    let mut ring_counts = BTreeMap::new();
    for shot in shots {
        *ring_counts.entry(shot.score_int).or_insert(0) += 1;
    }
    let total_int: u64 = shots.iter().map(AnalysisShot::total_int).sum();
    GroupAnalysis {
        average_int: (count > 0).then(|| total_int as f64 / count as f64),
        ring_counts,
        mpi_off_mm: center.map(|c| libm::sqrt(c.0 * c.0 + c.1 * c.1)),
        mpi_dir_deg: center.map(|c| crate::geometry::direction_deg(c.0, c.1)),
        enclosing_circle: min_enclosing_circle(&centres),
        elliptical_factor: elliptical_factor(&centres),
        best_series,
        worst_series,
        r50_mm: r50,
        sd_x_mm: variance.map(|value| libm::sqrt(value.0)),
        sd_y_mm: variance.map(|value| libm::sqrt(value.1)),
        sd_radial_mm: variance.map(|value| libm::sqrt(value.0 + value.1)),
        score_sd_tenths: (count > 1).then(|| {
            // The spread is the spread of the real scores.
            let scores = shots.iter().map(|shot| f64::from(shot.score_tenths));
            let mean = scores.sum::<f64>() / count as f64;
            libm::sqrt(
                shots
                    .iter()
                    .map(|shot| {
                        (f64::from(shot.score_tenths) - mean)
                            * (f64::from(shot.score_tenths) - mean)
                    })
                    .sum::<f64>()
                    / (count - 1) as f64,
            )
        }),
        shots: count,
        total_int,
        total_tenths,
        average_tenths: (count > 0).then(|| total_tenths as f64 / count as f64),
        inner_tens: shots
            .iter()
            .filter(|shot| shot.inner_ten && shot.total_int() > 0)
            .count(),
        mpi_x_mm: center.map(|center| center.0),
        mpi_y_mm: center.map(|center| center.1),
        extreme_spread_mm: center.map(|_| libm::sqrt(spread_squared)),
        extreme_spread_pair: spread_pair,
        mean_radius_mm: center.map(|center| {
            shots
                .iter()
                .map(|shot| {
                    let dx = shot.x_mm - center.0;
                    let dy = shot.y_mm - center.1;
                    libm::sqrt(dx * dx + dy * dy)
                })
                .sum::<f64>()
                / count as f64
        }),
        series_tenths,
    }
}

/// Per-shot trace values that the trace group statistics need: the AAP,
/// the hold SDs about the AAP and the covered control time (the metric
/// keys `aap_x_mm`, `aap_y_mm`, `hold_sd_x_mm`, `hold_sd_y_mm`,
/// `coverage_pct` and the control window).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotHold {
    pub aap_x_mm: f64,
    pub aap_y_mm: f64,
    pub sd_x_mm: f64,
    pub sd_y_mm: f64,
    /// Covered control time, µs (the pooling weight).
    pub covered_us: f64,
}

/// Group statistics from the aim traces (FR-MET-004, docs/11 §4).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct TraceGroupAnalysis {
    /// Shots with a trace in the control interval.
    pub shots: usize,
    /// `ef_trace`: sd_x / sd_y of the pooled control-interval samples, each
    /// relative to its shot's AAP. The pool weights each shot by its
    /// covered time, so the result equals the SD ratio of all samples.
    pub ef_trace: Option<f64>,
    /// `aim_stability`: extreme spread of the AAPs.
    pub aim_stability_mm: Option<f64>,
    /// `aim_accuracy`: distance of the mean AAP from the target centre.
    pub aim_accuracy_mm: Option<f64>,
}

/// Computes `ef_trace`, `aim_stability` and `aim_accuracy` (FR-MET-004,
/// docs/11 §4) from per-shot hold values. Shots without a trace are not
/// in `holds`.
pub fn trace_group_analysis(holds: &[ShotHold]) -> TraceGroupAnalysis {
    let n = holds.len();
    if n == 0 {
        return TraceGroupAnalysis::default();
    }
    let weight: f64 = holds.iter().map(|h| h.covered_us).sum();
    let ef_trace = (weight > 0.0)
        .then(|| {
            let vx: f64 = holds
                .iter()
                .map(|h| h.covered_us * h.sd_x_mm * h.sd_x_mm)
                .sum();
            let vy: f64 = holds
                .iter()
                .map(|h| h.covered_us * h.sd_y_mm * h.sd_y_mm)
                .sum();
            (vy > 0.0).then(|| libm::sqrt(vx / vy))
        })
        .flatten();
    let mut spread = 0.0_f64;
    for (index, a) in holds.iter().enumerate() {
        for b in &holds[index + 1..] {
            spread = spread.max(libm::hypot(
                a.aap_x_mm - b.aap_x_mm,
                a.aap_y_mm - b.aap_y_mm,
            ));
        }
    }
    let mean_x = holds.iter().map(|h| h.aap_x_mm).sum::<f64>() / n as f64;
    let mean_y = holds.iter().map(|h| h.aap_y_mm).sum::<f64>() / n as f64;
    TraceGroupAnalysis {
        shots: n,
        ef_trace,
        aim_stability_mm: Some(spread),
        aim_accuracy_mm: Some(libm::hypot(mean_x, mean_y)),
    }
}

#[derive(Serialize)]
pub struct ShotTraceAnalysis {
    pub samples: usize,
    pub distance_mm: f64,
    pub pre_shot_coverage_pct: f64,
    pub raw_path_1s_mm: f64,
    pub raw_speed_1s_mm_s: Option<f64>,
    pub average_aim_x_mm: Option<f64>,
    pub average_aim_y_mm: Option<f64>,
    pub release_deviation_mm: Option<f64>,
}

pub fn shot_trace_analysis(
    points: &[TracePoint],
    shot: &AnalysisShot,
    shot_us: i64,
) -> ShotTraceAnalysis {
    let mut periods: Vec<_> = points
        .windows(2)
        .filter(|pair| !pair[1].break_before && pair[1].t_us > pair[0].t_us)
        .map(|pair| pair[1].t_us - pair[0].t_us)
        .collect();
    periods.sort_unstable();
    let max_gap = periods
        .get(periods.len() / 2)
        .copied()
        .unwrap_or(10_000)
        .saturating_mul(5)
        / 2;
    let mut covered_us = 0_i64;
    let mut path = 0.0;
    let mut weighted_x = 0.0;
    let mut weighted_y = 0.0;
    for pair in points.windows(2) {
        let before = pair[0];
        let after = pair[1];
        let interval = after.t_us - before.t_us;
        if after.break_before || interval <= 0 || interval > max_gap {
            continue;
        }
        let left = before.t_us.max(shot_us.saturating_sub(1_000_000));
        let right = after.t_us.min(shot_us);
        if right <= left {
            continue;
        }
        let start = AimPosition {
            x_mm: before.x_mm,
            y_mm: before.y_mm,
        };
        let end = AimPosition {
            x_mm: after.x_mm,
            y_mm: after.y_mm,
        };
        let Ok(from) = interpolate_aim(&start, &end, (left - before.t_us) as u64, interval as u64)
        else {
            continue;
        };
        let Ok(to) = interpolate_aim(&start, &end, (right - before.t_us) as u64, interval as u64)
        else {
            continue;
        };
        let duration = right - left;
        covered_us += duration;
        let dx = to.x_mm - from.x_mm;
        let dy = to.y_mm - from.y_mm;
        path += libm::sqrt(dx * dx + dy * dy);
        weighted_x += (from.x_mm + to.x_mm) * 0.5 * duration as f64;
        weighted_y += (from.y_mm + to.y_mm) * 0.5 * duration as f64;
    }
    let average = (covered_us > 0).then(|| {
        (
            weighted_x / covered_us as f64,
            weighted_y / covered_us as f64,
        )
    });
    ShotTraceAnalysis {
        samples: points.len(),
        distance_mm: libm::sqrt(shot.x_mm * shot.x_mm + shot.y_mm * shot.y_mm),
        pre_shot_coverage_pct: covered_us as f64 / 10_000.0,
        raw_path_1s_mm: path,
        raw_speed_1s_mm_s: (covered_us > 0).then(|| path / (covered_us as f64 / 1_000_000.0)),
        average_aim_x_mm: average.map(|value| value.0),
        average_aim_y_mm: average.map(|value| value.1),
        release_deviation_mm: average.map(|value| {
            let dx = value.0 - shot.x_mm;
            let dy = value.1 - shot.y_mm;
            libm::sqrt(dx * dx + dy * dy)
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The example of the FR-MET-004 scenario: four shots on a cross.
    #[test]
    fn fr_met_004_cross_of_four_shots() {
        let shot = |x_mm: f64, y_mm: f64| AnalysisShot {
            x_mm,
            y_mm,
            score_int: 9,
            score_tenths: 95,
            inner_ten: false,
            counted_int: None,
            counted_tenths: None,
        };
        let group = group_analysis(&[
            shot(5.0, 0.0),
            shot(-5.0, 0.0),
            shot(0.0, 5.0),
            shot(0.0, -5.0),
        ]);
        let close = |value: Option<f64>, expected: f64| {
            assert!(
                (value.expect("value") - expected).abs() < 1e-9,
                "{value:?} != {expected}"
            );
        };
        close(group.mpi_x_mm, 0.0);
        close(group.mpi_y_mm, 0.0);
        close(group.extreme_spread_mm, 10.0);
        close(group.mean_radius_mm, 5.0);
        close(group.r50_mm, 5.0);
        let circle = group.enclosing_circle.expect("circle");
        assert!(circle.x_mm.abs() < 1e-9 && circle.y_mm.abs() < 1e-9);
        assert!((circle.r_mm - 5.0).abs() < 1e-9);
    }

    #[test]
    fn fr_met_004_group_summary_uses_nominal_coordinates_and_integer_score_totals() {
        let shots = [
            AnalysisShot {
                x_mm: -3.0,
                y_mm: 0.0,
                score_int: 10,
                score_tenths: 105,
                inner_ten: true,
                counted_int: None,
                counted_tenths: None,
            },
            AnalysisShot {
                x_mm: 3.0,
                y_mm: 0.0,
                score_int: 9,
                score_tenths: 99,
                inner_ten: false,
                counted_int: None,
                counted_tenths: None,
            },
        ];
        let result = group_analysis(&shots);
        assert_eq!(result.total_tenths, 204);
        assert_eq!(result.total_int, 19);
        assert_eq!(result.average_tenths, Some(102.0));
        assert_eq!(result.mpi_x_mm, Some(0.0));
        assert_eq!(result.extreme_spread_mm, Some(6.0));
        assert_eq!(result.extreme_spread_pair, Some([0, 1]));
        assert_eq!(group_analysis(&shots[..1]).extreme_spread_pair, None);
        assert_eq!(result.mean_radius_mm, Some(3.0));
        assert_eq!(result.series_tenths, [204]);
        assert_eq!(result.average_int, Some(9.5));
        assert_eq!(result.ring_counts, BTreeMap::from([(9, 1), (10, 1)]));
        assert_eq!(result.mpi_off_mm, Some(0.0));
        let low_left = group_analysis(&[AnalysisShot {
            x_mm: -2.0,
            y_mm: -2.0,
            ..shots[0].clone()
        }]);
        assert_eq!(low_left.mpi_dir_deg, Some(225.0));
        assert_eq!(
            (result.best_series, result.worst_series),
            (Some(1), Some(1))
        );
        assert!(group_analysis(&[]).average_tenths.is_none());
        let triangle = [
            AnalysisShot {
                x_mm: 0.0,
                y_mm: 0.0,
                ..shots[0].clone()
            },
            AnalysisShot {
                x_mm: 4.0,
                y_mm: 0.0,
                ..shots[0].clone()
            },
            AnalysisShot {
                x_mm: 0.0,
                y_mm: 3.0,
                ..shots[0].clone()
            },
        ];
        // MV7 (docs/11 §7).
        let triangle = group_analysis(&triangle);
        assert!((triangle.mpi_x_mm.expect("MPI x") - 4.0 / 3.0).abs() < 0.0001);
        assert!((triangle.mpi_y_mm.expect("MPI y") - 1.0).abs() < 0.0001);
        assert!((triangle.extreme_spread_mm.expect("ES") - 5.0).abs() < 1e-12);
        assert!((triangle.r50_mm.expect("R50") - 2.4037).abs() < 0.0001);
        assert!((triangle.mean_radius_mm.expect("MR") - 2.3061).abs() < 0.0001);
        let mec = triangle.enclosing_circle.expect("MEC");
        assert!(
            (mec.r_mm - 2.5).abs() < 1e-9
                && (mec.x_mm - 2.0).abs() < 1e-9
                && (mec.y_mm - 1.5).abs() < 1e-9
        );
        assert!((triangle.elliptical_factor.expect("ef") - 4.0 / 3.0).abs() < 1e-12);
        assert_eq!(triangle.ring_counts, BTreeMap::from([(10, 3)]));
    }

    #[test]
    fn fr_met_004_tied_series_resolve_to_the_earliest_for_best_and_worst() {
        let shot = AnalysisShot {
            x_mm: 0.0,
            y_mm: 0.0,
            score_int: 10,
            score_tenths: 100,
            inner_ten: false,
            counted_int: None,
            counted_tenths: None,
        };
        let result = group_analysis(&vec![shot; 20]);
        assert_eq!(
            (result.best_series, result.worst_series),
            (Some(1), Some(1))
        );
    }

    #[test]
    fn fr_met_001_trace_analysis_is_time_weighted_and_does_not_bridge_gaps() {
        let shot = AnalysisShot {
            x_mm: 10.0,
            y_mm: 0.0,
            score_int: 10,
            score_tenths: 100,
            inner_ten: false,
            counted_int: None,
            counted_tenths: None,
        };
        let mut points: Vec<_> = (0..=100)
            .map(|index| TracePoint {
                x_mm: index as f64 / 10.0,
                y_mm: 0.0,
                t_us: index * 10_000,
                seq: index as u64,
                break_before: index == 0,
                interpolated_join: false,
            })
            .collect();
        let result = shot_trace_analysis(&points, &shot, 1_000_000);
        assert_eq!(result.pre_shot_coverage_pct, 100.0);
        assert!((result.raw_path_1s_mm - 10.0).abs() < 0.001);
        assert!((result.average_aim_x_mm.expect("AAP") - 5.0).abs() < 0.001);
        points[50].break_before = true;
        let result = shot_trace_analysis(&points, &shot, 1_000_000);
        assert_eq!(result.pre_shot_coverage_pct, 99.0);
        assert!(result.raw_path_1s_mm < 10.0);
    }

    #[test]
    fn fr_met_004_trace_group_pools_hold_spread_and_aap_statistics() {
        let hold = |x: f64, y: f64, sd_x: f64, sd_y: f64, covered_us: f64| ShotHold {
            aap_x_mm: x,
            aap_y_mm: y,
            sd_x_mm: sd_x,
            sd_y_mm: sd_y,
            covered_us,
        };
        assert_eq!(trace_group_analysis(&[]), TraceGroupAnalysis::default());
        // Pooled variances: x (1·4 + 3·0) / 4 = 1, y (1·1 + 3·1) / 4 = 1.
        let holds = [
            hold(3.0, 0.0, 2.0, 1.0, 250_000.0),
            hold(-3.0, 4.0, 0.0, 1.0, 750_000.0),
            hold(0.0, 2.0, 1.0, 1.0, 0.0),
        ];
        let group = trace_group_analysis(&holds);
        assert_eq!(group.shots, 3);
        assert!((group.ef_trace.unwrap() - 1.0).abs() < 1e-12);
        // The farthest AAPs are (3, 0) and (−3, 4): √(36 + 16).
        assert!((group.aim_stability_mm.unwrap() - libm::sqrt(52.0)).abs() < 1e-12);
        // Mean AAP (0, 2).
        assert!((group.aim_accuracy_mm.unwrap() - 2.0).abs() < 1e-12);
        // No vertical spread: the ratio is not defined.
        let flat = trace_group_analysis(&[hold(0.0, 0.0, 1.0, 0.0, 1.0)]);
        assert_eq!((flat.ef_trace, flat.aim_stability_mm), (None, Some(0.0)));
    }
}
