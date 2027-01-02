//! Unit tests of the settings file helpers (FR-SET-011).

use super::*;
use crate::access::{settings_patch_allowed, Role};

#[test]
fn fr_set_011_merge_diff_turns_the_old_layer_into_the_new_one() {
    let old = json!({"a": {"b": 1, "c": 2}, "d": 3, "e": [1]});
    let new = json!({"a": {"b": 1, "c": 5}, "e": [2], "f": {"g": true}});
    let diff = merge_diff(&old, &new);
    assert_eq!(
        diff,
        json!({"a": {"c": 5}, "d": null, "e": [2], "f": {"g": true}})
    );
    let mut patched = old.clone();
    oosst_core::settings::merge_patch(&mut patched, &diff);
    assert_eq!(patched, new);
    assert_eq!(merge_diff(&new, &new), json!({}));
}

#[test]
fn fr_set_011_patch_keys_are_the_sorted_leaves() {
    let diff = json!({"metrics": {"followthrough_ms": 700}, "analysis": {"x": null}});
    assert_eq!(
        patch_keys(&diff),
        vec![
            "analysis.x".to_owned(),
            "metrics.followthrough_ms".to_owned()
        ]
    );
    assert!(patch_keys(&json!({})).is_empty());
}

#[test]
fn fr_set_011_role_limit_uses_the_changed_keys_only() {
    let base = Settings::default();
    let mut file = serde_json::to_value(&base).expect("settings");
    file["metrics"]["followthrough_ms"] = json!(700);
    let plan = plan(
        &json!({"schema": EXPORT_SCHEMA, "settings": file.clone()}),
        &base,
        &[],
        &[],
        oosst_core::audio::FireMode::Air,
        None,
    )
    .unwrap_or_else(|problems| panic!("{problems:?}"));
    // The whole layer has network keys, but only a metrics key changes.
    assert!(settings_patch_allowed(Role::Coach, &plan.diff));
    let network = file["network"].as_object().expect("network").clone();
    let (key, value) = network
        .iter()
        .find(|(_, value)| value.is_boolean())
        .expect("a boolean network setting");
    file["network"][key] = json!(!value.as_bool().unwrap_or_default());
    let plan = plan_ok(&file, &base);
    assert!(!settings_patch_allowed(Role::Coach, &plan.diff));
    assert!(settings_patch_allowed(Role::Owner, &plan.diff));
}

fn plan_ok(settings: &Value, base: &Settings) -> Plan {
    plan(
        &json!({"schema": EXPORT_SCHEMA, "settings": settings}),
        base,
        &[],
        &[],
        oosst_core::audio::FireMode::Air,
        None,
    )
    .unwrap_or_else(|problems| panic!("{problems:?}"))
}

#[test]
fn fr_set_011_profiles_skip_identical_and_rename_same_name() {
    let stored = json!({"id": "e1", "name": "Pistol", "gun_type": "air_pistol", "projectile_mm": 4.5,
        "notes": "", "camera": {}, "detection": {}, "audio": {}, "fingerprints": {}});
    let same = profile_fields(&stored);
    let mut other = same.clone();
    other["notes"] = json!("club");
    let file = json!({"schema": EXPORT_SCHEMA, "settings": {}, "equipment": [same, other]});
    let plan = plan(
        &file,
        &Settings::default(),
        &[],
        &[stored],
        oosst_core::audio::FireMode::Air,
        None,
    )
    .unwrap_or_else(|problems| panic!("{problems:?}"));
    assert_eq!(plan.profile_skip, 1);
    assert_eq!(plan.profiles.len(), 1);
    assert_eq!(plan.profiles[0].name.as_deref(), Some("Pistol (imported)"));
}

