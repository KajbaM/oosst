use super::*;
use crate::audio::FireMode;
use serde_json::json;

fn leaf(key: &str) -> SettingLeaf {
    Settings::leaves()
        .into_iter()
        .find(|l| l.key == key)
        .unwrap_or_else(|| panic!("missing leaf {key}"))
}

fn patch_err(patch: Value) -> String {
    Settings::default()
        .apply_patch(&patch)
        .expect_err("patch should be rejected")
        .to_string()
}

#[test]
fn m0_defaults_are_valid_against_their_own_schema() {
    let defaults = serde_json::to_value(Settings::default()).unwrap();
    assert_eq!(Settings::validate_json(&defaults), Ok(()));
}

/// The check of a complete document names a value out of its range and a key
/// that is not a setting.
#[test]
fn m0_a_complete_document_is_checked_against_the_schema() {
    let mut document = serde_json::to_value(Settings::default()).unwrap();
    document["gate"]["min_confidence"] = json!(2);
    document["gate"]["unknown"] = json!(1);
    let error = Settings::validate_json(&document).unwrap_err().to_string();
    assert!(error.contains("gate.min_confidence"), "{error}");
    assert!(error.contains("gate.unknown"), "{error}");
}

/// A schema node that refers to itself ends the search for its target.
#[test]
fn m0_a_reference_to_itself_is_its_own_target() {
    let root = json!({"a": {"$ref": "#/b"}, "b": {"$ref": "#/b"}, "c": {"$ref": "#/d"}, "d": {}});
    assert_eq!(target_pointer(&root, "/a"), "/b");
    assert_eq!(target_pointer(&root, "/b"), "/b");
    assert_eq!(target_pointer(&root, "/c"), "/d");
}

#[test]
fn m0_schema_generation_is_deterministic() {
    assert_eq!(Settings::schema(), Settings::schema());
    assert_eq!(Settings::leaves(), Settings::leaves());
}

#[test]
fn m0_every_leaf_has_a_scope_and_apply_mode() {
    let leaves = Settings::leaves();
    assert!(leaves.len() > 150, "only {} leaves", leaves.len());
    for leaf in &leaves {
        assert!(
            ["app", "equip", "calib", "session", "client"].contains(&leaf.scope.as_str()),
            "{} has scope `{}`",
            leaf.key,
            leaf.scope
        );
        assert!(
            ["live", "restart"].contains(&leaf.apply.as_str()),
            "{} has apply `{}`",
            leaf.key,
            leaf.apply
        );
    }
}

#[test]
fn m0_leaf_metadata_and_defaults_follow_appendix_a() {
    let port = leaf("station.port");
    assert_eq!(
        (port.scope.as_str(), port.apply.as_str()),
        ("app", "restart")
    );
    assert_eq!(port.default, json!(8080));
    assert_eq!(leaf("station.log_level").apply, "live");
    assert_eq!(leaf("av_offset_us").scope, "calib");
    assert_eq!(leaf("calibration.nudge_step_mm").scope, "client");
    assert_eq!(leaf("calibration.hole_detection.enabled").scope, "equip");
    assert_eq!(leaf("trace.gap_break_ms").default, json!("auto"));
    assert_eq!(leaf("trace.gap_break_ms").scope, "equip");
    assert_eq!(leaf("trace.post_shot_ms").scope, "session");
    assert_eq!(leaf("trace.outside_hold_ms").default, json!(1500));
    // FR-SHOT-004: one gate set; G6 off, G7 on (2026-12-16).
    assert_eq!(leaf("shot.gates.aiming").default, json!(true));
    assert_eq!(leaf("shot.gates.relative_level").default, json!(true));
    assert_eq!(leaf("shot.gates.fingerprint").default, json!(false));
    assert_eq!(leaf("shot.gates.recoil").default, json!(true));
    assert_eq!(leaf("shot.gates.recoil").scope, "equip");
    // FR-SHOT-007: one delay for each fire kind.
    assert_eq!(leaf("shot.delay_us.dry").scope, "calib");
    assert_eq!(leaf("shot.delay_us.live").scope, "calib");
    assert_eq!(leaf("shot.delay_us.live").default, json!(0));
    // FR-SHOT-015: shots count as live before teaching.
    assert_eq!(leaf("shot.untaught_fire_kind").default, json!("live"));
    assert_eq!(leaf("shot.untaught_fire_kind").scope, "equip");
    assert!(!Settings::leaves()
        .iter()
        .any(|leaf| leaf.key.starts_with("shot.gates.dry")
            || leaf.key.starts_with("shot.gates.air")
            || leaf.key == "shot.delay_us.cartridge"));
    assert_eq!(
        leaf("audio.save_snippets").default,
        json!("accepted+rejected")
    );
    assert_eq!(leaf("display.zoom").default, json!("fit_black"));
    assert_eq!(leaf("display.smooth_zoom").default, json!(true));
    assert_eq!(
        leaf("display.group_overlay").default,
        json!(["mpi", "enclosing_circle"])
    );
    // Object-valued settings stay single leaves.
    assert_eq!(leaf("metrics.release_quality_weights").scope, "app");
    assert_eq!(leaf("display.trace_colors").default, Value::Null);
    assert!(Settings::leaves()
        .iter()
        .all(|l| !l.key.starts_with("metrics.release_quality_weights.")));
}

#[test]
fn m0_patch_applies_valid_changes_and_null_resets_to_default() {
    let changed = Settings::default()
        .apply_patch(&json!({"d1": {"threshold": 120}, "trace": {"gap_break_ms": 60}}))
        .unwrap();
    assert_eq!(changed.d1.threshold, 120);
    assert_eq!(changed.trace.gap_break_ms, AutoOr::Value(60));
    assert_eq!(changed.d2, D2Settings::default());
    let reset = changed
        .apply_patch(&json!({"d1": {"threshold": null}}))
        .unwrap();
    assert_eq!(reset.d1.threshold, 80);
    assert_eq!(reset.trace.gap_break_ms, AutoOr::Value(60));
}

#[test]
fn m0_patch_rejects_out_of_range_unknown_and_malformed_values() {
    assert!(patch_err(json!({"trace": {"outside_hold_ms": 99}})).contains("minimum"));
    assert!(patch_err(json!({"station": {"port": 80}})).contains("minimum"));
    assert!(patch_err(json!({"audio": {"abs_threshold_db": -90}})).contains("minimum"));
    assert!(patch_err(json!({"d1": {"threshold": 300}}))
        .contains("d1.threshold: 300 is above the maximum 255"));
    assert!(patch_err(json!({"d1": {"thresold": 1}})).contains("d1.thresold: unknown field"));
    assert!(patch_err(json!({"trace": {"gap_break_ms": 5}})).contains("auto"));
    assert!(patch_err(json!({"calibration": {"zero_mm": [0.0, 600.0]}})).contains("maximum"));
    assert!(patch_err(json!({"metrics": {"da_mode": "nope"}}))
        .contains("metrics.da_mode: \"nope\" is not one of"));
}

