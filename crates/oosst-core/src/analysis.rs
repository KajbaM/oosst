use crate::{interpolate_aim, trace::TracePoint, AimPosition};
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
pub struct AnalysisShot {
    pub x_mm: f64,
    pub y_mm: f64,
    pub score_int: u8,
    pub score_tenths: u16,
    pub inner_ten: bool,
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
    pub mean_radius_mm: Option<f64>,
    pub series_tenths: Vec<u64>,
}

pub fn group_analysis(shots: &[AnalysisShot]) -> GroupAnalysis {
    let count = shots.len();
    let total_tenths = shots
        .iter()
        .map(|shot| u64::from(shot.score_tenths))
        .sum::<u64>();
    let center = if count == 0 {
        None
    } else {
        Some((
            shots.iter().map(|shot| shot.x_mm).sum::<f64>() / count as f64,
            shots.iter().map(|shot| shot.y_mm).sum::<f64>() / count as f64,
        ))
    };
    let mut spread_squared = 0.0_f64;
    for (index, shot) in shots.iter().enumerate() {
        for other in &shots[..index] {
            let dx = shot.x_mm - other.x_mm;
            let dy = shot.y_mm - other.y_mm;
            spread_squared = spread_squared.max(dx * dx + dy * dy);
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
    GroupAnalysis {
        r50_mm: r50,
        sd_x_mm: variance.map(|value| libm::sqrt(value.0)),
        sd_y_mm: variance.map(|value| libm::sqrt(value.1)),
        sd_radial_mm: variance.map(|value| libm::sqrt(value.0 + value.1)),
        score_sd_tenths: (count > 1).then(|| {
            let mean = total_tenths as f64 / count as f64;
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
        total_int: shots.iter().map(|shot| u64::from(shot.score_int)).sum(),
        total_tenths,
        average_tenths: (count > 0).then(|| total_tenths as f64 / count as f64),
        inner_tens: shots.iter().filter(|shot| shot.inner_ten).count(),
        mpi_x_mm: center.map(|center| center.0),
        mpi_y_mm: center.map(|center| center.1),
        extreme_spread_mm: center.map(|_| libm::sqrt(spread_squared)),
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
        series_tenths: shots
            .chunks(10)
            .map(|series| series.iter().map(|shot| u64::from(shot.score_tenths)).sum())
            .collect(),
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
    #[test]
    fn fr_met_004_group_summary_uses_nominal_coordinates_and_integer_score_totals() {
        let shots = [
            AnalysisShot {
                x_mm: -3.0,
                y_mm: 0.0,
                score_int: 10,
                score_tenths: 105,
                inner_ten: true,
            },
            AnalysisShot {
                x_mm: 3.0,
                y_mm: 0.0,
                score_int: 9,
                score_tenths: 99,
                inner_ten: false,
            },
        ];
        let result = group_analysis(&shots);
        assert_eq!(result.total_tenths, 204);
        assert_eq!(result.total_int, 19);
        assert_eq!(result.average_tenths, Some(102.0));
        assert_eq!(result.mpi_x_mm, Some(0.0));
        assert_eq!(result.extreme_spread_mm, Some(6.0));
        assert_eq!(result.mean_radius_mm, Some(3.0));
        assert_eq!(result.series_tenths, [204]);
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
        let triangle = group_analysis(&triangle);
        assert!((triangle.r50_mm.expect("R50") - 2.4037).abs() < 0.0001);
        assert!((triangle.mean_radius_mm.expect("MR") - 2.3061).abs() < 0.0001);
    }

    #[test]
    fn fr_met_001_trace_analysis_is_time_weighted_and_does_not_bridge_gaps() {
        let shot = AnalysisShot {
            x_mm: 10.0,
            y_mm: 0.0,
            score_int: 10,
            score_tenths: 100,
            inner_ten: false,
        };
        let mut points: Vec<_> = (0..=100)
            .map(|index| TracePoint {
                x_mm: index as f64 / 10.0,
                y_mm: 0.0,
                t_us: index * 10_000,
                seq: index as u64,
                break_before: index == 0,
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
}