/// A second import of the same file adds nothing, also when the first
/// import changed the name. A long name keeps its suffix.
#[test]
fn fr_set_011_a_second_import_of_a_renamed_profile_adds_nothing() {
    let profile = |name: &str, notes: &str| {
        json!({"id": "e1", "name": name, "gun_type": "air_pistol", "projectile_mm": 4.5,
        "notes": notes, "camera": {}, "detection": {}, "audio": {}})
    };
    let import = |stored: &[Value], item: &Value| {
        let file = json!({"schema": EXPORT_SCHEMA, "settings": {}, "equipment": [item]});
        let plan = plan(
            &file,
            &Settings::default(),
            &[],
            stored,
            oosst_core::audio::FireMode::Air,
            None,
        )
        .unwrap_or_else(|problems| panic!("{problems:?}"));
        let name = plan.profiles.first().and_then(|patch| patch.name.clone());
        (plan.profile_skip, name)
    };
    let mut stored = vec![profile("Pistol", "")];
    let club = profile("Pistol", "club");
    let (_, name) = import(&stored, &club);
    assert_eq!(name.as_deref(), Some("Pistol (imported)"));
    stored.push(profile("Pistol (imported)", "club"));
    assert_eq!(import(&stored, &club), (1, None));
    let (_, name) = import(&stored, &profile("Pistol", "match"));
    assert_eq!(name.as_deref(), Some("Pistol (imported 2)"));
    let long = "P".repeat(80);
    let (_, name) = import(&[profile(&long, "")], &profile(&long, "club"));
    assert_eq!(name, Some(format!("{} (imported)", "P".repeat(69))));
}

/// Two stations exchange their files again and again. Before, each import of
/// a renamed profile got one more ending, and the list doubled each time.
#[test]
fn fr_set_011_an_exchange_between_stations_does_not_repeat_the_copies() {
    let profile = |name: &str, notes: &str| {
        json!({"name": name, "gun_type": "air_pistol", "projectile_mm": 4.5,
        "notes": notes, "camera": {}, "detection": {}, "audio": {}})
    };
    let import = |stored: &mut Vec<Value>, items: &[Value]| {
        let file = json!({"schema": EXPORT_SCHEMA, "settings": {}, "equipment": items});
        let plan = plan(
            &file,
            &Settings::default(),
            &[],
            stored,
            oosst_core::audio::FireMode::Air,
            None,
        )
        .unwrap_or_else(|problems| panic!("{problems:?}"));
        for patch in &plan.profiles {
            stored.push(profile(
                patch.name.as_deref().unwrap_or_default(),
                patch.notes.as_deref().unwrap_or_default(),
            ));
        }
    };
    let long = "P".repeat(80);
    let mut left = vec![profile("Pistol", "left"), profile(&long, "left")];
    let mut right = vec![profile("Pistol", "right"), profile(&long, "right")];
    for _ in 0..4 {
        let file = left.clone();
        import(&mut right, &file);
        let file = right.clone();
        import(&mut left, &file);
    }
    assert_eq!((left.len(), right.len()), (4, 4), "{left:#?}");
    assert_eq!(left[2]["name"], "Pistol (imported)");
    // A name that ends with a number of the user is not a copy.
    import(&mut left, &[profile("Pistol 2", "left")]);
    assert_eq!(left.len(), 5);
}

/// A new name is different from each other name of the file and the library.
#[test]
fn fr_set_011_a_new_name_is_free_in_the_file_and_in_the_library() {
    let profile = |name: &str, notes: &str| {
        json!({"name": name, "gun_type": "air_pistol", "projectile_mm": 4.5,
        "notes": notes, "camera": {}, "detection": {}, "audio": {}})
    };
    let stored = [profile("A", "1"), profile("A (imported 2)", "2")];
    for reverse in [false, true] {
        let mut items = vec![profile("A", "3"), profile("A (imported)", "4")];
        if reverse {
            items.reverse();
        }
        let file = json!({"schema": EXPORT_SCHEMA, "settings": {}, "equipment": items});
        let plan = plan(
            &file,
            &Settings::default(),
            &[],
            &stored,
            oosst_core::audio::FireMode::Air,
            None,
        )
        .unwrap_or_else(|problems| panic!("{problems:?}"));
        let mut names: Vec<_> = plan
            .profiles
            .iter()
            .filter_map(|patch| patch.name.clone())
            .collect();
        names.sort();
        assert_eq!(names, ["A (imported 3)", "A (imported)"]);
    }
}

