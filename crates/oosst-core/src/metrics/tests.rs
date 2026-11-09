//! Metric vector tests (docs/11 §7, FR-MET-001).

use super::*;
fn target() -> Target {
    serde_json::from_str(include_str!(
        "../../../../oosst-spec/data/targets/issf_10m_air_rifle.json"
    ))
    .expect("target")
}
#[test]
fn fr_met_001_stationary_and_linear_vectors_match_spec_forward_hold_weighting() {
    let target = target();
    let shot = AnalysisShot {
        x_mm: 0.0,
        y_mm: 0.0,
        score_int: 10,
        score_tenths: 109,
        inner_ten: true,
    };
    let mut points: Vec<_> = (0..=200)
        .map(|index| TracePoint {
            x_mm: 0.0,
            y_mm: 0.0,
            t_us: index * 10_000,
            seq: index as u64,
            break_before: index == 0,
            interpolated_join: false,
        })
        .collect();
    let metrics = shot_metrics(
        &points,
        &target,
        &shot,
        2_000_000,
        None,
        (0.0, 0.0),
        &MetricParams::default(),
    );
    // MV1: stationary at the centre.
    assert_eq!(metrics.number("p10_0"), Some(100.0));
    assert_eq!(metrics.number("p10a0"), Some(100.0));
    assert_eq!(metrics.number("s1_mm_s"), Some(0.0));
    assert_eq!(metrics.number("s2_mm_s"), Some(0.0));
    assert_eq!(metrics.number("l_mm").unwrap(), 0.0);
    assert_eq!(
        (metrics.number("aap_x_mm"), metrics.number("aap_y_mm")),
        (Some(0.0), Some(0.0))
    );
    assert_eq!(metrics.number("da_mm").unwrap(), 0.0);
    assert_eq!(metrics.number("hold_mr_mm"), Some(0.0));
    assert_eq!(metrics.number("coverage_pct").unwrap(), 100.0);
    for point in &mut points {
        point.x_mm = 3.0;
    }
    let metrics = shot_metrics(
        &points,
        &target,
        &shot,
        2_000_000,
        None,
        (3.0, 0.0),
        &MetricParams::default(),
    );
    assert_eq!(metrics.number("p10_0"), Some(0.0));
    assert_eq!(metrics.number("p10a0"), Some(100.0));
    for point in &mut points {
        point.x_mm = ((point.t_us - 1_000_000).max(0) as f64 / 1_000_000.0) * 10.0 - 5.0;
    }
    let metrics = shot_metrics(
        &points,
        &target,
        &AnalysisShot { x_mm: 5.0, ..shot },
        2_000_000,
        None,
        (0.0, 0.0),
        &MetricParams::default(),
    );
    // MV4: linear motion over the last second.
    assert!((metrics.number("aap_x_mm").expect("AAP") + 0.05).abs() < 0.005);
    assert!((metrics.number("s1_mm_s").expect("S1") - 10.0).abs() < 0.2);
    assert!((metrics.number("s2_mm_s").expect("S2") - 10.0).abs() < 0.2);
    assert!((metrics.number("aap_dev_mm").expect("aap_dev") - 5.050).abs() < 0.005);
    assert!((metrics.number("p10_0").expect("hold") - 51.0).abs() < 0.5);
}
#[test]
fn fr_met_001_circle_and_missing_frames_match_metric_vectors() {
    let target = target();
    let shot = AnalysisShot {
        x_mm: 1.0,
        y_mm: 0.0,
        score_int: 10,
        score_tenths: 105,
        inner_ten: false,
    };
    let points: Vec<_> = (0..=200)
        .map(|index| {
            let angle = index as f64 / 100.0 * std::f64::consts::TAU;
            TracePoint {
                x_mm: libm::cos(angle),
                y_mm: libm::sin(angle),
                t_us: index * 10_000,
                seq: index as u64,
                break_before: index == 0,
                interpolated_join: false,
            }
        })
        .collect();
    let result = shot_metrics(
        &points,
        &target,
        &shot,
        2_000_000,
        None,
        (0.0, 0.0),
        &MetricParams::default(),
    );
    // MV3: uniform circular motion.
    assert_eq!(result.number("p10_0"), Some(100.0));
    assert!((result.number("s1_mm_s").expect("S1") - 6.275).abs() < 0.06);
    assert!((result.number("l_mm").unwrap() - 6.27).abs() < 0.06);
    assert!(result.number("aap_x_mm").expect("AAP x").abs() < 0.02);
    assert!(result.number("aap_y_mm").expect("AAP y").abs() < 0.02);
    assert!((result.number("hold_mr_mm").expect("hold_mr") - 1.0).abs() < 0.01);
    let stationary: Vec<_> = (0..=200)
        .filter(|index| !(150..154).contains(index))
        .map(|index| TracePoint {
            x_mm: 0.0,
            y_mm: 0.0,
            t_us: index * 10_000,
            seq: index as u64,
            break_before: index == 0,
            interpolated_join: false,
        })
        .collect();
    let result = shot_metrics(
        &stationary,
        &target,
        &shot,
        2_000_000,
        None,
        (0.0, 0.0),
        &MetricParams::default(),
    );
    assert_eq!(result.number("coverage_pct").unwrap(), 97.5);
    assert_eq!(result.number("p10_0"), Some(100.0));
    assert!(!result.flag("low_coverage"));
}

