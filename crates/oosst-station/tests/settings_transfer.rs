//! Settings file export and import over REST (FR-SET-011, docs/16 §7).
//! The tests start the station binary with a temporary library and
//! temporary settings files.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};

fn folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    folder
}

async fn call(port: u16, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
    json_request(port, method, path, body).await
}

/// A custom preset: a copy of the built-in free training with a new name.
async fn custom_preset(port: u16, name: &str) -> Value {
    let (status, mut document) = call(port, "GET", "/api/v1/presets/free_training", None).await;
    assert_eq!(status, 200, "{document}");
    document["name"] = json!(name);
    let (status, row) = call(port, "POST", "/api/v1/presets", Some(document)).await;
    assert_eq!(status, 201, "{row}");
    row
}

async fn custom_count(port: u16) -> usize {
    let (_, list) = call(port, "GET", "/api/v1/presets", None).await;
    list.as_array()
        .expect("presets")
        .iter()
        .filter(|item| item["source"] != "built_in" && item["source"] != "builtin")
        .count()
}

#[tokio::test]
async fn fr_set_011_export_has_the_settings_presets_and_optional_profiles() {
    let folder = folder("settings-export");
    let station = start(&folder, &[]).await;
    let port = station.port;
    custom_preset(port, "Club evening").await;
    let (status, _) = call(
        port,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"metrics": {"followthrough_ms": 700}})),
    )
    .await;
    assert_eq!(status, 200);
    let (status, file) = call(port, "GET", "/api/v1/settings/export", None).await;
    assert_eq!(status, 200, "{file}");
    assert_eq!(file["schema"], "oosst.settings_export.v1");
    assert!(file["core_version"].is_string());
    assert_eq!(file["settings"]["metrics"]["followthrough_ms"], 700);
    let presets = file["presets"].as_array().expect("presets");
    assert_eq!(presets.len(), 1);
    assert_eq!(presets[0]["name"], "Club evening");
    assert!(file.get("equipment").is_none());
    // No device ids, no camera device document and no pairing data.
    assert!(file["settings"]["camera"].get("device_id").is_none());
    assert!(file["settings"]["audio"].get("device_id").is_none());
    assert!(file.get("camera").is_none());
    assert!(!file.to_string().contains("token"));

    let (status, file) = call(port, "GET", "/api/v1/settings/export?equipment=true", None).await;
    assert_eq!(status, 200);
    let profiles = file["equipment"].as_array().expect("equipment");
    assert!(!profiles.is_empty());
    assert!(profiles[0].get("id").is_none());
    assert!(profiles[0].get("fingerprints").is_none());
}

#[tokio::test]
async fn fr_set_011_invalid_file_changes_nothing_and_lists_every_problem() {
    let folder = folder("settings-invalid");
    let station = start(&folder, &[]).await;
    let port = station.port;
    let (_, before) = call(port, "GET", "/api/v1/settings/app", None).await;
    let (_, mut preset) = call(port, "GET", "/api/v1/presets/free_training", None).await;
    preset["phases"] = json!([]);
    let file = json!({
        "schema": "oosst.settings_export.v1",
        "settings": {"metrics": {"followthrough_ms": 5}},
        "presets": [preset],
    });
    let (status, error) = call(port, "POST", "/api/v1/settings/import", Some(file)).await;
    assert_eq!(status, 400, "{error}");
    assert_eq!(error["error"]["code"], "invalid_args");
    let problems = error["error"]["details"]["problems"]
        .as_array()
        .expect("problems");
    assert!(
        problems
            .iter()
            .any(|p| p.as_str().unwrap_or_default().starts_with("settings:")),
        "{problems:?}"
    );
    assert!(
        problems
            .iter()
            .any(|p| p.as_str().unwrap_or_default().starts_with("presets[0]:")),
        "{problems:?}"
    );
    let (_, after) = call(port, "GET", "/api/v1/settings/app", None).await;
    assert_eq!(before["settings"], after["settings"]);
    assert_eq!(custom_count(port).await, 0);

    let (status, error) = call(
        port,
        "POST",
        "/api/v1/settings/import",
        Some(json!({"schema": "other", "settings": {}})),
    )
    .await;
    assert_eq!(status, 400);
    assert!(error["error"]["details"]["problems"][0]
        .as_str()
        .unwrap_or_default()
        .starts_with("schema:"));
}