/// The names of the copies of an import, also of the older versions that
/// added one more ending each time.
#[test]
fn fr_set_011_the_original_name_has_no_ending_of_an_import() {
    for (name, original) in [
        ("A", "A"),
        ("A (imported)", "A"),
        ("A (imported 12)", "A"),
        ("A (imported) (imported 3) (imported)", "A"),
        ("A (imported x)", "A (imported x)"),
        ("A (imported", "A (imported"),
        ("A (imported) B", "A (imported) B"),
        (" (imported)", " (imported)"),
    ] {
        assert_eq!(original_name(name), original);
    }
    let long = "P".repeat(80);
    assert!(same_original(&long, &imported_name(&long, 1)));
    assert!(same_original(&imported_name(&long, 9999), &long));
    assert!(!same_original(&long, &"P".repeat(69)));
    assert!(!same_original("Pistol (imported)", "Pistol 2"));
}

/// A file with thousands of profiles has an answer in time (NFR-SEC-003).
#[test]
fn nfr_sec_003_a_file_with_thousands_of_profiles_is_fast() {
    let profile = |name: String, notes: usize| {
        json!({"name": name, "gun_type": "air_pistol", "projectile_mm": 4.5,
        "notes": notes.to_string(), "camera": {}, "detection": {}, "audio": {}})
    };
    let stored: Vec<Value> = (0..5000).map(|i| profile("A".to_owned(), i)).collect();
    let items: Vec<Value> = (0..5000)
        .map(|i| profile("A".to_owned(), i + 2500))
        .collect();
    let file = json!({"schema": EXPORT_SCHEMA, "settings": {}, "equipment": items});
    let start = std::time::Instant::now();
    let plan = plan(
        &file,
        &Settings::default(),
        &[],
        &stored,
        oosst_core::audio::FireMode::Air,
        None,
    )
    .unwrap_or_else(|problems| panic!("{problems:?}"));
    assert_eq!((plan.profiles.len(), plan.profile_skip), (2500, 2500));
    // The time must not grow with the product of the two lists.
    let time = start.elapsed();
    assert!(time < std::time::Duration::from_secs(20), "{time:?}");
}

/// The same preset or profile two times in a file is one new item. Before,
/// each export and import of such a file made the library longer.
#[test]
fn fr_set_011_an_item_two_times_in_the_file_is_added_once() {
    let profile = |notes: &str| {
        json!({"name": "Pistol", "gun_type": "air_pistol", "projectile_mm": 4.5,
        "notes": notes, "camera": {}, "detection": {}, "audio": {}})
    };
    let preset = |name: &str| {
        let mut document = presets::document("free_training").expect("preset");
        document["name"] = json!(name);
        document
    };
    let file = json!({"schema": EXPORT_SCHEMA, "settings": {},
        "presets": [preset("A"), preset("B"), preset("A")],
        "equipment": [profile(""), profile("club"), profile(""), profile("club")]});
    let plan = plan(
        &file,
        &Settings::default(),
        &[],
        &[profile("match")],
        oosst_core::audio::FireMode::Air,
        None,
    )
    .unwrap_or_else(|problems| panic!("{problems:?}"));
    assert_eq!((plan.presets.len(), plan.preset_skip), (2, 1));
    assert_eq!((plan.profiles.len(), plan.profile_skip), (2, 2));
}

/// A12: a profile of an older station imports with its other values. The
/// row of the station that made the file still has the former keys.
#[test]
fn fr_set_011_a_profile_with_former_keys_imports() {
    let old = json!({"id": "e1", "name": "Old", "gun_type": "air_pistol", "projectile_mm": 4.5,
        "notes": "", "camera": {},
        "detection": {"lens": {"k1": 0.1}, "d4": {"enabled": true}, "d1": {"threshold": 90}},
        "audio": {"shot": {"gates": {"dry": {"G5": false}}, "velocity_lead_ms": 3.0}}});
    let import = |stored: &[Value]| {
        plan(
            &json!({"schema": EXPORT_SCHEMA, "settings": {}, "equipment": [profile_fields(&old)]}),
            &Settings::default(),
            &[],
            stored,
            oosst_core::audio::FireMode::Air,
            None,
        )
        .unwrap_or_else(|problems| panic!("{problems:?}"))
    };
    let new = import(&[]);
    assert_eq!(new.profiles.len(), 1);
    let detection = new.profiles[0].detection.as_ref().expect("detection");
    assert_eq!(detection["d1"]["threshold"], 90);
    let audio = new.profiles[0].audio.as_ref().expect("audio");
    assert_eq!(audio["shot"]["gates"], json!({"relative_level": false}));
    for former in ["k1", "d4", "G5", "velocity_lead_ms"] {
        assert!(!format!("{detection}{audio}").contains(former), "{former}");
    }
    assert_eq!(import(std::slice::from_ref(&old)).profile_skip, 1);
}