/// NFR-SEC-003: the answer to a refused patch names each refused setting,
/// also one with a value that the type of the setting cannot hold.
#[test]
fn nfr_sec_003_a_refused_patch_names_each_setting() {
    let patch = json!({"bogus": 1, "d1": {"threshold": 300}, "kf": {"q": 0.0}, "trace": {"gap_break_ms": 5}});
    let errors = Settings::default().apply_patch(&patch).unwrap_err().0;
    assert_eq!(errors.len(), 4, "{errors:?}");
    for text in [
        "bogus: unknown field",
        "d1.threshold: 300 is above the maximum 255",
        "kf.q: 0 is below the minimum",
        "trace.gap_break_ms: ",
    ] {
        assert!(
            errors.iter().any(|error| error.contains(text)),
            "{errors:?}"
        );
    }
}

/// FR-SET-001: a smallest disc above the largest one refuses each disc.
#[test]
fn fr_set_001_the_smallest_disc_is_not_above_the_largest_disc() {
    let error = patch_err(json!({"d1": {"r_min_pct": 30.0, "r_max_pct": 20.0}}));
    assert!(error.contains("d1.r_min_pct"), "{error}");
    assert!(error.contains("d1.r_max_pct"), "{error}");
    let equal = json!({"d1": {"r_min_pct": 20.0, "r_max_pct": 20.0}});
    assert!(Settings::default().apply_patch(&equal).is_ok());
    // A document from before this rule: other changes are possible.
    let mut old = Settings::default();
    old.d1.r_min_pct = old.d1.r_max_pct + 1.0;
    assert!(old.apply_patch(&json!({"d1": {"threshold": 90}})).is_ok());
}

#[test]
fn m0_patch_enforces_enum_odd_and_colour_extensions() {
    assert!(patch_err(json!({"orientation": {"rotate": 45}})).contains("not one of"));
    assert!(Settings::default()
        .apply_patch(&json!({"orientation": {"rotate": 270}}))
        .is_ok());
    assert!(patch_err(json!({"d1": {"k_open": 4}})).contains("odd"));
    assert!(patch_err(json!({"d1": {"k_close": 4}})).contains("odd"));
    assert!(Settings::default()
        .apply_patch(&json!({"d1": {"k_close": 5}}))
        .is_ok());
    // Numeric enum compares by value: integer 1 matches 1.0.
    assert!(Settings::default()
        .apply_patch(&json!({"calibration": {"nudge_step_mm": 1}}))
        .is_ok());
    assert!(patch_err(json!({"calibration": {"nudge_step_mm": 0.3}})).contains("not one of"));
    let colors = json!({"display": {"trace_colors": {"before": "#00ff00", "after": "#ff00ff",
        "intervals": [{"begin_ms": -1000, "end_ms": 0, "color": "yellow"}]}}});
    assert!(patch_err(colors).contains("#rrggbb"));
    assert!(patch_err(json!({"display": {"language": "sl"}})).contains("not one of"));
}

#[test]
fn m0_rejected_patch_leaves_settings_unchanged() {
    let settings = Settings::default();
    let before = settings.clone();
    assert!(settings.apply_patch(&json!({"kf": {"q": 0.0}})).is_err());
    assert_eq!(settings, before);
}

#[test]
fn m0_validate_leaf_uses_schema_ranges() {
    assert!(Settings::validate_leaf("trace.outside_hold_ms", &json!(1500)).is_ok());
    let error = Settings::validate_leaf("trace.outside_hold_ms", &json!(99)).unwrap_err();
    assert!(
        error.to_string().starts_with("trace.outside_hold_ms:"),
        "{error}"
    );
    assert!(Settings::validate_leaf("trace.nope", &json!(1)).is_err());
    assert!(Settings::validate_leaf("trace.gap_break_ms", &json!("auto")).is_ok());
}

#[test]
fn fr_det_005_detector_selection_settings_validate() {
    // Defaults: full cascade (docs/08 §5).
    assert_eq!(leaf("detector.cascade_refine").default, json!(true));
    assert_eq!(leaf("detector.cascade_fallback").default, json!(true));
    assert_eq!(
        (
            leaf("detector.cascade_refine").scope.as_str(),
            leaf("detector.cascade_fallback").apply.as_str()
        ),
        ("equip", "live")
    );
    let changed = Settings::default()
        .apply_patch(
            &json!({"detector": {"fusion": "consensus", "consensus_set": ["D3", "D1"],
            "cascade_refine": false, "cascade_fallback": false}}),
        )
        .unwrap();
    assert_eq!(changed.detector.fusion, Fusion::Consensus);
    assert_eq!(
        changed.detector.consensus_set,
        [DetectorId::D1, DetectorId::D3].into()
    );
    assert!(!changed.detector.cascade_refine && !changed.detector.cascade_fallback);
    // `null` restores the defaults.
    let reset = changed
        .apply_patch(&json!({"detector": {"cascade_refine": null, "consensus_set": null}}))
        .unwrap();
    assert!(reset.detector.cascade_refine);
    assert_eq!(
        reset.detector.consensus_set,
        DetectorSettings::default().consensus_set
    );
    // An empty consensus set, a duplicate or an unknown method is rejected.
    assert!(patch_err(json!({"detector": {"consensus_set": []}})).contains("at least 1"));
    assert!(
        patch_err(json!({"detector": {"consensus_set": ["D1", "D5"]}}))
            .contains("\"D5\" is not one of")
    );
    assert!(patch_err(json!({"detector": {"primary": "D9"}}))
        .contains("detector.primary: \"D9\" is not one of"));
    assert!(patch_err(json!({"detector": {"fusion": "fastest"}}))
        .contains("detector.fusion: \"fastest\" is not one of"));
    assert!(patch_err(json!({"detector": {"cascade_refine": "yes"}})).contains("bool"));
    assert!(Settings::validate_leaf("detector.consensus_set", &json!([])).is_err());
    assert!(Settings::validate_leaf("detector.consensus_set", &json!(["D2"])).is_ok());
}

