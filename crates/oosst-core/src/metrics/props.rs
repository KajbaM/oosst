//! Metric properties of docs/19 §2.2: percentages lie in [0, 100], speeds
//! are not negative, the path length is not less than the displacement,
//! and samples after the window do not change the pre-shot metrics.

use super::*;
use proptest::prelude::*;

const PERIOD_US: i64 = 10_000;

fn target() -> Target {
    serde_json::from_str(include_str!(
        "../../../../data/targets/issf_10m_air_rifle.json"
    ))
    .expect("target")
}

/// A gap-free random walk at 100 Hz, from `steps` (mm per sample).
fn walk(start: (f64, f64), steps: &[(f64, f64)]) -> Vec<TracePoint> {
    let (mut x, mut y) = start;
    steps
        .iter()
        .enumerate()
        .map(|(index, (dx, dy))| {
            x += dx;
            y += dy;
            TracePoint {
                x_mm: x,
                y_mm: y,
                t_us: index as i64 * PERIOD_US,
                seq: index as u64,
                break_before: index == 0,
                interpolated_join: false,
            }
        })
        .collect()
}

fn shot_at(points: &[TracePoint], index: usize) -> AnalysisShot {
    AnalysisShot {
        x_mm: points[index].x_mm,
        y_mm: points[index].y_mm,
        score_int: 10,
        score_tenths: 100,
        inner_ten: false,
        counted_int: None,
        counted_tenths: None,
    }
}

const PRE_SHOT: &[&str] = &[
    "aiming_time_s",
    "p10_0",
    "p10a0",
    "p10_5",
    "p10a5",
    "s1_mm_s",
    "s2_mm_s",
    "l_mm",
    "l250_mm",
    "da_mm",
    "dir_deg",
    "aap_x_mm",
    "aap_y_mm",
    "aap_dev_mm",
    "aap_off_mm",
    "hold_mr_mm",
    "hold_sd_x_mm",
    "hold_sd_y_mm",
    "coverage_pct",
    "s2_coverage_pct",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn fr_met_001_percentages_speeds_and_path_are_consistent(
        start in (-8.0f64..8.0, -8.0f64..8.0),
        steps in prop::collection::vec((-0.6f64..0.6, -0.6f64..0.6), 150..320),
        center in (-2.0f64..2.0, -2.0f64..2.0),
    ) {
        let target = target();
        let points = walk(start, &steps);
        let shot_index = points.len() - 1;
        let shot_us = points[shot_index].t_us;
        let shot = shot_at(&points, shot_index);
        let params = MetricParams::default();
        let m = shot_metrics(&points, &target, &shot, shot_us, None, center, &params);
        for key in ["p10_0", "p10a0", "p10_5", "p10a5", "coverage_pct", "s2_coverage_pct"] {
            if let Some(value) = m.number(key) {
                prop_assert!((0.0..=100.0 + 1e-9).contains(&value), "{key} = {value}");
            }
        }
        for key in ["s1_mm_s", "s2_mm_s", "l_mm", "l250_mm", "ft_speed_mm_s", "hold_mr_mm"] {
            if let Some(value) = m.number(key) {
                prop_assert!(value >= 0.0, "{key} = {value}");
            }
        }
        // L covers W[−C, 0]; its end samples are not smoothed (docs/11 §1).
        let control_us = i64::from(params.control_ms) * 1000;
        if let Some(first) = points.iter().find(|p| p.t_us == shot_us - control_us) {
            let last = points[shot_index];
            let displacement = libm::hypot(last.x_mm - first.x_mm, last.y_mm - first.y_mm);
            prop_assert!(m.number("l_mm").unwrap() + 1e-9 >= displacement);
        }
    }

    #[test]
    fn fr_met_001_samples_after_the_window_do_not_change_pre_shot_metrics(
        start in (-5.0f64..5.0, -5.0f64..5.0),
        steps in prop::collection::vec((-0.4f64..0.4, -0.4f64..0.4), 120..260),
        after in prop::collection::vec((-3.0f64..3.0, -3.0f64..3.0), 1..80),
    ) {
        let target = target();
        let points = walk(start, &steps);
        let shot_index = points.len() - 1;
        let shot_us = points[shot_index].t_us;
        let shot = shot_at(&points, shot_index);
        let params = MetricParams::default();
        let before = shot_metrics(&points, &target, &shot, shot_us, None, (0.0, 0.0), &params);
        let mut longer = points.clone();
        let tail = walk((points[shot_index].x_mm, points[shot_index].y_mm), &after);
        longer.extend(tail.into_iter().map(|p| TracePoint {
            t_us: shot_us + (p.seq as i64 + 1) * PERIOD_US,
            seq: p.seq + points.len() as u64,
            break_before: false,
            ..p
        }));
        let with_tail = shot_metrics(&longer, &target, &shot, shot_us, None, (0.0, 0.0), &params);
        for key in PRE_SHOT {
            prop_assert_eq!(before.number(key), with_tail.number(key), "{}", key);
        }
    }
}
