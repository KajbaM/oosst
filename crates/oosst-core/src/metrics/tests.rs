//! Metric vector tests (docs/11 §7, FR-MET-001).

use super::*;
fn target() -> Target {
    serde_json::from_str(include_str!(
        "../../../../data/targets/issf_10m_air_rifle.json"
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
        counted_int: None,
        counted_tenths: None,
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
        counted_int: None,
        counted_tenths: None,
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
        counted_int: None,
        counted_tenths: None,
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
    let with_metric = |key: &str| AnalysisPreferences {
        visible_metrics: vec![key.to_owned()],
        ..Default::default()
    };
    assert_eq!(with_metric("hold_mr_mm").validate(), Ok(()));
    assert!(with_metric("other").validate().is_err());
}

#[test]
fn fr_par_007_stored_preferences_with_the_former_grid_switches_still_load() {
    let stored = r#"{"control_ms":2000,"visible_metrics":[],"visible_graphs":["speed"],
        "show_group_stats":true,"show_timing_stats":true,"show_raw_metrics":true}"#;
    let preferences: AnalysisPreferences =
        serde_json::from_str(stored).expect("stored preferences");
    assert_eq!(preferences.control_ms, 2000);
    assert_eq!(preferences.visible_graphs, ["speed"]);
    assert!(preferences.show_raw_metrics);
    assert!(preferences.validate().is_ok());
    let written = serde_json::to_string(&preferences).expect("preferences JSON");
    assert!(!written.contains("show_group_stats"));
    assert!(!written.contains("show_timing_stats"));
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
        counted_int: None,
        counted_tenths: None,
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

/// Samples at 100 Hz from `-seconds` to the shot at `seconds`; `f` maps the
/// time relative to the shot (s) to the aim position (mm).
fn trace_before_shot(seconds: i64, f: impl Fn(f64) -> (f64, f64)) -> Vec<TracePoint> {
    (0..=seconds * 100)
        .map(|index| {
            let (x_mm, y_mm) = f((index - seconds * 100) as f64 / 100.0);
            TracePoint {
                x_mm,
                y_mm,
                t_us: index * 10_000,
                seq: index as u64,
                break_before: index == 0,
                interpolated_join: false,
            }
        })
        .collect()
}

fn metrics_at_end(points: &[TracePoint], params: &MetricParams) -> ShotMetrics {
    let last = points.last().expect("points");
    shot_metrics(
        points,
        &target(),
        &AnalysisShot {
            x_mm: last.x_mm,
            y_mm: last.y_mm,
            score_int: 0,
            score_tenths: 0,
            inner_ten: false,
            counted_int: None,
            counted_tenths: None,
        },
        last.t_us,
        None,
        (0.0, 0.0),
        params,
    )
}

fn near(metrics: &ShotMetrics, key: &str, expected: f64, tolerance: f64) {
    let value = metrics
        .number(key)
        .unwrap_or_else(|| panic!("{key} is null"));
    assert!(
        (value - expected).abs() <= tolerance,
        "{key} = {value}, expected {expected} ± {tolerance}"
    );
}

fn circle(radius: f64, period_s: f64) -> impl Fn(f64) -> (f64, f64) {
    move |t| {
        let angle = t / period_s * std::f64::consts::TAU;
        (radius * libm::cos(angle), radius * libm::sin(angle))
    }
}

fn mv10(t: f64) -> (f64, f64) {
    let angle = std::f64::consts::TAU * 4.0 * t;
    (3.0 * libm::cos(angle), libm::sin(angle))
}

#[test]
fn fr_met_003_mv10_hold_ellipse_and_frequency() {
    let metrics = metrics_at_end(&trace_before_shot(2, mv10), &MetricParams::default());
    near(&metrics, "hold_mr_mm", 2.127, 0.01);
    near(&metrics, "hold_sd_mm", 0.690, 0.01);
    near(&metrics, "hold_ellipse_area_mm2", 18.85, 0.1);
    near(&metrics, "hold_ellipse_angle_deg", 90.0, 0.5);
    near(&metrics, "hold_freq_hz", 4.0, 0.1);
}

/// A camera with 30 frames per second cannot show a sway above 15 Hz. The
/// image of a slower sway above this limit is not the sway frequency.
#[test]
fn fr_met_003_sway_frequency_is_below_half_of_the_frame_rate() {
    for (frame_us, hz) in [(33_000, 10.5), (33_333, 12.0), (40_000, 6.0), (40_000, 9.0)] {
        let points: Vec<_> = (0..=60)
            .map(|index| {
                let t_us = index * frame_us;
                let phase = std::f64::consts::TAU * hz * t_us as f64 / 1_000_000.0;
                TracePoint {
                    x_mm: 2.0 * libm::cos(phase),
                    y_mm: libm::sin(phase),
                    t_us,
                    seq: index as u64,
                    break_before: index == 0,
                    interpolated_join: false,
                }
            })
            .collect();
        let metrics = metrics_at_end(&points, &MetricParams::default());
        near(&metrics, "hold_freq_hz", hz, 0.2);
    }
}

#[test]
fn fr_met_003_mv10_short_control_zero_crossing() {
    let params = MetricParams::default().with_control_ms(500).expect("C");
    let metrics = metrics_at_end(&trace_before_shot(2, mv10), &params);
    near(&metrics, "hold_freq_hz", 4.0, 0.5);
}

#[test]
fn fr_met_003_mv11_settling() {
    let (wide, narrow) = (circle(2.0, 1.0), circle(1.0, 1.0));
    let points = trace_before_shot(3, |t| if t < -1.5 { wide(t) } else { narrow(t) });
    let metrics = metrics_at_end(&points, &MetricParams::default());
    near(&metrics, "settling", 2.0, 0.02);
    assert_eq!(metrics.number("hold_ratio_pct"), Some(100.0));
}

#[test]
fn fr_met_003_mv13_hold_ratio_outside() {
    let metrics = metrics_at_end(
        &trace_before_shot(2, circle(3.0, 1.0)),
        &MetricParams::default(),
    );
    assert_eq!(metrics.number("hold_ratio_pct"), Some(0.0));
    near(&metrics, "hold_mr_mm", 3.0, 0.01);
}

#[test]
fn fr_met_003_mv1_stationary_hold() {
    let metrics = metrics_at_end(
        &trace_before_shot(2, |_| (0.0, 0.0)),
        &MetricParams::default(),
    );
    assert_eq!(metrics.number("hold_sd_mm"), Some(0.0));
    assert_eq!(metrics.number("hold_ratio_pct"), Some(100.0));
}

#[test]
fn fr_met_003_settling_null_without_samples() {
    // 1.2 s of samples: W[−3000, −1500] has no covered time.
    let points: Vec<_> = trace_before_shot(2, circle(1.0, 1.0))
        .into_iter()
        .filter(|point| point.t_us >= 800_000)
        .collect();
    let metrics = metrics_at_end(&points, &MetricParams::default());
    assert_eq!(metrics.number("settling"), None);
    near(&metrics, "hold_mr_mm", 1.0, 0.01);
}

fn mv4(t: f64) -> (f64, f64) {
    (
        if t < -1.0 {
            -5.0
        } else {
            10.0 * (t + 1.0) - 5.0
        },
        0.0,
    )
}

#[test]
fn fr_met_003_mv12_release_constant_speed() {
    let metrics = metrics_at_end(&trace_before_shot(2, mv4), &MetricParams::default());
    near(&metrics, "rel_v_mm_s", 10.0, 0.2);
    near(&metrics, "rel_a_mm_s2", 0.0, 1.0);
    near(&metrics, "rel_dir_deg", 90.0, 0.5);
    assert_eq!(metrics.number("rel_inward"), Some(0.0));
    near(&metrics, "coord_slope_mm_s", 10.0, 0.2);
    assert_eq!(metrics.number("shift_best_ms"), Some(-480.0));
    assert_eq!(metrics.number("shift_best_tenths"), Some(109.0));
    near(&metrics, "release_quality", 64.9, 0.5);
}

/// The shot time is almost never the time of a frame. The metrics of a
/// constant motion do not depend on the time between the last frame and the
/// shot.
#[test]
fn fr_met_003_release_between_two_frames_at_constant_speed() {
    let shot_us = 2_000_000_i64;
    for after_frame_us in [100, 2_500, 5_000, 9_900] {
        let points: Vec<_> = (-200_i64..=20)
            .map(|index| {
                let t_us = shot_us - after_frame_us + index * 10_000;
                let (x_mm, y_mm) = mv4((t_us - shot_us) as f64 / 1_000_000.0);
                TracePoint {
                    x_mm,
                    y_mm,
                    t_us,
                    seq: (index + 200) as u64,
                    break_before: index == -200,
                    interpolated_join: false,
                }
            })
            .collect();
        let metrics = shot_metrics(
            &points,
            &target(),
            &AnalysisShot {
                x_mm: 5.0,
                y_mm: 0.0,
                score_int: 0,
                score_tenths: 0,
                inner_ten: false,
                counted_int: None,
                counted_tenths: None,
            },
            shot_us,
            None,
            (0.0, 0.0),
            &MetricParams::default(),
        );
        near(&metrics, "rel_v_mm_s", 10.0, 0.2);
        near(&metrics, "rel_a_mm_s2", 0.0, 1.0);
        near(&metrics, "rel_dir_deg", 90.0, 0.5);
        near(&metrics, "release_quality", 64.9, 0.5);
    }
}

#[test]
fn fr_met_003_mv14_time_since_reversal() {
    let points = trace_before_shot(2, |t| (2.0 * libm::sin(std::f64::consts::TAU * t), 0.0));
    let metrics = metrics_at_end(&points, &MetricParams::default());
    near(&metrics, "rel_since_reversal_ms", 250.0, 10.0);
}

#[test]
fn fr_met_003_release_quality_stationary() {
    let metrics = metrics_at_end(
        &trace_before_shot(2, |_| (0.0, 0.0)),
        &MetricParams::default(),
    );
    assert_eq!(metrics.number("release_quality"), Some(100.0));
    assert_eq!(metrics.number("rel_v_mm_s"), Some(0.0));
    assert_eq!(metrics.number("rel_since_reversal_ms"), None);
}

#[test]
fn fr_met_003_release_quality_uses_weights() {
    let mut settings = Settings::default();
    settings.metrics.release_quality_weights.v = 3.0;
    let params = MetricParams::from_settings(&settings.metrics, &settings.trace);
    let points = trace_before_shot(2, mv4);
    let custom = metrics_at_end(&points, &params);
    // v_w = 4 rings/s: the speed term is 12, not 24.
    near(&custom, "release_quality", 76.9, 0.5);
}

#[test]
fn fr_met_003_new_keys_are_registered_and_hidden_by_default() {
    let hold = [
        "hold_sd_mm",
        "hold_ellipse_area_mm2",
        "hold_ellipse_angle_deg",
        "hold_ratio_pct",
        "hold_freq_hz",
        "settling",
    ];
    let release = [
        "rel_v_mm_s",
        "rel_a_mm_s2",
        "rel_dir_deg",
        "rel_inward",
        "rel_since_reversal_ms",
        "coord_slope_mm_s",
        "shift_best_ms",
        "shift_best_tenths",
        "release_quality",
    ];
    for (keys, analyzer) in [(&hold[..], "core.hold"), (&release[..], "core.release")] {
        for key in keys {
            let definition = definition(key).unwrap_or_else(|| panic!("{key} is not registered"));
            assert_eq!(definition.analyzer, analyzer, "{key}");
            assert!(!definition.default_visible, "{key}");
            assert!(
                !definition.label.is_empty() && !definition.help.is_empty(),
                "{key}"
            );
        }
    }
}

#[test]
fn fr_met_008_mv15_episode_last_and_whole() {
    let (wide, narrow) = (circle(2.0, 1.0), circle(1.0, 1.0));
    let points = trace_before_shot(3, |t| if t < -1.0 { wide(t) } else { narrow(t) });
    let episode = episode_metrics(&points, &target(), 0, 3_000_000, &MetricParams::default());
    assert!((episode.duration_s - 3.0).abs() < 1e-9);
    let mr = |values: &MetricValues| match values.get("hold_mr_mm") {
        Some(MetricValue::Number(Some(value))) => value,
        other => panic!("hold_mr_mm = {other:?}"),
    };
    assert!(
        (mr(&episode.last) - 1.0).abs() <= 0.01,
        "{}",
        mr(&episode.last)
    );
    assert!(
        (mr(&episode.whole) - 1.667).abs() <= 0.01,
        "{}",
        mr(&episode.whole)
    );
    assert!(episode.last.get("hold_ellipse_area_mm2").is_some());
    // Most episodes do not start at 0. The same trace 5 s later.
    let mut later = points.clone();
    for point in &mut later {
        point.t_us += 5_000_000;
    }
    let (start, end) = (5_000_000, 8_000_000);
    let same = episode_metrics(&later, &target(), start, end, &MetricParams::default());
    assert!((same.duration_s - 3.0).abs() < 1e-9);
    assert!((mr(&same.last) - 1.0).abs() <= 0.01);
}

/// A camera gives no sample at the exact time of a shift. The curve then has
/// the score of the position between two samples, and no score in a gap.
#[test]
fn fr_met_010_shift_curve_between_the_samples() {
    // 1 mm each 100 ms on the x axis, a sample each 8 ms, 3 ms off the grid.
    let x_at = |t_us: i64| (t_us - 3_000_000) as f64 / 100_000.0;
    let mut points: Vec<TracePoint> = (0..200)
        .map(|index| 2_003_000 + index * 8000)
        .map(|t_us| TracePoint {
            t_us,
            x_mm: x_at(t_us),
            y_mm: 0.0,
            seq: 0,
            break_before: false,
            interpolated_join: false,
        })
        .collect();
    let shot_us = 3_000_000;
    let tenths = |x_mm| {
        let caliber = target().default_projectile_diameter_mm;
        let score = score_shot(&target(), x_mm, 0.0, caliber);
        Some(score.expect("score").score_tenths)
    };
    let curve = shift_curve(&points, &target(), shot_us);
    assert_eq!(curve.len(), 111);
    // The first time is before the first sample.
    assert_eq!((curve[0].offset_ms, curve[0].score_tenths), (-1000, None));
    for shift in &curve[1..] {
        let expected = tenths(x_at(shot_us + shift.offset_ms * 1000));
        assert_eq!(shift.score_tenths, expected, "{} ms", shift.offset_ms);
    }
    // A break, and then a gap without samples.
    let first = points.partition_point(|point| point.t_us < 2_500_000);
    points[first].break_before = true;
    points.retain(|point| !(2_700_000..2_900_000).contains(&point.t_us));
    let curve = shift_curve(&points, &target(), shot_us);
    let score = |offset_ms: i64| {
        let shift = curve.iter().find(|shift| shift.offset_ms == offset_ms);
        shift.expect("offset").score_tenths
    };
    assert_eq!(score(-500), None, "the break");
    assert!(score(-510).is_some() && score(-490).is_some());
    assert!(
        (-29..=-11).all(|step| score(step * 10).is_none()),
        "the gap"
    );
    assert!(score(-310).is_some() && score(-90).is_some());
}

/// The longest time between two samples with a score between them is 2.5
/// sample periods, with this value.
#[test]
fn fr_met_010_the_shift_curve_has_a_score_in_the_longest_join() {
    let score_in_join = |join_us: i64| {
        // A sample each 8 ms, and one time `join_us` from 2.503 s.
        let points: Vec<TracePoint> = (0..100)
            .map(|index| 2_503_000 - (99 - index) * 8000)
            .chain((0..100).map(|index| 2_503_000 + join_us + index * 8000))
            .map(|t_us| TracePoint {
                t_us,
                x_mm: 0.0,
                y_mm: 0.0,
                seq: 0,
                break_before: false,
                interpolated_join: false,
            })
            .collect();
        let curve = shift_curve(&points, &target(), 3_000_000);
        let shift = curve.iter().find(|shift| shift.offset_ms == -490);
        shift.expect("offset").score_tenths
    };
    assert_eq!(score_in_join(20_000), Some(109));
    assert_eq!(score_in_join(20_001), None);
}

/// FR-MET-005: the timeline has the same limit. The aim is still, and it
/// moves only between the two samples of the join.
#[test]
fn fr_met_005_the_timeline_has_a_speed_in_the_longest_join() {
    let join = |join_us: i64| {
        let points: Vec<TracePoint> = (0..200)
            .map(|index| TracePoint {
                t_us: index * 8000 + if index < 100 { 0 } else { join_us - 8000 },
                x_mm: if index < 100 { 0.0 } else { 2.0 },
                y_mm: 0.0,
                seq: 0,
                break_before: false,
                interpolated_join: false,
            })
            .collect();
        let line = timeline(&points, &target(), 0);
        let point = &line[100];
        let smooth = point.speed_smooth_mm_s.expect("smoothed speed");
        (point.speed_mm_s, smooth > 1.0, point.break_before)
    };
    assert_eq!(join(20_000), (Some(100.0), true, false));
    assert_eq!(join(20_001), (None, false, true));
}

/// FR-MET-002: a session keeps the values of its settings, and not the
/// defaults.
#[test]
fn fr_met_002_the_metric_settings_have_the_values_of_the_settings() {
    let mut settings = Settings::default();
    settings.metrics.control_time_ms = 1500;
    settings.trace.trace_gap_ms = 250;
    settings.trace.post_shot_ms = 1700;
    let kept = MetricSettings::from_settings(&settings);
    assert_eq!(kept.metrics, settings.metrics);
    assert_eq!(
        (kept.trace.trace_gap_ms, kept.trace.post_shot_ms),
        (250, 1700)
    );
    assert_eq!(kept.post_shot_us(), 1_700_000);
    assert_eq!(
        kept.params(),
        MetricParams::from_settings(&settings.metrics, &settings.trace)
    );
    assert_eq!(kept.params().control_ms, 1500);
    let json = serde_json::to_string(&kept).expect("JSON");
    assert_eq!(MetricSettings::from_json(&json), Ok(kept));
}

/// A hold of 3 s on a circle of radius 1 mm, between the way onto the target
/// and the way off it.
fn raise_hold_lower(t: f64) -> (f64, f64) {
    let (x, y) = circle(1.0, 1.0)(t);
    let away = (-4.5 - t).max(t + 1.5).max(0.0) * 100.0;
    (x, y + away)
}

#[test]
fn fr_met_008_steadiest_window_is_without_the_way_off_the_target() {
    let points = trace_before_shot(6, raise_hold_lower);
    let params = MetricParams::default();
    let episode = episode_metrics(&points, &target(), 0, 6_000_000, &params);
    let mr = |values: &MetricValues| match values.get("hold_mr_mm") {
        Some(MetricValue::Number(Some(value))) => value,
        other => panic!("hold_mr_mm = {other:?}"),
    };
    let steadiest = mr(episode.steadiest.as_ref().expect("a window"));
    assert!((steadiest - 1.0).abs() <= 0.01, "{steadiest}");
    assert!(mr(&episode.last) > 20.0, "{}", mr(&episode.last));
    assert_eq!(episode.control_ms, 1000);
}

#[test]
fn fr_met_008_a_short_episode_or_a_gap_has_no_steadiest_window() {
    let mut points = trace_before_shot(6, raise_hold_lower);
    let params = MetricParams::default();
    let metrics = |points: &[TracePoint], end_us| {
        episode_metrics(points, &target(), 0, end_us, &params).steadiest
    };
    assert_eq!(metrics(&points, 900_000), None);
    // Frames are missing for 2 s of each 2.5 s.
    points.retain(|point| point.t_us % 2_500_000 < 500_000);
    assert_eq!(metrics(&points, 6_000_000), None);
}

/// An imported session can have an episode of 285 years (2^53 µs). The search
/// then had 10^11 windows, and the station gave no answer.
#[test]
fn fr_met_008_long_time_without_samples_does_not_change_the_steadiest_window() {
    let mut points = trace_before_shot(6, raise_hold_lower);
    let params = MetricParams::default();
    let metrics = |points: &[TracePoint], start_us, end_us| {
        episode_metrics(points, &target(), start_us, end_us, &params).steadiest
    };
    let steadiest = metrics(&points, 0, 6_000_000);
    assert!(steadiest.is_some());
    let (before, after) = (-9_007_199_254_700_000, 9_007_199_254_700_000);
    assert_eq!(metrics(&points, before, after), steadiest);
    // The same hold again after a long time: the first one wins.
    let mut again = points.clone();
    for point in &mut again {
        point.t_us += 1_000_000_000_000_000;
    }
    points.extend(again);
    assert_eq!(metrics(&points, before, after), steadiest);
}

fn mv16(t: f64) -> (f64, f64) {
    let x = if t < -10.0 {
        500.0
    } else if t < -8.0 {
        60.0
    } else if t < -6.0 {
        28.0
    } else {
        0.0
    };
    (x, 0.0)
}

#[test]
fn fr_met_002_mv16_aiming_zone_options() {
    use crate::settings::AimingZone;
    let points = trace_before_shot(12, mv16);
    for (zone, expected) in [
        (AimingZone::Card, 10.0),
        (AimingZone::BlackX2, 8.0),
        (AimingZone::ScoringArea, 6.0),
        (AimingZone::Episode, 12.0),
    ] {
        let params = MetricParams {
            aiming_zone: zone,
            ..MetricParams::default()
        };
        let metrics = metrics_at_end(&points, &params);
        near(&metrics, "aiming_time_s", expected, 0.01);
    }
}

fn center_shot(x_mm: f64, kind: crate::session::ShotKind, series: u32) -> CenterShot {
    CenterShot {
        x_mm,
        y_mm: 0.0,
        kind,
        series,
        valid: true,
    }
}

#[test]
fn fr_met_002_mv17_ten_a_center_options() {
    use crate::session::ShotKind::{Match, Sighter};
    use crate::settings::TenACenter;
    let shots = [
        center_shot(-10.0, Sighter, 0),
        center_shot(0.0, Match, 1),
        center_shot(2.0, Match, 1),
        center_shot(5.0, Match, 2),
    ];
    let close = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3;
    let session = shot_centers(&shots, TenACenter::MpiSession);
    assert!(
        close(session[3].ten_a, (7.0 / 3.0, 0.0)),
        "{:?}",
        session[3]
    );
    assert!(close(session[0].ten_a, (-10.0, 0.0)), "{:?}", session[0]);
    let series = shot_centers(&shots, TenACenter::MpiSeries);
    assert!(close(series[3].ten_a, (5.0, 0.0)), "{:?}", series[3]);
    let causal = shot_centers(&shots, TenACenter::MpiCausal);
    assert!(close(causal[3].ten_a, (1.0, 0.0)), "{:?}", causal[3]);
    // The first match shot has no earlier shot of its group.
    assert!(close(causal[1].ten_a, (0.0, 0.0)), "{:?}", causal[1]);
    // The group MPI does not depend on the mode.
    for centers in [&session, &series, &causal] {
        assert!(close(centers[3].mpi, (7.0 / 3.0, 0.0)));
    }
    // A shot that is not valid is not in its group's MPI.
    let mut invalid = shots;
    invalid[3].valid = false;
    let centers = shot_centers(&invalid, TenACenter::MpiSession);
    assert!(close(centers[3].ten_a, (1.0, 0.0)), "{:?}", centers[3]);
    // The hold before the next shot has the centre of the kind group of that shot.
    let next = |kind| crate::metrics::kind_center(&invalid, kind);
    assert!(close(next(Match), (1.0, 0.0)));
    assert!(close(next(crate::session::ShotKind::Practice), (1.0, 0.0)));
    assert!(close(next(Sighter), (-10.0, 0.0)));
    assert_eq!(next(crate::session::ShotKind::Calibration), (0.0, 0.0));
}

#[test]
fn nfr_rel_002_fr_met_002_center_metrics_equal_the_full_metrics() {
    use crate::settings::{DaMode, TenACenter};
    // A wobbling trace with 1 s after the shot, so the follow-through
    // windows have samples too.
    let points: Vec<TracePoint> = (0..=700)
        .map(|index| {
            let t = f64::from(index) / 100.0;
            TracePoint {
                x_mm: 3.0 * libm::sin(t * 2.1) + 0.4,
                y_mm: 2.0 * libm::cos(t * 1.3) - 0.7,
                t_us: i64::from(index) * 10_000,
                seq: index as u64,
                break_before: index == 0,
                interpolated_join: false,
            }
        })
        .collect();
    let shot = AnalysisShot {
        x_mm: 1.2,
        y_mm: -0.8,
        score_int: 10,
        score_tenths: 102,
        inner_ten: false,
        counted_int: None,
        counted_tenths: None,
    };
    let centers = ShotCenters {
        ten_a: (0.9, -0.2),
        mpi: (1.5, 0.3),
    };
    for ten_a_center in [TenACenter::MpiSession, TenACenter::Aap] {
        for da_mode in [DaMode::CenterToShot, DaMode::AapToShot, DaMode::MpiToShot] {
            let params = MetricParams {
                ten_a_center,
                da_mode,
                ..MetricParams::default()
            };
            let args = (&points[..], &target(), &shot, 6_000_000, Some(1_000_000));
            let full = shot_metrics(args.0, args.1, args.2, args.3, args.4, centers, &params);
            let part = center_metrics(args.0, args.1, args.2, args.3, args.4, centers, &params);
            assert_eq!(part.control_ms, full.control_ms);
            let keys: Vec<&str> = part.values.iter().map(|(key, _)| *key).collect();
            for key in ["p10a0", "p10a5", "da_mm"] {
                assert!(keys.contains(&key), "{key} is missing in {keys:?}");
            }
            for (key, value) in part.values.iter() {
                assert_eq!(Some(*value), full.values.get(key), "{key}");
            }
        }
    }
}

/// The reference of `shot_centers`: each centre is the mean over all
/// shots, so the work is quadratic in the shot count (docs/11 §2.2).
fn reference_centers(shots: &[CenterShot], mode: crate::settings::TenACenter) -> Vec<ShotCenters> {
    use crate::session::ShotKind;
    use crate::settings::TenACenter;
    let group = |kind: ShotKind| match kind {
        ShotKind::Match | ShotKind::Practice => 0,
        ShotKind::Sighter => 1,
        ShotKind::Calibration => 2,
    };
    let mpi = |take: &dyn Fn(usize, &CenterShot) -> bool| {
        let (mut x, mut y, mut n) = (0.0, 0.0, 0_usize);
        for (index, shot) in shots.iter().enumerate() {
            if shot.valid && take(index, shot) {
                x += shot.x_mm;
                y += shot.y_mm;
                n += 1;
            }
        }
        if n == 0 {
            (0.0, 0.0)
        } else {
            (x / n as f64, y / n as f64)
        }
    };
    shots
        .iter()
        .enumerate()
        .map(|(own, shot)| {
            let same = |_: usize, other: &CenterShot| group(other.kind) == group(shot.kind);
            let group_mpi = mpi(&same);
            let ten_a = match mode {
                TenACenter::MpiSession | TenACenter::Aap => group_mpi,
                TenACenter::MpiSeries => {
                    mpi(&|i, other| same(i, other) && other.series == shot.series)
                }
                TenACenter::MpiCausal => mpi(&|i, other| same(i, other) && i < own),
            };
            ShotCenters {
                ten_a,
                mpi: group_mpi,
            }
        })
        .collect()
}

proptest::proptest! {
    /// NFR-REL-002: `shot_centers` is linear in the shot count (the live
    /// session recomputes the centres after each shot) and gives the same
    /// values, bit for bit, as the quadratic reference.
    #[test]
    fn nfr_rel_002_fr_met_002_shot_centers_match_the_quadratic_reference(
        raw in proptest::collection::vec(
            (-50.0_f64..50.0, -50.0_f64..50.0, 0_u8..4, 0_u32..5, proptest::bool::weighted(0.8)),
            0..60,
        )
    ) {
        use crate::session::ShotKind;
        use crate::settings::TenACenter;
        let kinds = [ShotKind::Match, ShotKind::Practice, ShotKind::Sighter, ShotKind::Calibration];
        let shots: Vec<CenterShot> = raw
            .iter()
            .map(|&(x_mm, y_mm, kind, series, valid)| CenterShot {
                x_mm,
                y_mm,
                kind: kinds[usize::from(kind)],
                series,
                valid,
            })
            .collect();
        for mode in [TenACenter::MpiSession, TenACenter::MpiSeries, TenACenter::MpiCausal, TenACenter::Aap] {
            proptest::prop_assert_eq!(shot_centers(&shots, mode), reference_centers(&shots, mode));
        }
    }
}

#[test]
fn fr_met_002_aap_center_mode() {
    use crate::settings::TenACenter;
    let points = trace_before_shot(2, |_| (3.0, 0.0));
    let at_mpi = metrics_at_end(&points, &MetricParams::default());
    assert_eq!(at_mpi.number("p10a0"), Some(0.0));
    let params = MetricParams {
        ten_a_center: TenACenter::Aap,
        ..MetricParams::default()
    };
    let at_aap = metrics_at_end(&points, &params);
    assert_eq!(at_aap.number("p10a0"), Some(100.0));
}

#[test]
fn fr_met_002_mv18_da_options() {
    use crate::settings::DaMode;
    let points = trace_before_shot(2, |_| (1.0, 0.0));
    let shot = AnalysisShot {
        x_mm: 3.0,
        y_mm: 0.0,
        score_int: 0,
        score_tenths: 0,
        inner_ten: false,
        counted_int: None,
        counted_tenths: None,
    };
    let centers = ShotCenters {
        ten_a: (0.0, 0.0),
        mpi: (2.0, 0.0),
    };
    for (mode, expected) in [
        (DaMode::CenterToShot, 3.0),
        (DaMode::AapToShot, 2.0),
        (DaMode::MpiToShot, 1.0),
    ] {
        let params = MetricParams {
            da_mode: mode,
            ..MetricParams::default()
        };
        let m = shot_metrics(&points, &target(), &shot, 2_000_000, None, centers, &params);
        near(&m, "da_mm", expected, 1e-9);
        near(&m, "aap_dev_mm", 2.0, 1e-9);
        near(&m, "aap_off_mm", 1.0, 1e-9);
    }
}

#[test]
fn fr_met_002_mv19_s2_window() {
    let points = trace_before_shot(2, |t| (if t < -0.4 { 0.0 } else { 10.0 * (t + 0.4) }, 0.0));
    near(
        &metrics_at_end(&points, &MetricParams::default()),
        "s2_mm_s",
        10.0,
        0.2,
    );
    let params = MetricParams {
        s2_window_ms: 500,
        ..MetricParams::default()
    };
    near(&metrics_at_end(&points, &params), "s2_mm_s", 8.0, 0.2);
}

/// docs/03 §3 parity: `p10_5`, `p10a5` (zone d ≤ S10 − 0.5·w, AR 1.25 mm)
/// and `L250` (trace length over W[−250, 0]) give their values.
#[test]
fn fr_met_001_p10_5_p10a5_and_l250_values() {
    // Stationary at 1 mm: inside the 10.5 zone (1.25 mm).
    let inside = metrics_at_end(
        &trace_before_shot(2, |_| (1.0, 0.0)),
        &MetricParams::default(),
    );
    assert_eq!(inside.number("p10_5"), Some(100.0));
    assert_eq!(inside.number("p10a5"), Some(100.0));
    // Stationary at 2 mm: inside 10.0 (2.5 mm), outside 10.5.
    let points = trace_before_shot(2, |_| (2.0, 0.0));
    let outside = metrics_at_end(&points, &MetricParams::default());
    assert_eq!(outside.number("p10_0"), Some(100.0));
    assert_eq!(outside.number("p10_5"), Some(0.0));
    assert_eq!(outside.number("p10a5"), Some(0.0));
    // With the 10a centre at the aim point, p10a5 is 100.
    let last = points.last().expect("points");
    let centred = shot_metrics(
        &points,
        &target(),
        &AnalysisShot {
            x_mm: 2.0,
            y_mm: 0.0,
            score_int: 10,
            score_tenths: 102,
            inner_ten: false,
            counted_int: None,
            counted_tenths: None,
        },
        last.t_us,
        None,
        (2.0, 0.0),
        &MetricParams::default(),
    );
    assert_eq!(centred.number("p10a5"), Some(100.0));
    assert_eq!(centred.number("p10_5"), Some(0.0));
    // Half and half: the last second at 1 mm, the second before at 2 mm.
    let split = metrics_at_end(
        &trace_before_shot(3, |t| (if t < -0.5 { 2.0 } else { 1.0 }, 0.0)),
        &MetricParams::default(),
    );
    near(&split, "p10_5", 50.0, 1.0);
    // L250 at 10 mm/s: 2.5 mm in the last 250 ms.
    let moving = trace_before_shot(2, |t| (if t < -0.4 { 0.0 } else { 10.0 * (t + 0.4) }, 0.0));
    near(
        &metrics_at_end(&moving, &MetricParams::default()),
        "l250_mm",
        2.5,
        0.1,
    );
}

#[test]
fn fr_met_002_params_copy_every_metric_setting() {
    use crate::settings::{AimingZone, DaMode, TenACenter};
    let mut settings = Settings::default();
    let m = &mut settings.metrics;
    m.control_time_ms = 1500;
    m.s2_window_ms = 400;
    m.speed_smoothing_ms = 30;
    m.followthrough_ms = 700;
    m.aiming_zone = AimingZone::BlackX2;
    m.ten_a_center = TenACenter::MpiSeries;
    m.da_mode = DaMode::MpiToShot;
    m.release_quality_weights.v = 2.0;
    let p = MetricParams::from_settings(&settings.metrics, &settings.trace);
    assert_eq!(
        (
            p.control_ms,
            p.s2_window_ms,
            p.speed_smoothing_ms,
            p.followthrough_ms
        ),
        (1500, 400, 30, 700)
    );
    assert_eq!(
        (p.aiming_zone, p.ten_a_center, p.da_mode),
        (
            AimingZone::BlackX2,
            TenACenter::MpiSeries,
            DaMode::MpiToShot
        )
    );
    assert_eq!(p.release_weights.v, 2.0);
}

#[test]
fn fr_met_010_mv20_circle_window() {
    let points = trace_before_shot(2, circle(1.0, 1.0));
    let w = window_metrics(&points, &target(), 1_000_000, 2_000_000, 20);
    assert!((w.mean_distance_mm.expect("mean") - 1.0).abs() <= 0.01);
    assert_eq!(w.p10_pct, Some(100.0));
    assert!((w.length_mm.expect("length") - 6.27).abs() <= 0.06);
    assert!((w.speed_mm_s.expect("speed") - 6.27).abs() <= 0.06);
    assert_eq!(w.covered_ms, 1000.0);
}

#[test]
fn fr_met_010_mv21_linear_window() {
    let points = trace_before_shot(2, |t| (if t < -0.5 { 0.0 } else { 10.0 * (t + 0.5) }, 0.0));
    let w = window_metrics(&points, &target(), 1_500_000, 2_000_000, 20);
    assert!(
        (w.mean_distance_mm.expect("mean") - 2.5).abs() <= 0.1,
        "{w:?}"
    );
    assert!((w.p10_pct.expect("p10") - 50.0).abs() <= 2.0, "{w:?}");
    assert!((w.length_mm.expect("length") - 5.0).abs() <= 0.1, "{w:?}");
    assert!((w.speed_mm_s.expect("speed") - 10.0).abs() <= 0.2, "{w:?}");
}

#[test]
fn fr_met_010_empty_window() {
    let points = trace_before_shot(2, |_| (0.0, 0.0));
    let w = window_metrics(&points, &target(), 5_000_000, 6_000_000, 20);
    assert_eq!(w.covered_ms, 0.0);
    assert_eq!(
        (w.mean_distance_mm, w.p10_pct, w.speed_mm_s, w.length_mm),
        (None, None, None, None)
    );
}

/// docs/11 §1: a shot without a trace has no trace length, no speed and no
/// time share. The value 0 would mean an aim point that did not move.
#[test]
fn fr_met_001_a_window_without_samples_gives_no_value() {
    let shot = AnalysisShot {
        x_mm: 1.0,
        y_mm: 2.0,
        score_int: 10,
        score_tenths: 100,
        inner_ten: false,
        counted_int: None,
        counted_tenths: None,
    };
    let metrics = shot_metrics(
        &[],
        &target(),
        &shot,
        2_000_000,
        None,
        (0.0, 0.0),
        &MetricParams::default(),
    );
    for key in [
        "l_mm",
        "l250_mm",
        "s1_mm_s",
        "s2_mm_s",
        "p10_0",
        "hold_mr_mm",
    ] {
        assert_eq!(metrics.number(key), None, "{key}");
    }
    assert_eq!(metrics.number("coverage_pct"), Some(0.0));
    assert!(metrics.number("da_mm").is_some());
}

/// docs/11 §4: the times between the shots. Two shots have one interval and
/// no deviation. Shots at the same time have no stability.
#[test]
fn fr_met_005_the_intervals_of_few_or_equal_shot_times() {
    let none = timing_analysis(&[5_000_000]);
    assert_eq!(
        (none.duration_s, none.average_interval_s, none.interval_sd_s),
        (0.0, None, None)
    );
    let one = timing_analysis(&[10_000_000, 30_000_000]);
    assert_eq!((one.duration_s, one.average_interval_s), (20.0, Some(20.0)));
    assert_eq!(
        (one.interval_sd_s, one.interval_stability_pct),
        (None, None)
    );
    // Intervals 20 s and 40 s: average 30 s, deviation √(100 + 100).
    let two = timing_analysis(&[10_000_000, 30_000_000, 70_000_000]);
    let sd = two.interval_sd_s.expect("deviation");
    assert!((sd - 200.0_f64.sqrt()).abs() < 1e-9, "{sd}");
    let equal = timing_analysis(&[10_000_000; 3]);
    assert_eq!(equal.average_interval_s, Some(0.0));
    assert_eq!(equal.interval_stability_pct, None);
}

/// The smoothed speed of the timeline does not use a movement over a break
/// of the trace, also when the trace has only a long gap without a mark.
#[test]
fn fr_met_005_the_smoothed_speed_ends_at_a_break_and_at_a_gap() {
    let point = |index: i64, x_mm: f64, t_us: i64, break_before: bool| TracePoint {
        x_mm,
        y_mm: 0.0,
        t_us,
        seq: index.unsigned_abs(),
        break_before,
        interpolated_join: false,
    };
    // Each part moves with 100 mm/s. The jumps between the parts are long.
    let points: Vec<_> = (0..15)
        .map(|index| {
            let part = index / 5;
            let gap_us = if part == 2 { 200_000 } else { 0 };
            point(
                index,
                index as f64 + part as f64 * 50.0,
                index * 10_000 + gap_us,
                index == 0 || index == 5,
            )
        })
        .collect();
    // The last point is alone after a gap: it has no speed.
    let mut with_last = points;
    with_last.push(point(15, 500.0, 900_000, false));
    let mut timeline = timeline(&with_last, &target(), 0);
    let last = timeline.pop().expect("last point");
    assert_eq!((last.speed_mm_s, last.speed_smooth_mm_s), (None, None));
    for (index, point) in timeline.iter().enumerate() {
        let speed = point.speed_smooth_mm_s.expect("speed");
        assert!((speed - 100.0).abs() < 1e-6, "{index}: {speed}");
        assert_eq!(point.speed_mm_s.is_none(), index % 5 == 0, "{index}");
    }
}

/// The exact values of each timeline point. An interval of exactly the gap
/// limit (2.5 × the median period) is no gap.
#[test]
fn fr_met_005_the_values_of_the_timeline_points() {
    let point = |x_mm: f64, y_mm: f64, t_us: i64| TracePoint {
        x_mm,
        y_mm,
        t_us,
        seq: t_us.unsigned_abs(),
        break_before: false,
        interpolated_join: false,
    };
    let points = [
        point(1.0, 2.0, 100_000),
        point(4.0, 6.0, 110_000),
        point(4.0, 6.0, 120_000),
        point(4.0, 3.0, 130_000),
        // 25 ms is the limit, 25.001 ms is a gap.
        point(9.0, 15.0, 155_000),
        point(0.0, 0.0, 180_001),
        // Two samples with the same time have no speed.
        point(3.0, 4.0, 180_001),
    ];
    let timeline = timeline(&points, &target(), 120_000);
    let speeds: Vec<_> = timeline.iter().map(|point| point.speed_mm_s).collect();
    assert_eq!(
        speeds,
        [
            None,
            Some(500.0),
            Some(0.0),
            Some(300.0),
            Some(520.0),
            None,
            None
        ]
    );
    for (point, speed) in timeline.iter().zip(&speeds) {
        assert_eq!(point.break_before, speed.is_none());
    }
    assert_eq!(timeline[0].relative_s, -0.02);
    assert_eq!(timeline[4].relative_s, 0.035);
    assert_eq!(timeline[6].distance_mm, 5.0);
    assert!((timeline[1].distance_mm - 52.0_f64.sqrt()).abs() < 1e-12);
    assert!(timeline[5].score_tenths > timeline[4].score_tenths);
}
