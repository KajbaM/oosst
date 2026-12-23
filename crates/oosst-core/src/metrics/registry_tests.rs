//! Analyzer and metric registry tests (FR-EXT-003, FR-MET-009) and the
//! vectors of the metrics added with the registry (FR-MET-001).

use super::*;

fn target() -> Target {
    serde_json::from_str(include_str!(
        "../../../../data/targets/issf_10m_air_rifle.json"
    ))
    .expect("target")
}

/// Still at (1, 0) until the shot at 2 s, then +10 mm/s along x for
/// 0.5 s, then still at (6, 0) until 3 s.
fn still_then_moving() -> Vec<TracePoint> {
    (0..=300)
        .map(|index| {
            let t = index * 10_000;
            let x = 1.0 + ((t - 2_000_000).clamp(0, 500_000) as f64 / 1_000_000.0) * 10.0;
            TracePoint {
                x_mm: x,
                y_mm: 0.0,
                t_us: t,
                seq: index as u64,
                break_before: index == 0,
                interpolated_join: false,
            }
        })
        .collect()
}

fn shot(x_mm: f64) -> AnalysisShot {
    AnalysisShot {
        x_mm,
        y_mm: 0.0,
        score_int: 10,
        score_tenths: 106,
        inner_ten: false,
        counted_int: None,
        counted_tenths: None,
    }
}

#[test]
fn fr_ext_003_every_registered_metric_comes_from_its_analyzer() {
    let target = target();
    let points = still_then_moving();
    let shot = shot(1.0);
    let params = MetricParams::default();
    let ctx = ShotContext::new(
        &points,
        &target,
        &shot,
        2_000_000,
        Some(0),
        (0.0, 0.0),
        &params,
    );
    let mut ids: Vec<&str> = ANALYZERS.iter().map(|a| a.id()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), ANALYZERS.len(), "analyzer ids are unique");
    let mut produced = Vec::new();
    for analyzer in ANALYZERS {
        assert!(analyzer.id().starts_with("core."));
        assert_eq!(analyzer.required_streams(), &[StreamKind::Aim]);
        let window = analyzer.window(&params);
        assert!(window.from_ms.is_none_or(|from| from < window.to_ms));
        let mut out = MetricValues::default();
        analyzer.compute(&ctx, &mut out);
        for (key, _) in out.iter() {
            if FLAGS.contains(key) {
                continue;
            }
            let definition = definition(key).unwrap_or_else(|| panic!("{key} is not registered"));
            assert_eq!(definition.analyzer, analyzer.id(), "{key}");
            produced.push(*key);
        }
    }
    let mut keys: Vec<&str> = DEFINITIONS.iter().map(|d| d.key).collect();
    produced.sort_unstable();
    keys.sort_unstable();
    assert_eq!(produced, keys, "each definition has exactly one analyzer");
    // Without the aim stream, no analyzer runs.
    assert_eq!(run_analyzers(&ctx, &[]).iter().count(), 0);
}

#[test]
fn fr_met_009_registry_has_name_unit_format_and_help_for_every_metric() {
    let mut keys: Vec<&str> = DEFINITIONS.iter().map(|d| d.key).collect();
    keys.dedup();
    assert_eq!(keys.len(), DEFINITIONS.len());
    for d in DEFINITIONS {
        assert!(!d.label.is_empty() && !d.short.is_empty(), "{}", d.key);
        assert!(d.help.len() > 10 && d.help.ends_with('.'), "{}", d.key);
        assert!(d.decimals <= 3, "{}", d.key);
    }
    // The order and the JSON fields of the first registry stay the same.
    let first = [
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
        "aap_dev_mm",
        "aap_off_mm",
        "hold_mr_mm",
        "interval_s",
        "coverage_pct",
        "s2_coverage_pct",
        "followthrough_mm",
    ];
    assert_eq!(&keys[..first.len()], &first);
    let json = serde_json::to_value(definitions()).unwrap();
    assert_eq!(json[0]["key"], "aiming_time_s");
    assert_eq!(json[0]["label"], "Aiming time");
    assert_eq!(json[0]["unit"], "s");
    assert_eq!(json[0]["short"], "T");
    assert_eq!(json[1]["decimals"], 1);
    assert_eq!(json[0]["analyzer"], "core.timing");
    assert!(json[0]["help"].as_str().is_some());
    assert_eq!(
        AnalysisPreferences::default().visible_metrics,
        ["aiming_time_s", "p10_0", "p10a0", "s1_mm_s", "aap_dev_mm"]
    );
}