#[test]
fn fr_cap_004_y16_bit_depth_is_a_setting() {
    use crate::vision::luma::{extract_luma, PixelFormat, RawFrame, Y16_DEFAULT_BITS};
    let y16 = leaf("camera.y16_bits");
    assert_eq!(y16.default, json!(Y16_DEFAULT_BITS));
    assert_eq!((y16.scope.as_str(), y16.apply.as_str()), ("equip", "live"));
    let settings = Settings::default()
        .apply_patch(&json!({"camera": {"y16_bits": 12}}))
        .unwrap();
    // A 12-bit full-scale sample gives full-scale luma.
    let data = 4095u16.to_le_bytes();
    let raw = RawFrame {
        width: 1,
        height: 1,
        stride: 2,
        format: PixelFormat::Y16 {
            bits: settings.camera.y16_bits,
        },
        data: &data,
    };
    assert_eq!(extract_luma(&raw).unwrap(), [255]);
    for bits in [7, 17] {
        assert!(patch_err(json!({"camera": {"y16_bits": bits}})).contains("y16_bits"));
    }
}

#[test]
fn fr_pro_002_patch_splits_by_scope() {
    let (app, equip) = Settings::split_patch(
        &json!({
            "d1": {"threshold": 90},
            "station": {"port": 8081},
            "audio": {"abs_threshold_db": -20.0},
            "gate": null,
            "bogus": 1,
            "unknown": {},
            "trace": {"gap_break_ms": 50, "post_shot_ms": 1000}
        }),
        "equip",
    );
    assert_eq!(
        app,
        json!({"station": {"port": 8081}, "gate": null, "bogus": 1, "unknown": {},
            "trace": {"post_shot_ms": 1000}})
    );
    assert_eq!(
        equip,
        json!({"d1": {"threshold": 90}, "audio": {"abs_threshold_db": -20.0}, "gate": null,
            "trace": {"gap_break_ms": 50}})
    );
    // A reset of an absent group leaves no `null` members (RFC 7386).
    let mut layer = json!({"gate": {"radius_pct": 15}});
    merge_patch(
        &mut layer,
        &json!({"gate": {"radius_pct": null}, "kf": {"q": null}}),
    );
    assert_eq!(layer, json!({"gate": {}, "kf": {}}));
}

/// FR-SEN-002, FR-SEN-005: the sensors are off by default.
#[test]
fn fr_sen_002_sensors_are_off_by_default() {
    let defaults = Settings::default().sensors;
    assert!(!defaults.enabled);
    assert_eq!(
        (defaults.live_max_hz, defaults.arrival_latency_ms),
        (100, 30)
    );
    for key in [
        "sensors.enabled",
        "sensors.live_max_hz",
        "sensors.arrival_latency_ms",
    ] {
        let leaf = leaf(key);
        assert_eq!(
            (leaf.scope.as_str(), leaf.apply.as_str()),
            ("app", "live"),
            "{key}"
        );
    }
    for (key, value) in [
        ("live_max_hz", 9),
        ("live_max_hz", 201),
        ("arrival_latency_ms", 501),
    ] {
        let error = patch_err(json!({"sensors": {key: value}}));
        assert!(error.contains(key), "{error}");
    }
}

#[test]
fn fr_set_008_qr_host_defaults_to_null() {
    assert_eq!(Settings::default().network.qr_host, None);
    let qr_host = leaf("network.qr_host");
    assert_eq!(qr_host.default, Value::Null);
    assert_eq!(qr_host.scope, "app");
    assert_eq!(qr_host.apply, "live");
}

#[test]
fn fr_set_008_qr_host_accepts_ipv4_and_host_name() {
    for host in [
        "192.168.100.9",
        "10.0.0.5",
        "range-pc.local",
        "Range-PC",
        "range-pc.lan",
    ] {
        let settings = Settings::default()
            .apply_patch(&json!({"network": {"qr_host": host}}))
            .unwrap_or_else(|error| panic!("{host}: {error}"));
        assert_eq!(settings.network.qr_host.as_deref(), Some(host));
    }
    let reset = Settings::default()
        .apply_patch(&json!({"network": {"qr_host": "192.168.100.9"}}))
        .and_then(|settings| settings.apply_patch(&json!({"network": {"qr_host": null}})))
        .expect("reset");
    assert_eq!(reset.network.qr_host, None);
}

#[test]
fn fr_set_008_qr_host_refuses_port_and_bad_name() {
    for host in [
        "192.168.100.9:8080",
        "http://192.168.100.9/",
        "range pc",
        "-range.local",
        "range..local",
        "",
        "fe80::1",
    ] {
        let error = patch_err(json!({"network": {"qr_host": host}}));
        assert!(
            error.contains("IPv4 address or host name"),
            "{host}: {error}"
        );
    }
    assert!(Settings::validate_leaf("network.qr_host", &json!("a:1")).is_err());
}

#[test]
fn fr_tool_003_tools_keys_have_client_scope_defaults_and_ranges() {
    for (key, default) in [
        ("tools.discipline", json!("10m_air_pistol")),
        ("tools.practice_distance_m", json!(5.0)),
        ("tools.eye_offset_m", json!(0.7)),
        ("tools.eye_height_m", json!(1.6)),
        ("tools.lens.pixel_pitch_um", json!(3.0)),
        ("tools.lens.black_px", json!(100)),
        ("tools.sight.click_mm", json!(1.0)),
        ("tools.sight.click_distance_m", json!(10.0)),
    ] {
        let leaf = leaf(key);
        assert_eq!(leaf.default, default, "{key}");
        assert_eq!(
            (leaf.scope.as_str(), leaf.apply.as_str()),
            ("client", "live"),
            "{key}"
        );
    }
    for (key, low, high) in [
        ("tools.practice_distance_m", json!(1.0), json!(50.0)),
        ("tools.eye_offset_m", json!(0.0), json!(2.0)),
        ("tools.eye_height_m", json!(0.2), json!(2.2)),
        ("tools.lens.pixel_pitch_um", json!(0.5), json!(20.0)),
        ("tools.lens.black_px", json!(20), json!(600)),
    ] {
        assert_eq!(Settings::validate_leaf(key, &low), Ok(()), "{key}");
        assert_eq!(Settings::validate_leaf(key, &high), Ok(()), "{key}");
    }
    for (key, value) in [
        ("tools.practice_distance_m", json!(0.9)),
        ("tools.practice_distance_m", json!(50.1)),
        ("tools.eye_offset_m", json!(-0.1)),
        ("tools.eye_height_m", json!(2.3)),
        ("tools.lens.pixel_pitch_um", json!(0.4)),
        ("tools.lens.black_px", json!(601)),
        ("tools.discipline", json!("")),
        ("tools.discipline", json!("10 m AP")),
    ] {
        assert!(
            Settings::validate_leaf(key, &value).is_err(),
            "{key} = {value}"
        );
    }
}