#[test]
fn fr_set_011_device_ids_stay_on_their_computer() {
    let mut base = Settings::default();
    base.camera.device_id = Some("cam-1".into());
    let mut file = portable(serde_json::to_value(&base).expect("settings"));
    assert!(file["camera"].get("device_id").is_none());
    assert!(file["audio"].get("device_id").is_none());
    // A file from another computer does not change the local device ids.
    file["camera"]["device_id"] = json!("cam-2");
    let plan = plan_ok(&file, &base);
    assert_eq!(plan.diff, json!({}));
}

/// The A/V offset belongs to the camera and the microphone of a station
/// (docs/09 §6.3). A file never changes it, with or without a value.
#[test]
fn fr_set_011_the_av_offset_stays_on_its_computer() {
    let base = Settings {
        av_offset_us: 12_000,
        ..Settings::default()
    };
    let file = portable(serde_json::to_value(&base).expect("settings"));
    assert!(file.get("av_offset_us").is_none());
    assert_eq!(plan_ok(&json!({}), &base).diff, json!({}));
    assert_eq!(
        plan_ok(&json!({"av_offset_us": -3000}), &base).diff,
        json!({})
    );
}

/// A profile of the file has no microphone: with the id of another
/// computer, no sound would come in after the user selects the profile.
#[test]
fn fr_set_011_a_profile_has_no_microphone() {
    let row = json!({"id": "e1", "name": "Pistol", "gun_type": "air_pistol", "projectile_mm": 4.5,
        "notes": "", "camera": {}, "detection": {},
        "audio": {"audio": {"device_id": "mic:Desk", "abs_threshold_db": -40.0}}});
    let kept = json!({"audio": {"abs_threshold_db": -40.0}});
    assert_eq!(profile_fields(&row)["audio"], kept);
    // A file of an older station still has the id.
    let file = json!({"schema": EXPORT_SCHEMA, "settings": {}, "equipment": [row]});
    let plan = plan(
        &file,
        &Settings::default(),
        &[],
        &[],
        oosst_core::audio::FireMode::Air,
        None,
    )
    .unwrap_or_else(|problems| panic!("{problems:?}"));
    assert_eq!(plan.profiles[0].audio, Some(kept));
}

/// Q-PAR-1: an exported file with the retired `shot.velocity_lead_ms`
/// imports with its other values (A12).
#[test]
fn fr_set_011_import_with_a_retired_key_keeps_the_other_values() {
    let plan = plan_ok(
        &json!({"shot": {"velocity_lead_ms": 12.0, "confirm_window_ms": 80}}),
        &Settings::default(),
    );
    assert_eq!(plan.diff["shot"]["confirm_window_ms"], 80);
    assert!(!plan.diff.to_string().contains("velocity_lead_ms"));
}

/// `remove-could-requirements` (docs/21 §12): an exported file with the
/// removed keys and `detector.primary = "D4"` imports with its other
/// values (A12). `D4` becomes the schema default of `detector.primary`.
#[test]
fn fr_set_011_import_with_removed_could_keys_keeps_the_other_values() {
    let mut base = Settings::default();
    base.detector.primary = oosst_core::settings::DetectorId::D3;
    let plan = plan_ok(
        &json!({
            "lens": {"k1": 0.0, "focal_px": null},
            "d4": {"enabled": false},
            "network": {"https": false},
            "detector": {"primary": "D4"},
            "kf": {"q": 40.0}
        }),
        &base,
    );
    assert_eq!(plan.diff["kf"]["q"], 40.0);
    assert_eq!(plan.diff["detector"]["primary"], "D1");
    for removed in ["k1", "focal_px", "d4", "https", "D4"] {
        assert!(!plan.diff.to_string().contains(removed), "{removed}");
    }
}