#[test]
fn fr_met_009_shot_metrics_json_keeps_the_old_shape_and_adds_registered_keys() {
    let target = target();
    let points = still_then_moving();
    let m = shot_metrics(
        &points,
        &target,
        &shot(1.0),
        2_000_000,
        None,
        (0.0, 0.0),
        &MetricParams::default(),
    );
    let json = serde_json::to_value(&m).unwrap();
    let object = json.as_object().unwrap();
    for definition in DEFINITIONS {
        assert!(object.contains_key(definition.key), "{}", definition.key);
    }
    assert_eq!(json["control_ms"], 1000);
    assert_eq!(json["low_coverage"], false);
    assert!(json["interval_s"].is_null());
    for always in [
        "l_mm",
        "l250_mm",
        "da_mm",
        "coverage_pct",
        "s2_coverage_pct",
    ] {
        assert!(json[always].is_number(), "{always}");
    }
    assert_eq!(object.len(), DEFINITIONS.len() + FLAGS.len() + 1);
}

#[test]
fn fr_met_001_follow_through_direction_and_hold_spread_vectors() {
    let target = target();
    let points = still_then_moving();
    let params = MetricParams::default();
    assert_eq!(params.followthrough_ms, 500);
    let m = shot_metrics(
        &points,
        &target,
        &shot(1.0),
        2_000_000,
        None,
        (0.0, 0.0),
        &params,
    );
    // The shot at (1, 0) is at 90° (3 o'clock).
    assert_eq!(m.number("dir_deg"), Some(90.0));
    // A still hold: AAP = (1, 0) and no spread.
    assert_eq!(m.number("hold_sd_x_mm"), Some(0.0));
    assert_eq!(m.number("hold_sd_y_mm"), Some(0.0));
    // W[0, 500 ms] at 10 mm/s.
    assert!((m.number("ft_speed_mm_s").unwrap() - 10.0).abs() < 0.05);
    // W[0, 250 ms] with forward-hold weights: mean x = 1 + 1.2.
    assert!((m.number("followthrough_mm").unwrap() - 1.2).abs() < 0.01);
    // W[250, 500 ms]: mean x = 1 + 3.7, so 3.7 mm from the AAP.
    assert!((m.number("ft_return_mm").unwrap() - 3.7).abs() < 0.01);
}

#[test]
fn fr_met_001_hold_spread_of_a_circle_is_its_radius_over_root_two() {
    let target = target();
    let points: Vec<_> = (0..=200)
        .map(|index| {
            let angle = index as f64 / 100.0 * std::f64::consts::TAU;
            TracePoint {
                x_mm: 2.0 * libm::cos(angle),
                y_mm: 2.0 * libm::sin(angle),
                t_us: index * 10_000,
                seq: index as u64,
                break_before: index == 0,
                interpolated_join: false,
            }
        })
        .collect();
    let m = shot_metrics(
        &points,
        &target,
        &shot(2.0),
        2_000_000,
        None,
        (0.0, 0.0),
        &MetricParams::default(),
    );
    let expected = 2.0 / std::f64::consts::SQRT_2;
    assert!((m.number("hold_sd_x_mm").unwrap() - expected).abs() < 0.01);
    assert!((m.number("hold_sd_y_mm").unwrap() - expected).abs() < 0.01);
    // No samples after the shot: no follow-through values.
    assert_eq!(m.number("ft_speed_mm_s"), None);
    assert_eq!(m.number("ft_return_mm"), None);
}

