#[test]
fn fr_det_008_pct_of_width_gives_px_of_the_frame() {
    assert!((super::pct_of_width(0.5, 1280) - 6.4).abs() < 1e-12);
    assert!((super::pct_of_width(0.5, 640) - 3.2).abs() < 1e-12);
}

#[test]
fn fr_det_017_width_pct_of_px_is_the_inverse() {
    assert!((super::width_pct_of_px(6.4, 1280) - 0.5).abs() < 1e-12);
    assert!((super::pct_of_width(super::width_pct_of_px(85.0, 1920), 1920) - 85.0).abs() < 1e-9);
    assert_eq!(super::width_pct_of_px(85.0, 0), 0.0);
}

#[test]
fn fr_pro_002_gun_type_gives_the_live_fire_mode() {
    assert_eq!(super::live_fire_mode("air_rifle"), "air");
    assert_eq!(super::live_fire_mode("other"), "air");
    assert_eq!(super::live_fire_mode("pistol_22"), "cartridge");
    assert_eq!(super::live_fire_mode("pistol_cf"), "cartridge");
    assert_eq!(super::live_fire_mode("unknown"), "air");
}

#[test]
fn fr_hist_002_wasm_progress_exports() {
    let groups: serde_json::Value = serde_json::from_str(&super::progress_json(
        r#"[{"date":"2026-11-02","value":9.8},{"date":"2026-11-04","value":10.2}]"#,
        "week",
        "average",
    ))
    .expect("JSON");
    assert_eq!(groups["result"][0]["n"], 2);
    let entries = r#"[{"id":"a","date":"2026-11-02","shots":60,"total_tenths":5751,"series_tenths":[960],"complete":true,"fire_mode":"dry"}]"#;
    let bests: serde_json::Value =
        serde_json::from_str(&super::personal_bests_json(entries, None)).expect("JSON");
    assert_eq!(bests["result"][0]["best_total"]["tenths"], 5751.0);
    let volume: serde_json::Value =
        serde_json::from_str(&super::training_volume_json(entries, "2026-11-20", 26))
            .expect("JSON");
    assert_eq!(volume["result"]["days"][0]["shots"], 60);
    let bad: serde_json::Value =
        serde_json::from_str(&super::progress_json("[]", "year", "average")).expect("JSON");
    assert_eq!(bad["ok"], false);
}
#[test]
fn fr_par_005_wasm_scope_curves_and_probability() {
    let target = include_str!("../../../data/targets/issf_10m_air_rifle.json");
    let points: Vec<serde_json::Value> = (0..=300)
        .map(|i| serde_json::json!({"x_mm": 1.0, "y_mm": 0.0, "t_us": i * 10_000, "seq": i, "break_before": i == 0}))
        .collect();
    let traces = serde_json::json!([{ "shot_us": 2_500_000, "points": points }]).to_string();
    let answer: serde_json::Value =
        serde_json::from_str(&super::scope_curves_json(&traces, target)).expect("JSON");
    assert_eq!(answer["ok"], true);
    assert_eq!(answer["result"]["curves"]["n"][0], 1);
    assert_eq!(answer["result"]["curves"]["r_mm"][0], 1.0);
    assert!(answer["result"]["shift"]["mean_tenths"].is_array());
    let p: serde_json::Value =
        serde_json::from_str(&super::probability_json("[[0, 0]]", target, 0.0, 100, 1))
            .expect("JSON");
    assert_eq!(p["result"]["expected_total"], 10.0);
    let bad: serde_json::Value =
        serde_json::from_str(&super::scope_curves_json("x", target)).expect("JSON");
    assert_eq!(bad["ok"], false);
}
#[test]
fn fr_rep_006_wasm_histogram_and_buckets() {
    let bins: serde_json::Value =
        serde_json::from_str(&super::histogram_json("[1, 2, 2, 3, 9, null]", 4)).expect("JSON");
    assert_eq!(bins["ok"], true);
    assert_eq!(bins["result"][0]["count"], 3);
    let buckets: serde_json::Value =
        serde_json::from_str(&super::bucket_means_json("[[3, 100], [3.5, 90]]", 2.0))
            .expect("JSON");
    assert_eq!(buckets["result"][0]["mean"], 95.0);
    let bad: serde_json::Value =
        serde_json::from_str(&super::histogram_json("x", 4)).expect("JSON");
    assert_eq!(bad["ok"], false);
}
#[test]
fn fr_met_011_wasm_metric_presets_json_gives_the_core_sets() {
    let answer: serde_json::Value =
        serde_json::from_str(&super::metric_presets_json().expect("JSON")).expect("JSON");
    assert_eq!(
        answer,
        serde_json::to_value(oosst_core::metrics::metric_presets()).expect("JSON")
    );
    assert_eq!(answer[0]["id"], "default");
    assert_eq!(answer[2]["id"], "shot_release");
    assert_eq!(answer[3]["keys"][0], "da_mm");
}
#[test]
fn fr_met_007_wasm_metric_trend() {
    let answer: serde_json::Value = serde_json::from_str(&super::metric_trend_json(
        r#"[[1, 10], [2, null], [3, 14]]"#,
        5,
        "s1_mm_s",
    ))
    .expect("JSON");
    assert_eq!(answer["ok"], true);
    assert_eq!(answer["result"]["points"].as_array().map(Vec::len), Some(2));
    assert_eq!(answer["result"]["points"][1]["moving_avg"], 12.0);
    let bad: serde_json::Value =
        serde_json::from_str(&super::metric_trend_json("x", 5, "s1_mm_s")).expect("JSON");
    assert_eq!(bad["ok"], false);
}
#[test]
fn fr_rep_005_wasm_loads_an_episode_without_a_shot() {
    let points: Vec<serde_json::Value> = (0..20)
        .map(|i| serde_json::json!({"x_mm": 0.0, "y_mm": 0.0, "t_us": i * 10_000, "seq": i + 1, "break_before": i == 0}))
        .collect();
    let mut trace = super::LiveTrace::new();
    trace
        .load_episode_json(&serde_json::to_string(&points).expect("points"))
        .expect("episode");
    assert_eq!(trace.inner.shot_t_us(), None);
    assert_eq!(trace.inner.points().len(), 20);
}
#[test]
fn fr_met_010_wasm_window_metrics() {
    let points: Vec<serde_json::Value> = (0..=200)
        .map(|i| serde_json::json!({"x_mm": 0.0, "y_mm": 0.0, "t_us": i * 10_000, "seq": i, "break_before": i == 0}))
        .collect();
    let target = include_str!("../../../data/targets/issf_10m_air_rifle.json");
    let answer: serde_json::Value = serde_json::from_str(&super::window_metrics_json(
        &serde_json::to_string(&points).expect("points"),
        target,
        1_000_000.0,
        2_000_000.0,
        "",
    ))
    .expect("JSON");
    assert_eq!(answer["ok"], true);
    assert_eq!(answer["result"]["mean_distance_mm"], 0.0);
    assert_eq!(answer["result"]["p10_pct"], 100.0);
    let bad: serde_json::Value =
        serde_json::from_str(&super::window_metrics_json("x", target, 0.0, 1.0, "")).expect("JSON");
    assert_eq!(bad["ok"], false);
}
/// The window uses the smoothing of the session, as the stored metrics do.
#[test]
fn fr_met_010_window_metrics_use_the_settings_of_the_session() {
    // A circle of radius 1 mm with a period of 1 s, 100 samples per second.
    let points: Vec<serde_json::Value> = (0..=200)
        .map(|i| {
            let angle = f64::from(i) / 100.0 * std::f64::consts::TAU;
            serde_json::json!({"x_mm": libm::cos(angle), "y_mm": libm::sin(angle),
                "t_us": i * 10_000, "seq": i, "break_before": i == 0})
        })
        .collect();
    let points = serde_json::to_string(&points).expect("points");
    let target = include_str!("../../../data/targets/issf_10m_air_rifle.json");
    let length = |settings: &str| {
        let answer: serde_json::Value = serde_json::from_str(&super::window_metrics_json(
            &points,
            target,
            500_000.0,
            1_500_000.0,
            settings,
        ))
        .expect("JSON");
        answer["result"]["length_mm"].as_f64().expect("length")
    };
    let raw = length(r#"{"metrics":{"speed_smoothing_ms":0},"trace":{}}"#);
    let smooth = length(r#"{"metrics":{"speed_smoothing_ms":100},"trace":{}}"#);
    assert!((raw - std::f64::consts::TAU).abs() < 0.02, "{raw}");
    assert!(smooth < raw - 0.05, "{smooth} is not less than {raw}");
    let default = length("");
    assert_eq!(default, length(r#"{"metrics":{},"trace":{}}"#));
}
#[test]
fn fr_met_006_wasm_correlation_matches_the_core() {
    let answer: serde_json::Value =
        serde_json::from_str(&super::correlation_json("[1,2,3,4,5]", "[2,4,5,4,5]", 5))
            .expect("JSON");
    assert_eq!(answer["ok"], true);
    assert_eq!(answer["result"]["n"], 5);
    assert!((answer["result"]["r"].as_f64().expect("r") - 0.7746).abs() < 1e-4);
    assert!((answer["result"]["p_value"].as_f64().expect("p") - 0.124).abs() < 1e-3);
    let short: serde_json::Value =
        serde_json::from_str(&super::correlation_json("[1,null]", "[2,3]", 5)).expect("JSON");
    assert_eq!(short["result"]["n"], 1);
    assert!(short["result"]["r"].is_null());
    let bad: serde_json::Value =
        serde_json::from_str(&super::correlation_json("[1]", "[1,2]", 5)).expect("JSON");
    assert_eq!(bad["ok"], false);
}
#[test]
fn fr_set_001_validate_setting_uses_the_schema_rules() {
    let errors = |key: &str, value: &str| -> Vec<String> {
        serde_json::from_str(&super::validate_setting_json(key, value)).expect("JSON")
    };
    assert!(errors("kf.q", "50").is_empty());
    assert!(errors("d1.k_close", "\"auto\"").is_empty());
    assert!(errors("session.out_of_window_policy", "null").is_empty());
    assert_eq!(errors("kf.q", "0").len(), 1);
    // `x-odd`: a kernel size must be odd.
    assert_eq!(errors("d1.k_open", "4").len(), 1);
    assert_eq!(errors("coach.quick_tags", r#"["a","a"]"#).len(), 1);
    assert_eq!(errors("no.such_key", "1").len(), 1);
    assert_eq!(errors("kf.q", "not json").len(), 1);
}
#[test]
fn fr_tool_003_wasm_reduced_distance_and_field_error() {
    let input = r#"{"nominal_distance_mm":10000,"centre_height_mm":1400,"practice_distance_mm":5000,"eye_offset_mm":700,"eye_height_mm":1600,"card_width_mm":170,"card_height_mm":170,"black_diameter_mm":59.5,"ten_ring_diameter_mm":11.5}"#;
    let answer: serde_json::Value =
        serde_json::from_str(&super::reduced_distance_json(input)).expect("JSON");
    assert_eq!(answer["ok"], true);
    let k = answer["result"]["k"].as_f64().expect("k");
    assert!((k - 5_700.0 / 10_700.0).abs() < 1e-12);
    assert_eq!(answer["result"]["max_single_sheet_mm"]["a4"], 10_000.0);
    let too_far = input.replace(
        "\"practice_distance_mm\":5000",
        "\"practice_distance_mm\":12000",
    );
    let answer: serde_json::Value =
        serde_json::from_str(&super::reduced_distance_json(&too_far)).expect("JSON");
    assert_eq!(answer["ok"], false);
    assert_eq!(answer["field"], "practice_distance_mm");
    let answer: serde_json::Value =
        serde_json::from_str(&super::reduced_distance_json("{}")).expect("JSON");
    assert_eq!(
        (answer["ok"].clone(), answer["field"].clone()),
        (false.into(), serde_json::Value::Null)
    );
}
#[test]
fn fr_tool_004_wasm_lens_both_directions() {
    let lens = |given: &str| -> serde_json::Value {
        let input = format!(
            r#"{{"nominal_distance_mm":10000,"practice_distance_mm":5000,"eye_offset_mm":700,"pixel_pitch_um":3.0,"width_px":640,"black_diameter_mm":59.5,"given":{given}}}"#
        );
        serde_json::from_str(&super::lens_json(&input)).expect("JSON")
    };
    let answer = lens(r#"{"black_px":100}"#);
    assert_eq!(answer["ok"], true);
    let focal = answer["result"]["focal_mm"].as_f64().expect("focal");
    assert!((focal - 47.324_192_835).abs() < 1e-6, "{focal}");
    assert_eq!(answer["result"]["black_px_range"], "recommended");
    let answer = lens(r#"{"focal_mm":50}"#);
    let px = answer["result"]["black_px"].as_f64().expect("px");
    assert!((px - 105.654_205_6).abs() < 1e-6, "{px}");
    let answer = lens(r#"{"focal_mm":0}"#);
    assert_eq!(answer["field"], "focal_mm");
}
#[test]
fn fr_tool_001_wasm_print_layout() {
    let layout = |input: &str| -> serde_json::Value {
        serde_json::from_str(&super::print_layout_json(input)).expect("JSON")
    };
    let answer = layout(
        r#"{"card_width_mm":550,"card_height_mm":550,"k":1,"ruler_measured_mm":100,"paper":"a4","copies":"one"}"#,
    );
    assert_eq!(answer["ok"], true);
    assert_eq!(answer["result"]["landscape"], true);
    assert_eq!(answer["result"]["sheets"].as_array().map(Vec::len), Some(8));
    let answer = layout(
        r#"{"card_width_mm":170,"card_height_mm":170,"k":0.5,"ruler_measured_mm":100,"paper":{"custom":{"width_mm":40,"height_mm":40}},"copies":"fill"}"#,
    );
    assert_eq!(
        (answer["ok"].clone(), answer["field"].clone()),
        (false.into(), "paper".into())
    );
}
#[test]
fn fr_rep_002_recorded_shot_uses_shared_time_colors_and_replay() {
    let mut trace = super::LiveTrace::new();
    let points = r#"[{"x_mm":0,"y_mm":0,"t_us":0,"seq":1,"break_before":true},{"x_mm":10,"y_mm":0,"t_us":100000,"seq":2,"break_before":false}]"#;
    trace.load_recorded_json(points, 50_000.0).expect("load");
    let render: serde_json::Value =
        serde_json::from_str(&trace.render_json().expect("render")).expect("JSON");
    assert_eq!(render["points"], 2);
    assert_eq!(render["finished"], true);
    trace
        .set_style_json(
            include_str!("../../../data/targets/issf_10m_air_pistol.json"),
            &super::display_settings_json("").expect("settings"),
        )
        .expect("style");
    let replay = trace.render_styled(0.0, 0.0, 50_000.0).expect("replay");
    let replay: serde_json::Value = serde_json::from_str(&replay.state_json()).expect("JSON");
    assert_eq!(replay["head"]["x_mm"], 5.0);
}
#[test]
fn fr_live_002_wasm_preserves_trace_timing_colors_and_reset() {
    let mut trace = super::LiveTrace::new();
    trace.push_sample(0.0, 0.0, 0.0, 1.0);
    trace.push_sample(1.0, 0.0, 33_333.0, 2.0);
    trace.observe_shot(33_333.0);
    let render: serde_json::Value =
        serde_json::from_str(&trace.render_json().expect("render")).expect("JSON");
    assert_eq!(render["shot_t_us"], 33_333);
    assert_eq!(render["head_color"], "#ed3939");
    trace.end_episode();
    trace.observe_absence(50_000.0);
    trace.push_sample(2.0, 0.0, 1_550_000.0, 3.0);
    let render: serde_json::Value =
        serde_json::from_str(&trace.render_json().expect("render")).expect("JSON");
    assert_eq!(render["points"], 1);
    assert_eq!(render["shot_t_us"], serde_json::Value::Null);
}
#[test]
fn fr_met_001_wasm_live_metrics_freeze_at_the_shot() {
    let mut trace = super::LiveTrace::new();
    assert_eq!(
        trace
            .live_metrics_json(0.0, 0.0, f64::NAN, f64::NAN, &[])
            .expect("json"),
        "null"
    );
    let target = include_str!("../../../data/targets/issf_10m_air_pistol.json");
    trace.configure_target_json(target).expect("target");
    trace.set_control_ms(500).expect("control");
    for index in 0..=100 {
        trace.push_sample(
            2.0,
            0.0,
            f64::from(index) * 10_000.0,
            f64::from(index) + 1.0,
        );
    }
    let live: serde_json::Value = serde_json::from_str(
        &trace
            .live_metrics_json(0.0, 0.0, f64::NAN, f64::NAN, &[])
            .expect("json"),
    )
    .expect("JSON");
    assert_eq!(live["window_start_us"], 500_000);
    assert_eq!(live["aap_dev_mm"], serde_json::Value::Null);
    trace.observe_shot(1_000_000.0);
    let live: serde_json::Value = serde_json::from_str(
        &trace
            .live_metrics_json(0.0, 0.0, 5.0, 4.0, &[1_000_000.0])
            .expect("json"),
    )
    .expect("JSON");
    assert_eq!(live["at_shot"], true);
    assert_eq!(live["aap_dev_mm"], 5.0);
    let graph = trace.live_graph();
    assert_eq!(graph.len(), 101 * 4);
    assert_eq!(graph[..4], [-1.0, 2.0, 0.0, 1.0]);
    assert_eq!(graph[400..], [0.0, 2.0, 0.0, 0.0]);
}

#[test]
fn fr_met_005_wasm_session_statistics_accepts_station_shots() {
    let shots = r#"[{"number":1,"t_us":0,"x_mm":0,"y_mm":0,"score_int":10,"score_tenths":109,"inner_ten":true,"timing_approx":false},
        {"number":2,"t_us":5000000,"x_mm":3,"y_mm":0,"score_int":9,"score_tenths":95,"inner_ten":false}]"#;
    let rows = r#"[{"number":2,"metrics":{"aiming_time_s":4.5,"low_coverage":false}}]"#;
    let stats: serde_json::Value = serde_json::from_str(
        &super::session_statistics_json(shots, rows, Some(10), None, None).expect("stats"),
    )
    .expect("JSON");
    assert_eq!(stats["total_tenths"], 204);
    assert_eq!(stats["series"][0]["total_tenths"], 204);
    assert_eq!(stats["metrics"][0]["key"], "aiming_time_s");
    assert_eq!(stats["timing"]["duration_s"], 5.0);
    assert!(super::session_statistics_json(shots, "", None, None, None).is_ok());
    // The window of the trend is `analysis.moving_average_window`.
    let trend = |window| -> serde_json::Value {
        let text = super::session_statistics_json(shots, "", None, None, window);
        serde_json::from_str(&text.expect("stats")).expect("JSON")
    };
    assert_eq!(trend(None)["trend"]["window"], 5);
    assert_eq!(trend(Some(2))["trend"]["window"], 2);
}

#[test]
fn fr_ses_005_wasm_status_rule_is_the_core_rule() {
    assert!(super::shot_counts_in_statistics("valid"));
    for status in ["excluded", "deleted", "unscored", "unknown"] {
        assert!(!super::shot_counts_in_statistics(status), "{status}");
    }
}

#[test]
fn fr_ses_007_wasm_statistics_follow_the_series_index() {
    // Record 2 was deleted; records 1 and 3 are series 1 and 2.
    let shots = r#"[{"number":1,"x_mm":0,"y_mm":0,"score_int":10,"score_tenths":100,"inner_ten":false,"kind":"practice","run":0,"series_index":1},
        {"number":3,"x_mm":0,"y_mm":0,"score_int":9,"score_tenths":90,"inner_ten":false,"kind":"practice","run":0,"series_index":2}]"#;
    let stats: serde_json::Value = serde_json::from_str(
        &super::session_statistics_json(shots, "", None, None, None).expect("stats"),
    )
    .expect("JSON");
    assert_eq!(stats["series"][1]["first_shot"], 3);
    assert_eq!(stats["series_size"], super::default_series_size());
    assert_eq!(super::default_series_size(), 10);
}
#[test]
fn fr_cal_011_wasm_correction_preview_matches_the_core_planner() {
    let target = include_str!("../../../data/targets/issf_10m_air_pistol.json");
    let shots = r#"[{"number":1,"episode_start_us":0,"t_us":4000000,"x_mm":3,"y_mm":-1},
        {"number":2,"episode_start_us":10000000,"t_us":14000000,"x_mm":3,"y_mm":-1}]"#;
    let preview: serde_json::Value = serde_json::from_str(
        &super::shot_correction_preview_json(target, shots, 0.0, 0.0, "from_shot")
            .expect("preview"),
    )
    .expect("JSON");
    assert_eq!(preview["plan"]["dx_mm"], -3.0);
    assert_eq!(preview["plan"]["from_us"], 10_000_000);
    assert_eq!(preview["moved_shots"], 1);
    assert_eq!(preview["score"]["score_tenths"], 109);
    assert_eq!(preview["plan"]["large"], false);
    let session: serde_json::Value = serde_json::from_str(
        &super::shot_correction_preview_json(target, shots, 0.0, 0.0, "session").expect("preview"),
    )
    .expect("JSON");
    assert_eq!(session["moved_shots"], 2);
    // The series scope uses the station's run, kind and series_index.
    let series_shots = r#"[{"number":1,"x_mm":3,"y_mm":-1,"run":0,"kind":"match","series_index":1},
        {"number":2,"episode_start_us":10000000,"x_mm":3,"y_mm":-1,"run":0,"kind":"match","series_index":1},
        {"number":4,"episode_start_us":30000000,"x_mm":3,"y_mm":-1,"run":0,"kind":"match","series_index":2}]"#;
    let series: serde_json::Value = serde_json::from_str(
        &super::shot_correction_preview_json(target, series_shots, 0.0, 0.0, "series")
            .expect("preview"),
    )
    .expect("JSON");
    assert_eq!(series["plan"]["first_shot"], 4);
    assert_eq!(series["moved_shots"], 1);
    let mut trace = super::LiveTrace::new();
    trace.push_sample(3.0, -1.0, 0.0, 1.0);
    trace.translate_from(-3.0, 1.0, f64::NAN);
    let render: serde_json::Value =
        serde_json::from_str(&trace.render_json().expect("render")).expect("JSON");
    assert_eq!(render["head"]["x_mm"], 0.0);
}
#[test]
fn fr_live_003_wasm_shot_direction_uses_core_geometry() {
    let right: serde_json::Value =
        serde_json::from_str(&super::shot_direction_json(3.0, 0.0)).expect("JSON");
    assert_eq!(right["direction_deg"], 90.0);
    assert_eq!(right["clock"], 3);
    assert_eq!(right["arrow"], "→");
    assert_eq!(right["arrow_index"], 2);
    let low_left: serde_json::Value =
        serde_json::from_str(&super::shot_direction_json(-2.0, -2.0)).expect("JSON");
    assert_eq!(low_left["arrow"], "↙");
    assert_eq!(low_left["clock"], 8);
    assert_eq!(super::shot_direction_json(0.0, 0.0), "null");
    assert_eq!(super::shot_direction_json(f64::NAN, 1.0), "null");
}

#[test]
fn fr_live_002_wasm_render_flags_interpolated_segments() {
    let mut trace = super::LiveTrace::new();
    for (index, t_us) in [0.0, 10_000.0, 20_000.0, 40_000.0].into_iter().enumerate() {
        trace.push_sample(index as f64, 0.0, t_us, index as f64 + 1.0);
    }
    let render: serde_json::Value =
        serde_json::from_str(&trace.render_json().expect("render")).expect("JSON");
    assert_eq!(render["segments"][1]["interpolated"], false);
    assert_eq!(render["segments"][2]["interpolated"], true);
}

#[test]
fn fr_det_010_wasm_flagged_join_is_interpolated() {
    let mut trace = super::LiveTrace::new();
    trace.push_sample_flags(0.0, 0.0, 0.0, 1.0, 1.0);
    trace.push_sample_flags(1.0, 0.0, 30_000.0, 2.0, f64::from(0x1001_u16));
    let render: serde_json::Value =
        serde_json::from_str(&trace.render_json().expect("render")).expect("JSON");
    assert_eq!(render["segments"][0]["interpolated"], true);
}

/// The live trace of the browser uses `trace.post_shot_ms` of the session.
#[test]
fn fr_trk_004_wasm_post_shot_time_of_the_session() {
    let last_sample_us = |settings: &str| {
        let mut trace = super::LiveTrace::new();
        trace.set_metric_settings_json(settings).expect("settings");
        trace.inner.push(0.0, 0.0, 0, 1);
        trace.inner.shot(0);
        for k in 1..=60 {
            trace.inner.push(0.0, 0.0, k * 100_000, k as u64 + 1);
        }
        trace.inner.latest_point().expect("point").t_us
    };
    assert_eq!(last_sample_us("{}"), 1_500_000);
    assert_eq!(
        last_sample_us(r#"{"trace":{"post_shot_ms":3000}}"#),
        3_000_000
    );
}

#[test]
fn fr_trk_005_wasm_tracking_quality() {
    let quality: serde_json::Value =
        serde_json::from_str(&super::tracking_quality_json(98.0, 100.0)).expect("JSON");
    assert_eq!(quality["pct"], 98.0);
    assert_eq!(super::tracking_quality_json(1.0, 0.0), "null");
    assert_eq!(super::tracking_quality_json(f64::NAN, 3.0), "null");
    let mut trace = super::LiveTrace::new();
    for index in 0..10 {
        trace.push_sample(
            0.0,
            0.0,
            f64::from(index) * 10_000.0,
            f64::from(index) + 1.0,
        );
    }
    let live: serde_json::Value =
        serde_json::from_str(&trace.tracking_quality_json(10_000).expect("json")).expect("JSON");
    assert_eq!(live["pct"], 100.0);
    assert_eq!(
        trace.sample_times_json().expect("times"),
        "[0,10000,20000,30000,40000,50000,60000,70000,80000,90000]"
    );
}

use super::score_json;

#[test]
fn fr_mod_005_wasm_validator_and_timeline_preview() {
    let preset = include_str!("../../../data/presets/drill_shot_after_beep.json");
    let valid: serde_json::Value =
        serde_json::from_str(&super::validate_preset_json(preset)).expect("JSON");
    assert_eq!(valid, serde_json::json!({ "ok": true, "problems": [] }));
    let preview: serde_json::Value =
        serde_json::from_str(&super::preset_timeline_json(preset, "")).expect("JSON");
    assert_eq!(preview["ok"], true);
    let timeline = &preview["timeline"];
    assert_eq!(timeline["total"]["min_us"], 230_000_000);
    assert_eq!(timeline["total"]["max_us"], 270_000_000);
    assert_eq!(timeline["open_ended"], false);
    assert_eq!(timeline["steps"][0]["kind"], "timed_series");
    assert_eq!(
        timeline["steps"][0]["windows"][0]["open"]["max_us"],
        8_000_000
    );
    let beep = timeline["signals"]
        .as_array()
        .expect("signals")
        .iter()
        .find(|s| s["type"] == "beep")
        .expect("beep");
    assert_eq!(beep["value"], "short");
    assert_eq!(beep["at"]["min_us"], 4_000_000);

    // A window shorter than 1 s gives the core problem at its field.
    let short = preset.replace("\"open_s\": 10", "\"open_s\": 0.5");
    assert_ne!(short, preset);
    for result in [
        super::validate_preset_json(&short),
        super::preset_timeline_json(&short, ""),
    ] {
        let value: serde_json::Value = serde_json::from_str(&result).expect("JSON");
        assert_eq!(value["ok"], false);
        assert_eq!(value["problems"][0]["path"], "phases[0].windows.open_s");
        let message = value["problems"][0]["message"].as_str().expect("message");
        assert!(message.contains("open_s must be at least 1 s"), "{message}");
    }
    let broken: serde_json::Value =
        serde_json::from_str(&super::preset_timeline_json("{", "")).expect("JSON");
    assert_eq!(broken["ok"], false);
    assert_eq!(broken["problems"][0]["path"], serde_json::Value::Null);
    assert_eq!(broken["timeline"], serde_json::Value::Null);
}

#[test]
fn fr_sco_003_wasm_wrapper_uses_core_scorer() {
    let target = include_str!("../../../data/targets/issf_10m_air_pistol.json");
    let score = score_json(target, 0.0, 0.0, 4.5).expect("valid AP score");
    assert!(score.contains("\"score_tenths\":109"));
}