#[test]
fn fr_tool_001_print_keys_have_client_scope_defaults_and_ranges() {
    for (key, default) in [
        ("tools.print.style", json!("plain_black")),
        ("tools.print.outer_rings", json!(true)),
        ("tools.print.paper", json!("a4")),
        ("tools.print.custom_width_mm", json!(210.0)),
        ("tools.print.custom_height_mm", json!(297.0)),
        ("tools.print.copies", json!("one")),
        ("tools.print.ruler_measured_mm", json!(100.0)),
        ("tools.print.scale_source", json!("distance")),
        ("tools.print.manual_k", json!(0.5)),
    ] {
        let leaf = leaf(key);
        assert_eq!(leaf.default, default, "{key}");
        assert_eq!(
            (leaf.scope.as_str(), leaf.apply.as_str()),
            ("client", "live"),
            "{key}"
        );
    }
    for (key, value) in [
        ("tools.print.style", json!("full")),
        ("tools.print.paper", json!("custom")),
        ("tools.print.paper", json!("letter")),
        ("tools.print.custom_width_mm", json!(1000.0)),
        ("tools.print.custom_height_mm", json!(100.0)),
        ("tools.print.copies", json!("fill")),
        ("tools.print.ruler_measured_mm", json!(90.0)),
        ("tools.print.ruler_measured_mm", json!(110.0)),
        ("tools.print.scale_source", json!("manual")),
        ("tools.print.manual_k", json!(0.02)),
    ] {
        assert_eq!(
            Settings::validate_leaf(key, &value),
            Ok(()),
            "{key} = {value}"
        );
    }
    for (key, value) in [
        ("tools.print.style", json!("rings")),
        ("tools.print.paper", json!("a5")),
        ("tools.print.custom_width_mm", json!(99.0)),
        ("tools.print.custom_height_mm", json!(1501.0)),
        ("tools.print.ruler_measured_mm", json!(89.9)),
        ("tools.print.ruler_measured_mm", json!(110.1)),
        ("tools.print.manual_k", json!(0.01)),
        ("tools.print.manual_k", json!(1.01)),
    ] {
        assert!(
            Settings::validate_leaf(key, &value).is_err(),
            "{key} = {value}"
        );
    }
}

#[test]
fn nfr_main_007_legacy_classic_preset_value_still_loads() {
    // The legacy value was `<brand>_classic`; build it so that the brand
    // name does not appear in the source (NFR-MAIN-007).
    // The `classic` preset is removed (docs/21 Q-UX-2): the legacy value
    // and a plain `classic` load as `oosst_default` (FR-PAR-002).
    let legacy = format!("{}_classic", ["sc", "att"].concat());
    for stored in [legacy.as_str(), "classic"] {
        let settings: Settings =
            serde_json::from_value(serde_json::json!({"display": {"trace_color_preset": stored}}))
                .expect("legacy");
        assert_eq!(
            settings.display.trace_color_preset,
            TraceColorPreset::OosstDefault,
            "{stored}"
        );
        let saved = serde_json::to_value(&settings).expect("json");
        assert_eq!(saved["display"]["trace_color_preset"], "oosst_default");
    }
    let unknown: Result<Settings, _> =
        serde_json::from_value(serde_json::json!({"display": {"trace_color_preset": "neon"}}));
    assert!(unknown.is_err());
}

/// FR-SET-001 (A12): a stored document with a value of a former schema
/// loads through the schema check. The parse alone also accepts it.
#[test]
fn fr_set_001_former_value_names_pass_the_schema_check() {
    let legacy = format!("{}_classic", ["sc", "att"].concat());
    for (key, stored, current) in [
        ("trace_color_preset", "classic", "oosst_default"),
        ("trace_color_preset", legacy.as_str(), "oosst_default"),
        ("show_shots", "all", "session"),
    ] {
        let mut document = json!({"display": {}});
        document["display"][key] = json!(stored);
        let parsed: Settings = serde_json::from_value(document.clone()).expect("parse");
        let settings = Settings::default().apply_patch(&document).expect("patch");
        assert_eq!(settings, parsed, "{key} {stored}");
        let saved = serde_json::to_value(&settings).expect("json");
        assert_eq!(saved["display"][key], current, "{key} {stored}");
    }
}

/// Q-PAR-1 (2026-11-27): `shot.velocity_lead_ms` is retired. A document with
/// it loads after `strip_retired`; the schema no longer lists it (A12).
#[test]
fn fr_set_001_retired_keys_are_stripped_and_not_in_the_schema() {
    let mut document = serde_json::json!({
        "shot": {"velocity_lead_ms": 12.0, "confirm_window_ms": 80},
        "kf": {"q": 40.0}
    });
    let removed = strip_retired(&mut document);
    assert_eq!(
        removed,
        vec![("shot.velocity_lead_ms".to_owned(), serde_json::json!(12.0))]
    );
    assert_eq!(
        document,
        serde_json::json!({"shot": {"confirm_window_ms": 80}, "kf": {"q": 40.0}})
    );
    let settings = Settings::default().apply_patch(&document).expect("valid");
    assert_eq!(settings.shot.confirm_window_ms, 80);
    // Without the key, nothing changes.
    let mut plain = serde_json::json!({"kf": {"q": 40.0}});
    assert!(strip_retired(&mut plain).is_empty());
    assert_eq!(plain, serde_json::json!({"kf": {"q": 40.0}}));
    assert!(strip_retired(&mut serde_json::json!(null)).is_empty());
    // The schema has no velocity lead.
    assert!(!Settings::schema().to_string().contains("velocity_lead_ms"));
    // Without the strip, the key is refused (deny_unknown_fields).
    let unstripped = serde_json::json!({"shot": {"velocity_lead_ms": 12.0}});
    assert!(Settings::default().apply_patch(&unstripped).is_err());
}

/// The basic settings that the project owner approved on 2026-12-16
/// (FR-UI-008), and `audio.refractory_ms` and `shot.untaught_fire_kind`
/// (FR-SET-003, change `simple-shot-trigger`). The change
/// `shooter-calculators` proposes `tools.sight.*` for this list: the owner
/// approves them with the merge. Each other key is advanced.
const BASIC_KEYS: &[&str] = &[
    "audio.abs_threshold_db",
    "audio.device_id",
    "audio.preset",
    "audio.refractory_ms",
    "calibration.roll_deg",
    "calibration.scale_locked_px_per_mm",
    "calibration.zero_mm",
    "camera.device_id",
    "camera.format",
    "camera.fps",
    "camera.height",
    "camera.width",
    "display.language",
    "display.max_trace_s",
    "display.score_mode",
    "display.shot_marker",
    "display.show_inner_ten",
    "display.show_ring_numbers",
    "display.show_rings",
    "display.show_scores",
    "display.show_shots",
    "display.theme",
    "display.trace_color_preset",
    "display.zoom",
    "live.auto_replay.enabled",
    "network.lan_enabled",
    "orientation.mirror_h",
    "orientation.mirror_v",
    "orientation.rotate",
    "session.default_preset",
    "session.start_with_sighters",
    "shot.untaught_fire_kind",
    "station.lane_name",
    "station.lane_number",
    "tools.discipline",
    "tools.eye_height_m",
    "tools.practice_distance_m",
    "tools.print.copies",
    "tools.print.paper",
    "tools.sight.click_distance_m",
    "tools.sight.click_mm",
];