#[test]
fn fr_met_011_preset_sets_come_from_the_core() {
    let presets = metric_presets();
    let ids: Vec<&str> = presets.iter().map(|preset| preset.id).collect();
    assert_eq!(ids, ["default", "aiming", "shot_release", "scoring"]);
    // The default is the registry keys with `default_visible`.
    assert_eq!(presets[0].keys, default_visible_keys());
    assert_eq!(
        presets[0].keys,
        AnalysisPreferences::default().visible_metrics
    );
    let order = |key: &str| DEFINITIONS.iter().position(|d| d.key == key);
    for (id, keys) in PRESET_SETS {
        for key in *keys {
            assert!(order(key).is_some(), "{id}: {key} is not a registry key");
        }
        let preset = presets.iter().find(|preset| preset.id == *id).expect(id);
        assert!(preset.keys.len() >= 5, "{id}");
        assert_eq!(preset.keys.len(), keys.len(), "{id}: no duplicate keys");
        // The keys of a preset are in registry order.
        let positions: Vec<usize> = preset.keys.iter().filter_map(|key| order(key)).collect();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{id}");
        assert!(AnalysisPreferences {
            visible_metrics: preset.keys.clone(),
            ..AnalysisPreferences::default()
        }
        .validate()
        .is_ok());
    }
    // The three sets that the project owner reviews (docs/11 §2.6).
    let keys = |id: &str| {
        presets
            .iter()
            .find(|preset| preset.id == id)
            .unwrap()
            .keys
            .clone()
    };
    assert_eq!(
        keys("aiming"),
        [
            "aiming_time_s",
            "p10_0",
            "p10a0",
            "p10_5",
            "s1_mm_s",
            "l_mm",
            "hold_mr_mm",
            "hold_sd_mm",
            "hold_ratio_pct",
            "settling"
        ]
    );
    assert_eq!(
        keys("shot_release"),
        [
            "s2_mm_s",
            "l250_mm",
            "followthrough_mm",
            "ft_speed_mm_s",
            "rel_v_mm_s",
            "rel_a_mm_s2",
            "rel_dir_deg",
            "rel_inward",
            "coord_slope_mm_s",
            "release_quality"
        ]
    );
    assert_eq!(
        keys("scoring"),
        [
            "da_mm",
            "aap_dev_mm",
            "aap_off_mm",
            "interval_s",
            "dir_deg",
            "shift_best_ms",
            "shift_best_tenths"
        ]
    );
    let json = serde_json::to_value(&presets).unwrap();
    assert_eq!(json[1]["id"], "aiming");
    assert_eq!(json[1]["keys"][0], "aiming_time_s");
}

/// FR-MET-001 "Recoil flag" (docs/11 §2.5): only a `cartridge` shot has it.
#[test]
fn fr_met_001_only_a_cartridge_shot_has_the_recoil_flag() {
    use crate::audio::FireMode;
    let (target, points) = (target(), still_then_moving());
    for (mode, recoil) in [
        (Some(FireMode::Cartridge), true),
        (Some(FireMode::Air), false),
        (Some(FireMode::Dry), false),
        (None, false),
    ] {
        let params = MetricParams::default().for_fire_mode(mode);
        let m = shot_metrics(
            &points,
            &target,
            &shot(1.0),
            2_000_000,
            None,
            (0.0, 0.0),
            &params,
        );
        assert_eq!(m.flag(RECOIL), recoil, "{mode:?}");
    }
}

/// A3, FR-MET-009: the default columns of the shot table are the three
/// columns of the table itself and registry keys.
#[test]
fn fr_met_009_shot_table_columns_are_registry_keys() {
    assert_eq!(SHOT_TABLE_COLUMNS[..3], ["no", "d", "r"]);
    for key in &SHOT_TABLE_COLUMNS[3..] {
        assert!(definition(key).is_some(), "{key}");
    }
}