/// FR-SHOT-004 "Stored gate settings are converted" and FR-SHOT-007
/// "Stored delays are converted" (design decision 6): an imported file of
/// an older station takes the `dry` gate set and the live delay of the
/// current equipment profile.
#[test]
fn fr_shot_004_fr_shot_007_imported_file_is_converted() {
    let file = json!({"shot": {
        "gates": {"dry": {"G4": true, "G5": false}, "air": {"G4": false}},
        "delay_us": {"dry": 0, "air": 2000, "cartridge": 5000}
    }});
    let plan = plan(
        &json!({"schema": EXPORT_SCHEMA, "settings": file}),
        &Settings::default(),
        &[],
        &[],
        oosst_core::audio::FireMode::Cartridge,
        None,
    )
    .unwrap_or_else(|problems| panic!("{problems:?}"));
    assert_eq!(
        plan.diff,
        json!({"shot": {"gates": {"relative_level": false}, "delay_us": {"live": 5000}}})
    );
}

/// FR-DET-008 "Stored pixel values are converted", import: the former
/// default gives the new default, another value converts with the width
/// of the saved camera mode, else with 1280 px. A profile converts with
/// the width of its own camera mode.
#[test]
fn fr_det_008_imported_px_values_convert() {
    let import = |settings: Value, width: Option<u32>| {
        plan(
            &json!({"schema": EXPORT_SCHEMA, "settings": settings}),
            &Settings::default(),
            &[],
            &[],
            oosst_core::audio::FireMode::Air,
            width,
        )
        .unwrap_or_else(|problems| panic!("{problems:?}"))
        .diff
    };
    let former_default = json!({"gate": {"jump_px": 6.0}, "d2": {"inlier_tol_px": 1.0}});
    assert_eq!(import(former_default, Some(640)), json!({}));
    let other = json!({"gate": {"jump_px": 12}, "d1": {"r_max_px": 320}});
    assert_eq!(
        import(other.clone(), Some(640)),
        json!({"gate": {"jump_pct": 1.875}, "d1": {"r_max_pct": 50.0}})
    );
    assert_eq!(
        import(other, None),
        json!({"gate": {"jump_pct": 0.9375}, "d1": {"r_max_pct": 25.0}})
    );
    let profile = json!({"name": "Rifle", "gun_type": "air_rifle",
        "camera": {"mode": {"fourcc": "GREY", "width": 640, "height": 480,
            "interval_numerator": 1, "interval_denominator": 60}},
        "detection": {"gate": {"jump_px": 12}}, "audio": {}});
    let plan = plan(
        &json!({"schema": EXPORT_SCHEMA, "settings": {}, "equipment": [profile]}),
        &Settings::default(),
        &[],
        &[],
        oosst_core::audio::FireMode::Air,
        None,
    )
    .unwrap_or_else(|problems| panic!("{problems:?}"));
    assert_eq!(
        plan.profiles[0].detection,
        Some(json!({"gate": {"jump_pct": 1.875}}))
    );
}

/// FR-SET-011 "A list of the file is not a list": the import tells it, and
/// does not ignore the presets and the profiles.
#[test]
fn fr_set_011_presets_and_profiles_must_be_lists() {
    let check = |file: &Value| {
        let fire_mode = oosst_core::audio::FireMode::Air;
        plan(file, &Settings::default(), &[], &[], fire_mode, None).map(|_| ())
    };
    let mut file = json!({"schema": EXPORT_SCHEMA, "settings": {}, "presets": null});
    assert_eq!(check(&file), Ok(()));
    file["presets"] = json!({"name": "My preset"});
    file["equipment"] = json!("Pistol");
    let problems = ["presets: must be a list", "equipment: must be a list"];
    assert_eq!(check(&file), Err(problems.map(str::to_owned).to_vec()));
}