#[test]
fn fr_met_001_mv5_aiming_time_starts_when_aim_enters_the_card() {
    let target = target();
    let shot = AnalysisShot {
        x_mm: 0.0,
        y_mm: 0.0,
        score_int: 10,
        score_tenths: 109,
        inner_ten: true,
    };
    // Off the card until t = 3.88 s, then on it; shot at 10 s.
    let points: Vec<_> = (0..=1000)
        .map(|index| TracePoint {
            x_mm: if index < 388 { 500.0 } else { 0.0 },
            y_mm: 0.0,
            t_us: index * 10_000,
            seq: index as u64,
            break_before: index == 0,
            interpolated_join: false,
        })
        .collect();
    let metrics = shot_metrics(
        &points,
        &target,
        &shot,
        10_000_000,
        None,
        (0.0, 0.0),
        &MetricParams::default(),
    );
    assert!((metrics.number("aiming_time_s").expect("T") - 6.12).abs() < 0.010);
}

#[test]
fn fr_met_002_control_window_comes_from_the_schema_range() {
    assert_eq!(
        default_control_ms(),
        MetricsSettings::default().control_time_ms
    );
    assert!(MetricParams::default().with_control_ms(200).is_ok());
    assert!(MetricParams::default().with_control_ms(199).is_err());
    assert!(MetricParams::default().with_control_ms(5001).is_err());
    let preferences = AnalysisPreferences {
        control_ms: 100,
        ..Default::default()
    };
    assert!(preferences.validate().is_err());
}

#[test]
fn fr_met_001_speed_windows_include_fractional_frame_boundaries() {
    let target = target();
    let shot = AnalysisShot {
        x_mm: 1.005,
        y_mm: 0.0,
        score_int: 10,
        score_tenths: 105,
        inner_ten: false,
    };
    let points: Vec<_> = (0..=201)
        .map(|index| TracePoint {
            x_mm: index as f64 / 100.0,
            y_mm: 0.0,
            t_us: index * 10_000,
            seq: index as u64,
            break_before: index == 0,
            interpolated_join: false,
        })
        .collect();
    let metrics = shot_metrics(
        &points,
        &target,
        &shot,
        1_005_000,
        None,
        (0.0, 0.0),
        &MetricParams::default(),
    );
    assert!((metrics.number("s1_mm_s").expect("S1") - 1.0).abs() < 0.001);
    assert!((metrics.number("s2_mm_s").expect("S2") - 1.0).abs() < 0.001);
    assert!((metrics.number("l_mm").unwrap() - 1.0).abs() < 0.001);
    assert_eq!(metrics.number("coverage_pct").unwrap(), 100.0);
}

#[test]
fn fr_met_005_interval_stability_matches_spec_and_graphs_break_at_gaps() {
    let timing = timing_analysis(&[0, 30_000_000, 120_000_000, 150_000_000]);
    assert!((timing.interval_stability_pct.expect("stability") - 30.7179677).abs() < 0.01);
    let points = [
        TracePoint {
            x_mm: 0.0,
            y_mm: 0.0,
            t_us: 0,
            seq: 1,
            break_before: true,
            interpolated_join: false,
        },
        TracePoint {
            x_mm: 1.0,
            y_mm: 0.0,
            t_us: 10_000,
            seq: 2,
            break_before: false,
            interpolated_join: false,
        },
        TracePoint {
            x_mm: 2.0,
            y_mm: 0.0,
            t_us: 100_000,
            seq: 5,
            break_before: true,
            interpolated_join: false,
        },
    ];
    let timeline = timeline(&points, &target(), 10_000);
    assert_eq!(timeline[1].speed_mm_s, Some(100.0));
    assert!(timeline[2].speed_mm_s.is_none());
}