/// The `x-oosst-level` of the leaf `key`, read from the generated schema
/// node of the leaf (not from a parent group).
fn schema_level(schema: &Value, key: &str) -> Option<String> {
    leaf_node(schema, key)
        .and_then(|node| node.get("x-oosst-level"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

#[test]
fn fr_ui_008_each_schema_leaf_has_a_level() {
    let schema = Settings::schema();
    let wrong: Vec<String> = Settings::leaves()
        .iter()
        .filter(|leaf| {
            !matches!(
                schema_level(&schema, &leaf.key).as_deref(),
                Some("basic" | "advanced")
            )
        })
        .map(|leaf| leaf.key.clone())
        .collect();
    assert_eq!(wrong, Vec::<String>::new());
}

#[test]
fn fr_det_001_fr_det_002_fr_det_008_schema_marks_the_keys_in_pct_of_width() {
    // The UI shows "% of image width" and the px value for these keys only.
    let schema = Settings::schema();
    let marked: Vec<String> = Settings::leaves()
        .into_iter()
        .filter(|leaf| {
            leaf_node(&schema, &leaf.key)
                .and_then(|node| node.get("x-oosst-unit"))
                .and_then(Value::as_str)
                == Some("pct_width")
        })
        .map(|leaf| leaf.key)
        .collect();
    assert_eq!(
        marked,
        [
            "d1.r_max_pct",
            "d1.r_min_pct",
            "d2.inlier_tol_pct",
            "gate.jump_pct"
        ]
    );
}

#[test]
fn fr_ui_008_basic_settings_are_the_approved_list() {
    let schema = Settings::schema();
    let basic: Vec<String> = Settings::leaves()
        .into_iter()
        .filter(|leaf| schema_level(&schema, &leaf.key).as_deref() == Some("basic"))
        .map(|leaf| leaf.key)
        .collect();
    let mut sorted = basic.clone();
    sorted.sort();
    assert_eq!(sorted, BASIC_KEYS);
    // `Settings::leaves` reads the same level.
    assert_eq!(leaf("camera.fps").level, "basic");
    assert_eq!(leaf("kf.q").level, "advanced");
    assert_eq!(leaf("shot.gates.recoil").level, "advanced");
    assert_eq!(leaf("shot.delay_us.live").level, "advanced");
    assert_eq!(leaf("shot.untaught_fire_kind").level, "basic");
    assert_eq!(leaf("audio.refractory_ms").level, "basic");
}

#[test]
fn fr_ui_008_a_group_has_no_level() {
    // A level on a group would not reach its leaves: only leaves carry it.
    let schema = Settings::schema();
    let leaves: Vec<String> = Settings::leaves().into_iter().map(|l| l.key).collect();
    let groups: std::collections::BTreeSet<String> = leaves
        .iter()
        .flat_map(|key| {
            let parts: Vec<&str> = key.split('.').collect();
            (1..parts.len()).map(move |n| parts[..n].join("."))
        })
        .collect();
    for group in groups {
        let node = leaf_node(&schema, &group).expect("group node");
        let resolved = resolve(&schema, node);
        assert!(
            node.get("x-oosst-level").is_none() && resolved.get("x-oosst-level").is_none(),
            "{group} has a level"
        );
    }
}

/// `remove-could-requirements` (docs/21 §12, 2026-12-15): FR-CAL-008,
/// FR-DET-004 and FR-NET-007 are removed. A stored document with
/// `lens.k1`, `lens.focal_px`, `d4.enabled` or `network.https` loads after
/// `strip_retired`, which returns each removed key with its value (A10,
/// A12). The schema no longer lists the keys.
#[test]
fn fr_set_001_fr_cal_008_fr_det_004_fr_net_007_removed_keys_are_stripped() {
    let mut document = json!({
        "lens": {"focal_mm": 8.0, "k1": -0.02, "focal_px": 800.0},
        "d4": {"enabled": true},
        "network": {"https": true, "mdns": false},
        "kf": {"q": 40.0}
    });
    let removed = strip_retired(&mut document);
    assert_eq!(
        removed,
        vec![
            ("lens.k1".to_owned(), json!(-0.02)),
            ("lens.focal_px".to_owned(), json!(800.0)),
            ("d4.enabled".to_owned(), json!(true)),
            ("network.https".to_owned(), json!(true)),
        ]
    );
    // The empty `d4` group is removed too: the schema has no `d4` group.
    assert_eq!(
        document,
        json!({"lens": {"focal_mm": 8.0}, "network": {"mdns": false}, "kf": {"q": 40.0}})
    );
    let settings = Settings::default().apply_patch(&document).expect("valid");
    assert_eq!(settings.lens.focal_mm, Some(8.0));
    assert!(!settings.network.mdns);
    let schema = Settings::schema();
    for key in ["lens.k1", "lens.focal_px", "d4.enabled", "network.https"] {
        assert!(Settings::leaf_schema(key).is_none(), "{key}");
        assert!(
            !Settings::leaves().iter().any(|leaf| leaf.key == key),
            "{key}"
        );
    }
    assert!(schema["$defs"].get("D4Settings").is_none());
    // A `d4` group with a key that is not retired stays and is refused.
    let mut unknown = json!({"d4": {"enabled": false, "other": 1}});
    assert_eq!(strip_retired(&mut unknown).len(), 1);
    assert_eq!(unknown, json!({"d4": {"other": 1}}));
    assert!(Settings::default().apply_patch(&unknown).is_err());
    // Without the strip, each key is refused (deny_unknown_fields).
    for unstripped in [
        json!({"lens": {"k1": 0.0}}),
        json!({"lens": {"focal_px": 800.0}}),
        json!({"d4": {"enabled": false}}),
        json!({"network": {"https": false}}),
    ] {
        assert!(
            Settings::default().apply_patch(&unstripped).is_err(),
            "{unstripped}"
        );
    }
}

/// FR-SET-001, A12: a stored document with the two calibration keys that had
/// no effect or no control (2027-01-01) loads, and the other values stay.
#[test]
fn fr_set_001_the_unused_calibration_keys_are_stripped() {
    let mut document = json!({"calibration": {
        "scale_ema_alpha": 0.1, "reference_px": [320.0, 240.0], "roll_deg": 2.0
    }});
    assert_eq!(
        strip_retired(&mut document),
        vec![
            ("calibration.scale_ema_alpha".to_owned(), json!(0.1)),
            ("calibration.reference_px".to_owned(), json!([320.0, 240.0])),
        ]
    );
    let settings = Settings::default().apply_patch(&document).expect("valid");
    assert_eq!(settings.calibration.roll_deg, 2.0);
    for key in ["calibration.scale_ema_alpha", "calibration.reference_px"] {
        assert!(Settings::leaf_schema(key).is_none(), "{key}");
    }
}

/// FR-DET-004 is removed (docs/21 §12). A stored `detector.primary` of
/// `D4` becomes the schema default of `detector.primary` (`D1`), and `D4`
/// leaves `detector.consensus_set`; an empty set becomes the schema
/// default. `migrate_retired_values` returns each change (A10, A12).
#[test]
fn fr_set_001_fr_det_004_d4_detector_value_becomes_the_default() {
    let defaults = DetectorSettings::default();
    let mut document = json!({
        "detector": {"fusion": "single", "primary": "D4", "consensus_set": ["D1", "D4"]}
    });
    let migrated = migrate_retired_values(&mut document);
    assert_eq!(
        migrated,
        vec![
            ("detector.primary".to_owned(), json!("D4"), json!("D1")),
            (
                "detector.consensus_set".to_owned(),
                json!(["D1", "D4"]),
                json!(["D1"])
            ),
        ]
    );
    let settings = Settings::default().apply_patch(&document).expect("valid");
    assert_eq!(settings.detector.primary, defaults.primary);
    assert_eq!(settings.detector.consensus_set, [DetectorId::D1].into());
    // A set with only D4 becomes the default set.
    let mut only_d4 = json!({"detector": {"consensus_set": ["D4"]}});
    let migrated = migrate_retired_values(&mut only_d4);
    assert_eq!(migrated.len(), 1);
    assert_eq!(migrated[0].2, json!(["D1", "D2", "D3"]));
    let settings = Settings::default().apply_patch(&only_d4).expect("valid");
    assert_eq!(settings.detector.consensus_set, defaults.consensus_set);
    // Other values do not change.
    let mut plain = json!({"detector": {"primary": "D3", "consensus_set": ["D2", "D3"]}});
    let before = plain.clone();
    assert!(migrate_retired_values(&mut plain).is_empty());
    assert_eq!(plain, before);
    assert!(migrate_retired_values(&mut json!(null)).is_empty());
    // The schema has no D4, and a patch with D4 is refused.
    assert!(
        !serde_json::to_string(&Settings::leaf_schema("detector.primary"))
            .expect("json")
            .contains("D4")
    );
    assert!(Settings::default()
        .apply_patch(&json!({"detector": {"primary": "D4"}}))
        .is_err());
}

/// A former full settings document: the three gate sets and delays of the
/// former schema, with the changed values of the scenario.
fn former_document() -> Value {
    let mut document = serde_json::to_value(Settings::default()).expect("json");
    let set = |g7: bool| json!({"G1": true, "G2": true, "G3": true, "G4": true, "G5": true, "G6": true, "G7": g7});
    document["shot"]["gates"] = json!({
        "dry": set(false),
        "air": set(false),
        "cartridge": set(true),
    });
    document["shot"]["gates"]["air"]["G5"] = json!(false);
    document["shot"]["gates"]["cartridge"]["G7"] = json!(false);
    document["shot"]["delay_us"] = json!({"dry": 1000, "air": 2000, "cartridge": 5000});
    document
}

fn context(source: FireMode, live: FireMode, keep_defaults: bool) -> MigrateContext {
    MigrateContext {
        source_fire_mode: source,
        live_fire_mode: live,
        keep_defaults,
    }
}

fn change<'a>(changes: &'a [ShotKeyChange], old_key: &str) -> &'a ShotKeyChange {
    changes
        .iter()
        .find(|change| change.old_key == old_key)
        .unwrap_or_else(|| panic!("no change of {old_key}"))
}

/// "Stored gate settings are converted" and "Stored delays are
/// converted", app settings file row: the newest session is `air`, the
/// current equipment profile is `pistol_22`.
#[test]
fn fr_shot_004_fr_shot_007_app_settings_file_is_converted() {
    let mut document = former_document();
    let changes = migrate_shot(
        &mut document,
        context(FireMode::Air, FireMode::Cartridge, false),
    );
    let settings: Settings = serde_json::from_value(document.clone()).expect("loads");
    let gates = &settings.shot.gates;
    // G4 true is the former and the new default: dropped, stays on.
    assert!(gates.aiming);
    assert!(document["shot"]["gates"].get("aiming").is_none());
    // G5 false is kept.
    assert!(!gates.relative_level);
    // G6 true is the former default: dropped, the new default is off.
    assert!(!gates.fingerprint);
    // G7 false of the cartridge set is kept.
    assert!(!gates.recoil);
    assert_eq!(
        document["shot"]["gates"],
        json!({"relative_level": false, "recoil": false})
    );
    assert_eq!(settings.shot.delay_us.dry, 1000);
    assert_eq!(settings.shot.delay_us.live, 5000);
    // Each former key is reported with its old and its new value (A10).
    assert_eq!(changes.len(), 21 + 2);
    let g5 = change(&changes, "shot.gates.air.G5");
    assert_eq!(g5.new_key.as_deref(), Some("shot.gates.relative_level"));
    assert_eq!((&g5.old, &g5.new), (&json!(false), &Some(json!(false))));
    let g6 = change(&changes, "shot.gates.air.G6");
    assert_eq!((&g6.old, &g6.new), (&json!(true), &Some(json!(false))));
    let g7 = change(&changes, "shot.gates.cartridge.G7");
    assert_eq!(g7.new_key.as_deref(), Some("shot.gates.recoil"));
    assert_eq!(g7.new, Some(json!(false)));
    for unused in [
        "shot.gates.dry.G5",
        "shot.gates.air.G7",
        "shot.gates.cartridge.G4",
    ] {
        assert_eq!(change(&changes, unused).new_key, None, "{unused}");
    }
    let live = change(&changes, "shot.delay_us.cartridge");
    assert_eq!(live.new_key.as_deref(), Some("shot.delay_us.live"));
    assert_eq!(live.new, Some(json!(5000)));
    assert_eq!(change(&changes, "shot.delay_us.air").new_key, None);
    // A converted document gives no more changes.
    assert!(migrate_shot(&mut document, context(FireMode::Air, FireMode::Air, false)).is_empty());
}

/// Without a session the `dry` set is the source; without an equipment
/// profile `live` takes the `air` delay. A stored cartridge G7 `true` keeps
/// the default.
#[test]
fn fr_shot_004_fr_shot_007_without_a_session_or_a_profile() {
    let mut document = former_document();
    document["shot"]["gates"]["cartridge"]["G7"] = json!(true);
    document["shot"]["gates"]["dry"]["G4"] = json!(false);
    migrate_shot(&mut document, context(FireMode::Dry, FireMode::Air, false));
    let settings: Settings = serde_json::from_value(document.clone()).expect("loads");
    // The dry set: G4 false is kept, G5 true is the default.
    assert!(!settings.shot.gates.aiming);
    assert!(settings.shot.gates.relative_level);
    assert!(settings.shot.gates.recoil);
    assert_eq!(document["shot"]["gates"], json!({"aiming": false}));
    assert_eq!(settings.shot.delay_us.live, 2000);
}

/// Equipment layer row: a merge patch with some former keys. A delay of 0
/// is dropped.
#[test]
fn fr_shot_004_fr_shot_007_equipment_layer_is_converted() {
    let mut layer = json!({
        "audio": {"refractory_ms": 150},
        "shot": {
            "gates": {"dry": {"G5": false}, "cartridge": {"G7": true}},
            "delay_us": {"air": 1500, "cartridge": 0, "dry": 0}
        }
    });
    let changes = migrate_shot(
        &mut layer,
        context(FireMode::Dry, FireMode::Cartridge, false),
    );
    assert_eq!(
        layer,
        json!({"audio": {"refractory_ms": 150}, "shot": {"gates": {"relative_level": false}}})
    );
    assert_eq!(changes.len(), 5);
    assert_eq!(
        change(&changes, "shot.gates.cartridge.G7").new,
        Some(json!(true))
    );
    assert_eq!(
        change(&changes, "shot.delay_us.cartridge").new,
        Some(json!(0))
    );
    assert_eq!(change(&changes, "shot.delay_us.dry").new, Some(json!(0)));
    assert!(Settings::default().apply_patch(&layer).is_ok());
}

/// Imported settings file row: the source is `dry`; `live` comes from the
/// current equipment profile.
#[test]
fn fr_shot_004_fr_shot_007_imported_file_is_converted() {
    let mut imported = json!({
        "shot": {
            "gates": {"dry": {"G6": false, "G7": true}, "air": {"G5": false}},
            "delay_us": {"dry": 300, "air": -400}
        }
    });
    let changes = migrate_shot(&mut imported, context(FireMode::Dry, FireMode::Air, false));
    assert_eq!(
        imported,
        json!({"shot": {"gates": {"fingerprint": false}, "delay_us": {"dry": 300, "live": -400}}})
    );
    // G7 of the dry set has no new key: G7 skips dry shots.
    assert_eq!(change(&changes, "shot.gates.dry.G7").new_key, None);
    assert_eq!(change(&changes, "shot.gates.air.G5").new_key, None);
    // The import has the new key already: it keeps its value.
    let mut both = json!({"shot": {"gates": {"air": {"G5": false}, "relative_level": true}}});
    migrate_shot(&mut both, context(FireMode::Air, FireMode::Air, false));
    assert_eq!(both, json!({"shot": {"gates": {"relative_level": true}}}));
}

/// Stored session row: each value is kept, also a former default and a
/// delay of 0, so the record stays exact (A9).
#[test]
fn fr_shot_004_fr_shot_007_stored_session_keeps_each_value() {
    let mut document = former_document();
    document["shot"]["delay_us"]["dry"] = json!(0);
    migrate_shot(&mut document, context(FireMode::Air, FireMode::Air, true));
    assert_eq!(
        document["shot"]["gates"],
        json!({"session": true, "level": true, "refractory": true, "aiming": true,
            "relative_level": false, "fingerprint": true, "recoil": false})
    );
    assert_eq!(
        document["shot"]["delay_us"],
        json!({"dry": 0, "live": 2000})
    );
    let settings: Settings = serde_json::from_value(document).expect("loads");
    assert!(settings.shot.gates.fingerprint);
    // A document of the new schema and a document without `shot` do not
    // change.
    let mut current = serde_json::to_value(Settings::default()).expect("json");
    let before = current.clone();
    assert!(migrate_shot(&mut current, context(FireMode::Air, FireMode::Air, true)).is_empty());
    assert_eq!(current, before);
    assert!(migrate_shot(
        &mut json!({"kf": {"q": 1.0}}),
        context(FireMode::Dry, FireMode::Air, false)
    )
    .is_empty());
}

/// FR-SHOT-005 "Stored fingerprints are converted" (design decision 6):
/// `dry` stays, `live` takes the template of the live fire mode of the
/// gun type, else the other live fire mode, and the rest is retired.
#[test]
fn fr_shot_005_stored_fingerprints_are_converted() {
    let stored = || json!({"dry": {"shots": 5}, "air": {"shots": 6}, "cartridge": {"shots": 7}});
    let mut air_pistol = stored();
    let changes = migrate_fingerprints(&mut air_pistol, FireMode::Air);
    assert_eq!(
        air_pistol,
        json!({"dry": {"shots": 5}, "live": {"shots": 6},
            "retired": {"cartridge": {"shots": 7}}})
    );
    let pairs: Vec<_> = changes
        .iter()
        .map(|change| (change.old_key.as_str(), change.new_key.as_str()))
        .collect();
    assert_eq!(
        pairs,
        vec![("air", "live"), ("cartridge", "retired.cartridge")]
    );
    let mut pistol_22 = stored();
    migrate_fingerprints(&mut pistol_22, FireMode::Cartridge);
    assert_eq!(pistol_22["live"], json!({"shots": 7}));
    assert_eq!(pistol_22["retired"], json!({"air": {"shots": 6}}));
    // Only the other live fire mode has a template: it moves.
    let mut other = json!({"cartridge": {"shots": 7}});
    migrate_fingerprints(&mut other, FireMode::Air);
    assert_eq!(other, json!({"live": {"shots": 7}}));
    // A converted document does not change again.
    let before = air_pistol.clone();
    assert!(migrate_fingerprints(&mut air_pistol, FireMode::Air).is_empty());
    assert_eq!(air_pistol, before);
    assert!(migrate_fingerprints(&mut json!({"dry": {"shots": 5}}), FireMode::Air).is_empty());
}

fn units(image_width: Option<u32>, keep_defaults: bool) -> UnitContext {
    UnitContext {
        image_width,
        keep_defaults,
    }
}

/// "Stored pixel values are converted": the former default is dropped, so
/// the new default applies; another value converts with the width of the
/// saved camera mode, else with 1280 px.
#[test]
fn fr_det_008_stored_px_values_convert() {
    let former = json!({"gate": {"jump_px": 6.0, "min_confidence": 0.7}});
    let mut dropped = former.clone();
    let changes = migrate_units(&mut dropped, units(Some(640), false));
    assert_eq!(dropped, json!({"gate": {"min_confidence": 0.7}}));
    assert_eq!(
        changes,
        vec![UnitKeyChange {
            old_key: "gate.jump_px".into(),
            old: json!(6.0),
            new_key: "gate.jump_pct".into(),
            new: json!(3.0),
            width_px: 640,
        }]
    );
    let settings = Settings::default().apply_patch(&dropped).expect("loads");
    assert_eq!(settings.gate.jump_pct, 3.0);
    assert_eq!(settings.gate.min_confidence, 0.7);

    let mut saved_mode = json!({"gate": {"jump_px": 12}});
    let changes = migrate_units(&mut saved_mode, units(Some(640), false));
    assert_eq!(saved_mode, json!({"gate": {"jump_pct": 1.875}}));
    assert_eq!(changes[0].new, json!(1.875));

    let mut no_mode = json!({"gate": {"jump_px": 12}});
    let changes = migrate_units(&mut no_mode, units(None, false));
    assert_eq!(no_mode, json!({"gate": {"jump_pct": 0.9375}}));
    assert_eq!(changes[0].width_px, REFERENCE_WIDTH_PX);
}

/// `d1.r_min_px`, `d1.r_max_px` and `d2.inlier_tol_px` convert in the same
/// way as `gate.jump_px`; each converted key gives one change.
#[test]
fn fr_det_001_fr_det_002_stored_px_values_convert() {
    let former = json!({
        "d1": {"r_min_px": 10, "r_max_px": 300, "threshold": 70},
        "d2": {"inlier_tol_px": 1.0},
    });
    let mut dropped = former.clone();
    let changes = migrate_units(&mut dropped, units(Some(640), false));
    assert_eq!(dropped, json!({"d1": {"threshold": 70}, "d2": {}}));
    let keys: Vec<_> = changes.iter().map(|c| c.old_key.as_str()).collect();
    assert_eq!(keys, ["d1.r_min_px", "d1.r_max_px", "d2.inlier_tol_px"]);
    let news: Vec<_> = changes.iter().map(|c| c.new.clone()).collect();
    assert_eq!(news, [json!(0.8), json!(45.0), json!(0.08)]);

    let mut other = json!({"d1": {"r_min_px": 8, "r_max_px": 320}, "d2": {"inlier_tol_px": 0.64}});
    migrate_units(&mut other, units(Some(640), false));
    assert_eq!(
        other,
        json!({"d1": {"r_min_pct": 1.25, "r_max_pct": 50.0}, "d2": {"inlier_tol_pct": 0.1}})
    );
    let mut no_mode =
        json!({"d1": {"r_min_px": 16, "r_max_px": 640}, "d2": {"inlier_tol_px": 0.64}});
    migrate_units(&mut no_mode, units(None, false));
    assert_eq!(
        no_mode,
        json!({"d1": {"r_min_pct": 1.25, "r_max_pct": 50.0}, "d2": {"inlier_tol_pct": 0.05}})
    );
    Settings::default().apply_patch(&no_mode).expect("loads");
}

/// A stored session keeps the former default as px of its calibration
/// width (A9), a value outside the new range goes to the nearest limit,
/// and a new key that the document has already keeps its value.
#[test]
fn fr_det_008_stored_session_keeps_its_px_values() {
    let mut session = json!({
        "gate": {"jump_px": 6.0},
        "d1": {"r_min_px": 10, "r_max_px": 300},
        "d2": {"inlier_tol_px": 1.0},
    });
    let changes = migrate_units(&mut session, units(Some(640), true));
    assert_eq!(changes.len(), 4);
    let settings = Settings::default().apply_patch(&session).expect("loads");
    assert_eq!(settings.gate.jump_px(640), 6.0);
    assert_eq!(settings.d1.r_min_px(640), 10.0);
    assert_eq!(settings.d1.r_max_px(640), 300.0);
    assert_eq!(settings.d2.inlier_tol_px(640), 1.0);

    let mut wide = json!({"gate": {"jump_px": 100.0}});
    let changes = migrate_units(&mut wide, units(Some(640), false));
    assert_eq!(wide, json!({"gate": {"jump_pct": 8.0}}));
    assert_eq!(changes[0].new, json!(8.0));

    let mut both = json!({"gate": {"jump_px": 12, "jump_pct": 0.7}});
    let changes = migrate_units(&mut both, units(Some(640), false));
    assert_eq!(both, json!({"gate": {"jump_pct": 0.7}}));
    assert_eq!(changes[0].new, json!(0.7));

    let mut reset = json!({"gate": {"jump_px": null}});
    migrate_units(&mut reset, units(None, false));
    assert_eq!(reset, json!({"gate": {"jump_pct": null}}));

    let mut current = serde_json::to_value(Settings::default()).expect("serialises");
    let before = current.clone();
    assert!(migrate_units(&mut current, units(None, false)).is_empty());
    assert_eq!(current, before);
}

/// The settings are in % of the frame width: the px values of the
/// defaults are pct · 12.8 at 1280 px and half of them at 640 px.
#[test]
fn fr_det_001_fr_det_002_fr_det_008_defaults_scale_with_frame_width() {
    let settings = Settings::default();
    assert_eq!(settings.gate.jump_px(1280), 38.4);
    assert_eq!(settings.gate.jump_px(640), 19.2);
    assert_eq!(settings.d1.r_min_px(1280), 10.24);
    assert_eq!(settings.d1.r_min_px(640), 5.12);
    assert_eq!(settings.d1.r_max_px(1280), 576.0);
    assert_eq!(settings.d1.r_max_px(640), 288.0);
    assert_eq!(settings.d2.inlier_tol_px(1280), 1.024);
    assert_eq!(settings.d2.inlier_tol_px(640), 0.512);
}

/// A setting `int/auto` reads only "auto" or an integer in its range, and the
/// error tells both.
#[test]
fn m0_auto_or_an_integer_in_the_range() {
    type Setting = AutoOr<10, 200>;
    let read = |value: Value| serde_json::from_value::<Setting>(value).map_err(|e| e.to_string());
    assert_eq!(read(json!("auto")), Ok(AutoOr::Auto));
    assert_eq!(read(json!(10)), Ok(AutoOr::Value(10)));
    assert_eq!(read(json!(200)), Ok(AutoOr::Value(200)));
    for value in [json!("fast"), json!(9), json!(201), json!(-10), json!(true)] {
        let error = read(value).unwrap_err();
        assert!(
            error.contains("expected \"auto\" or an integer in 10..=200"),
            "{error}"
        );
    }
}