#[tokio::test]
async fn fr_set_011_dry_run_reports_and_import_applies_without_duplicates() {
    let source = folder("settings-source");
    let station = start(&source, &[]).await;
    let port = station.port;
    custom_preset(port, "Club evening").await;
    call(
        port,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"metrics": {"followthrough_ms": 900}})),
    )
    .await;
    let (_, file) = call(port, "GET", "/api/v1/settings/export?equipment=true", None).await;
    drop(station);

    let target = folder("settings-target");
    let station = start(&target, &[]).await;
    let port = station.port;
    let (status, plan) = call(
        port,
        "POST",
        "/api/v1/settings/import?dry_run=true",
        Some(file.clone()),
    )
    .await;
    assert_eq!(status, 200, "{plan}");
    assert_eq!(plan["dry_run"], true);
    assert!(plan["changed_keys"]
        .as_array()
        .expect("keys")
        .contains(&json!("metrics.followthrough_ms")));
    assert_eq!(plan["presets"]["add"], 1);
    // The default profile of the new library has the same fields.
    assert_eq!(plan["equipment"]["skip"], 1);
    assert_eq!(custom_count(port).await, 0);
    let (_, app) = call(port, "GET", "/api/v1/settings/app", None).await;
    assert_eq!(app["settings"]["metrics"]["followthrough_ms"], 500);

    let (status, done) = call(port, "POST", "/api/v1/settings/import", Some(file.clone())).await;
    assert_eq!(status, 200, "{done}");
    assert_eq!(done["presets"]["add"], 1);
    let (_, app) = call(port, "GET", "/api/v1/settings/app", None).await;
    assert_eq!(app["settings"]["metrics"]["followthrough_ms"], 900);
    assert_eq!(custom_count(port).await, 1);
    let (_, list) = call(port, "GET", "/api/v1/presets", None).await;
    assert!(list
        .as_array()
        .expect("presets")
        .iter()
        .any(|item| item["name"] == "Club evening" && item["source"] == "imported"));

    // The second import adds nothing.
    let (status, again) = call(port, "POST", "/api/v1/settings/import", Some(file)).await;
    assert_eq!(status, 200, "{again}");
    assert_eq!(again["presets"], json!({"add": 0, "skip": 1}));
    assert_eq!(again["changed_keys"], json!([]));
    assert_eq!(custom_count(port).await, 1);
}

/// FR-SET-001: an export of 0.8.6 has each value, also the former
/// detection defaults. An import takes the new defaults, and it keeps the
/// values that the user selected. The export of this version has only the
/// changed values.
#[tokio::test]
async fn fr_set_011_export_of_an_older_version_gets_the_new_defaults() {
    let folder = folder("settings-old-export");
    let station = start(&folder, &[]).await;
    let port = station.port;
    let (_, before) = call(port, "GET", "/api/v1/settings/app", None).await;
    let settings = json!({
        "d1": {"r_max_pct": 25.0},
        "gate": {"radius_pct": 8.0, "jump_pct": 0.9},
    });
    let old = json!({"schema": "oosst.settings_export.v1", "settings": settings, "presets": []});
    let (status, plan) = call(port, "POST", "/api/v1/settings/import", Some(old)).await;
    assert_eq!(status, 200, "{plan}");
    assert_eq!(plan["changed_keys"], json!(["gate.jump_pct"]));
    let (_, after) = call(port, "GET", "/api/v1/settings/app", None).await;
    assert_eq!(after["settings"]["gate"]["jump_pct"], 0.9);
    for (group, key) in [("d1", "r_max_pct"), ("gate", "radius_pct")] {
        let (new, default) = (
            &after["settings"][group][key],
            &before["settings"][group][key],
        );
        assert_eq!(new, default, "{group}.{key}");
    }
    let (_, file) = call(port, "GET", "/api/v1/settings/export", None).await;
    assert_eq!(file["changes_only"], true);
    assert_eq!(file["settings"], json!({"gate": {"jump_pct": 0.9}}));
    // The same values in a file of this version are the choice of the user.
    let new = json!({"schema": "oosst.settings_export.v1", "changes_only": true,
        "settings": settings, "presets": []});
    let (status, done) = call(port, "POST", "/api/v1/settings/import", Some(new)).await;
    assert_eq!(status, 200, "{done}");
    let (_, chosen) = call(port, "GET", "/api/v1/settings/app", None).await;
    assert_eq!(chosen["settings"]["d1"]["r_max_pct"], 25.0);
}
