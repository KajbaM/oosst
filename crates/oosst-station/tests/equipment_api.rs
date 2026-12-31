//! Equipment profiles over REST (FR-PRO-002, FR-CAP-007; docs/17 §4.3).
//! The tests start the station binary with a temporary library.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/accuracy_ap10.json"
);
const CAMERA: &str = "oosst-sim-camera";
/// V4L2 ids of `Auto Exposure` and `Exposure Time, Absolute`.
const AUTO_EXPOSURE: &str = "10094849";
const EXPOSURE: &str = "10094850";

fn folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    folder
}

async fn get(port: u16, path: &str) -> Value {
    let (status, body) = json_request(port, "GET", path, None).await;
    assert_eq!(status, 200, "{path}: {body}");
    body
}

/// The current exposure of the simulated camera.
async fn exposure(port: u16) -> Value {
    let controls = get(port, &format!("/api/v1/devices/cameras/{CAMERA}/controls")).await;
    controls
        .as_array()
        .expect("controls")
        .iter()
        .find(|control| control["id"] == EXPOSURE)
        .map(|control| control["current"].clone())
        .expect("exposure control")
}

/// FR-PRO-002: a session opens with the camera controls, detection
/// settings and audio settings of the current equipment profile.
/// FR-CAP-007: two profiles of the same camera keep their own exposure.
#[tokio::test]
async fn fr_pro_002_selecting_equipment_applies_its_settings() {
    let folder = folder("equipment-apply");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;
    let list = get(port, "/api/v1/equipment").await;
    assert_eq!(list["equipment"].as_array().map(Vec::len), Some(1));
    assert_eq!(list["current_id"], list["equipment"][0]["id"]);

    let mut ids = Vec::new();
    for (name, exposure, threshold, refractory) in [("A", 20, 90, 150), ("B", 50, 70, 200)] {
        let (status, row) = json_request(
            port,
            "POST",
            "/api/v1/equipment",
            Some(json!({"name": name, "gun_type": "air_pistol",
                "camera": {"device_id": CAMERA,
                    "controls": {AUTO_EXPOSURE: 1, EXPOSURE: exposure}},
                "detection": {"d1": {"threshold": threshold}},
                "audio": {"audio": {"refractory_ms": refractory}}})),
        )
        .await;
        assert_eq!(status, 201, "{row}");
        ids.push(row["id"].as_str().expect("id").to_owned());
    }
    let (status, error) = json_request(
        port,
        "POST",
        "/api/v1/equipment",
        Some(json!({"name": "C", "detection": {"station": {"port": 1}}})),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(error["error"]["details"]["field"], "detection");

    for (index, (exposure_us, threshold, refractory)) in
        [(50, 70, 200), (20, 90, 150)].into_iter().enumerate()
    {
        let id = &ids[1 - index];
        let (status, body) = json_request(
            port,
            "PUT",
            "/api/v1/equipment/current",
            Some(json!({"id": id})),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        let (status, session) = json_request(
            port,
            "POST",
            "/api/v1/session",
            Some(json!({"target_id": "issf_10m_air_pistol", "input_mode": "camera"})),
        )
        .await;
        assert_eq!(status, 200, "{session}");
        let (status, _) = json_request(
            port,
            "PUT",
            "/api/v1/equipment/current",
            Some(json!({"id": ids[index]})),
        )
        .await;
        assert_eq!(status, 409, "the equipment is fixed while a session runs");
        assert_eq!(exposure(port).await, json!(exposure_us));
        let settings = get(port, "/api/v1/settings/app").await;
        assert_eq!(settings["settings"]["d1"]["threshold"], threshold);
        assert_eq!(settings["settings"]["audio"]["refractory_ms"], refractory);
        let (status, _) = json_request(
            port,
            "POST",
            "/api/v1/session/action",
            Some(json!({"name": "session.end"})),
        )
        .await;
        assert_eq!(status, 200);
    }

    // A settings change goes into the current profile (A) only.
    let (status, body) = json_request(
        port,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"d1": {"threshold": 75}, "gate": {"min_confidence": 0.7}})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let a = get(port, &format!("/api/v1/equipment/{}", ids[0])).await;
    assert_eq!(a["detection"]["d1"]["threshold"], 75);
    assert_eq!(a["detection"]["gate"]["min_confidence"], 0.7);
    assert_eq!(a["audio"], json!({"audio": {"refractory_ms": 150}}));
    let b = get(port, &format!("/api/v1/equipment/{}", ids[1])).await;
    assert_eq!(b["detection"], json!({"d1": {"threshold": 70}}));
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-PRO-002 "Gun type gives the live fire mode": the gun type of the
/// current profile gives the fire mode of live shots (FR-SHOT-015).
#[tokio::test]
async fn fr_pro_002_gun_type_gives_the_live_fire_mode() {
    let folder = folder("equipment-fire-mode");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;
    // The default profile has no gun type: `air`.
    let audio = get(port, "/api/v1/audio").await;
    assert_eq!(audio["live_fire_mode"], "air", "{audio}");
    for (gun_type, mode) in [("pistol_22", "cartridge"), ("air_rifle", "air")] {
        let (status, row) = json_request(
            port,
            "POST",
            "/api/v1/equipment",
            Some(json!({"name": gun_type, "gun_type": gun_type})),
        )
        .await;
        assert_eq!(status, 201, "{row}");
        let (status, body) = json_request(
            port,
            "PUT",
            "/api/v1/equipment/current",
            Some(json!({"id": row["id"]})),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        let audio = get(port, "/api/v1/audio").await;
        assert_eq!(audio["live_fire_mode"], mode, "{gun_type}");
    }
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-CAP-007: the control values that an older station saved per camera
/// become the camera part of the default profile, and the settings file
/// keeps them.
#[tokio::test]
async fn fr_cap_007_per_device_values_become_the_default_profile() {
    let folder = folder("equipment-legacy");
    let legacy = json!({"selected_device_id": "usb-cam",
        "controls": {"usb-cam": {"10094850": 120}, "other": {"1": 2}}});
    let file = folder.join("station-settings.json");
    std::fs::write(&file, legacy.to_string()).expect("settings file");
    let station = start(&folder, &[]).await;
    let list = get(station.port, "/api/v1/equipment").await;
    let default = &list["equipment"][0];
    assert_eq!(list["current_id"], default["id"]);
    assert_eq!(default["camera"]["device_id"], "usb-cam");
    assert_eq!(default["camera"]["controls"], json!({"10094850": 120}));
    drop(station);
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(&file).expect("file")).expect("json");
    assert_eq!(saved["controls"], legacy["controls"]);
    assert_eq!(saved["selected_equipment_id"], default["id"]);
    let _ = std::fs::remove_dir_all(folder);
}

/// NFR-REL-022: a value that this version does not know stops neither the
/// other values nor the camera controls of the current profile.
#[tokio::test]
async fn nfr_rel_022_one_bad_value_does_not_stop_the_equipment_profile() {
    let folder = folder("equipment-bad-value");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let id = get(station.port, "/api/v1/equipment").await["current_id"].clone();
    drop(station);
    let camera = json!({"device_id": CAMERA, "controls": {AUTO_EXPOSURE: 1, EXPOSURE: 20}});
    let detection = json!({"d1": {"threshold": 70, "future": 1}});
    rusqlite::Connection::open(folder.join("oosst.db"))
        .expect("library")
        .execute(
            "UPDATE equipment_profile SET camera_json=?1,detection_json=?2",
            [camera.to_string(), detection.to_string()],
        )
        .expect("bad value");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;
    assert_eq!(get(port, "/api/v1/equipment").await["current_id"], id);
    let app = get(port, "/api/v1/settings/app").await;
    assert_eq!(app["settings"]["d1"]["threshold"], 70);
    let reason = app["load_error"].as_str().expect("a reason");
    assert!(reason.contains("Equipment profile"), "{reason}");
    assert!(reason.contains("future"), "{reason}");
    // The next change of the profile stores it without the bad value.
    let patch = json!({"d1": {"threshold": 80}});
    let (status, body) =
        json_request(port, "PATCH", "/api/v1/settings/app", Some(patch.clone())).await;
    assert_eq!(status, 200, "{body}");
    let app = get(port, "/api/v1/settings/app").await;
    assert_eq!(app["load_error"], Value::Null);
    let list = get(port, "/api/v1/equipment").await;
    assert_eq!(list["equipment"][0]["detection"], patch);
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-PRO-002 "Delete an equipment profile that nothing uses": the current
/// profile and a profile with a session stay. An unused profile goes.
#[tokio::test]
async fn fr_pro_002_only_an_unused_equipment_profile_is_deleted_over_rest() {
    let folder = folder("equipment-delete");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;
    let default = get(port, "/api/v1/equipment").await["current_id"].clone();
    let mut ids = Vec::new();
    for name in ["Used", "Unused"] {
        let (status, row) = json_request(
            port,
            "POST",
            "/api/v1/equipment",
            Some(json!({ "name": name })),
        )
        .await;
        assert_eq!(status, 201, "{row}");
        ids.push(row["id"].clone());
    }
    let path = |id: &Value| format!("/api/v1/equipment/{}", id.as_str().expect("id"));
    let select = |id: Value| {
        json_request(
            port,
            "PUT",
            "/api/v1/equipment/current",
            Some(json!({ "id": id })),
        )
    };
    assert_eq!(select(ids[0].clone()).await.0, 200);
    let (status, error) = json_request(port, "DELETE", &path(&ids[0]), None).await;
    assert_eq!(status, 409, "the current profile stays: {error}");
    for request in [
        (
            "/api/v1/session",
            json!({"target_id": "issf_10m_air_pistol", "input_mode": "simulator"}),
        ),
        ("/api/v1/session/action", json!({"name": "session.end"})),
    ] {
        let (status, body) = json_request(port, "POST", request.0, Some(request.1)).await;
        assert_eq!(status, 200, "{body}");
    }
    assert_eq!(select(default).await.0, 200);
    let (status, error) = json_request(port, "DELETE", &path(&ids[0]), None).await;
    assert_eq!(status, 409, "{error}");
    assert_eq!(error["error"]["code"], "conflict");
    assert_eq!(error["error"]["details"]["sessions"], 1, "{error}");

    let (status, body) = json_request(port, "DELETE", &path(&ids[1]), None).await;
    assert_eq!(status, 204, "{body}");
    let (status, _) = json_request(port, "DELETE", &path(&ids[1]), None).await;
    assert_eq!(status, 404);
    assert_eq!(select(ids[1].clone()).await.0, 404);
    let list = get(port, "/api/v1/equipment").await;
    assert_eq!(list["equipment"].as_array().map(Vec::len), Some(2));
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}
