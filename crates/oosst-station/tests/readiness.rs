//! The readiness checklist route (FR-PRO-003, FR-CAL-016; docs/13 §3):
//! camera, microphone, calibration and disk items with `ok`, `warn` or
//! `fail`.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};

const TARGET: &str = "issf_10m_air_pistol";
const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);

fn folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-ready-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    folder
}

async fn readiness(port: u16, target: &str) -> Value {
    let (status, body) = json_request(
        port,
        "GET",
        &format!("/api/v1/readiness?target_id={target}"),
        None,
    )
    .await;
    assert_eq!(status, 200, "{body}");
    body
}

#[tokio::test]
async fn fr_cal_016_fr_pro_003_calibration_and_disk_items() {
    let folder = folder("calibration");
    // A locked calibration of the camera for the air pistol target becomes
    // an `import` version at the start (FR-CAL-015).
    let settings = json!({
        "selected_device_id": "oosst-test-camera",
        "calibrations": {
            format!("oosst-test-camera|{TARGET}"): {
                "target_id": TARGET, "px_per_nominal_mm": 2.5,
                "image_width": 640, "image_height": 480,
                "zero_x_mm": 0.0, "zero_y_mm": 0.0
            }
        }
    });
    std::fs::write(
        folder.join("station-settings.json"),
        serde_json::to_vec(&settings).expect("settings"),
    )
    .expect("settings file");
    let station = start(&folder, &[]).await;
    let port = station.port;

    let (status, body) = json_request(port, "GET", "/api/v1/readiness", None).await;
    assert_eq!(status, 400, "target_id is required: {body}");

    // A fresh locked calibration: no warning.
    let ready = readiness(port, TARGET).await;
    assert_eq!(ready["calibration"]["status"], "ok", "{ready}");
    assert_eq!(ready["calibration"]["warnings"], json!([]));
    assert_eq!(ready["calibration"]["age_days"], 0);
    assert_eq!(ready["calibration"]["max_age_days"], 14);

    // Another target of the same camera: the target changed.
    let other = readiness(port, "issf_10m_air_rifle").await;
    assert_eq!(other["calibration"]["status"], "fail", "{other}");
    assert_eq!(
        other["calibration"]["warnings"],
        json!([{"kind": "target_changed"}])
    );

    // Disk: the free space of the library folder against storage.min_free_mb.
    let disk = &ready["disk"];
    let free = disk["free_bytes"]
        .as_u64()
        .expect("free bytes on Linux and Windows");
    assert!(free > 0, "{disk}");
    // The pages of deleted sessions are a part of it (NFR-REL-014).
    let reusable = disk["reusable_bytes"].as_u64().expect("reusable bytes");
    assert!(reusable <= free, "{disk}");
    assert_eq!(disk["min_free_bytes"], 1024 * 1024 * 1024_u64);
    let expected = if free < 1024 * 1024 * 1024 {
        "fail"
    } else {
        "ok"
    };
    assert_eq!(disk["status"], expected, "{disk}");
    // A limit above the free space makes the item fail. The free space
    // changes between two readings (other processes write and delete
    // files), so the limit is 1 GiB above the first reading.
    let limit_mb = free / (1024 * 1024) + 1024;
    if limit_mb <= 1_000_000 {
        let (status, body) = json_request(
            port,
            "PATCH",
            "/api/v1/settings/app",
            Some(json!({"storage": {"min_free_mb": limit_mb}})),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        let low = readiness(port, TARGET).await;
        assert_eq!(low["disk"]["status"], "fail", "{low}");
    }
}

#[tokio::test]
async fn fr_pro_003_simulated_devices_are_ready_with_the_calibration_of_the_scenario() {
    let folder = folder("devices");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    // The simulated microphone connects within the start time (NFR-PERF-006).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let ready = loop {
        let ready = readiness(station.port, TARGET).await;
        if ready["microphone"]["status"] == "ok" || std::time::Instant::now() > deadline {
            break ready;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    };
    assert_eq!(ready["camera"]["status"], "ok", "{ready}");
    assert_eq!(ready["camera"]["rate_high"], false, "{ready}");
    assert_eq!(ready["camera"]["device_id"], "oosst-sim-camera");
    assert_eq!(ready["microphone"]["status"], "ok", "{ready}");
    assert_eq!(ready["microphone"]["device_id"], "oosst-sim-microphone");
    assert_eq!(ready["calibration"]["status"], "ok", "{ready}");
    assert_eq!(ready["calibration"]["warnings"], json!([]));
    assert_eq!(ready["calibration"]["simulated"], true);

    // The scenario has no scale for another target.
    let other = readiness(station.port, "issf_10m_air_rifle").await;
    assert_eq!(other["calibration"]["status"], "fail", "{other}");
    assert_eq!(
        other["calibration"]["warnings"],
        json!([{"kind": "missing"}])
    );
}

/// A scenario without a calibration (`camera.calibrated` = false) is a new
/// camera for the user, so the checklist tells the next step.
#[tokio::test]
async fn fr_pro_003_a_simulated_camera_without_a_calibration_is_not_ready() {
    let folder = folder("uncalibrated");
    let text = std::fs::read_to_string(SCENARIO).expect("scenario");
    let mut scenario: Value = serde_json::from_str(&text).expect("scenario JSON");
    scenario["camera"]["calibrated"] = json!(false);
    let path = folder.join("scenario.json");
    std::fs::write(&path, scenario.to_string()).expect("scenario file");
    let station = start(&folder, &["--simulate", path.to_str().expect("UTF-8 path")]).await;
    let ready = readiness(station.port, TARGET).await;
    assert_eq!(ready["calibration"]["status"], "fail", "{ready}");
    assert_eq!(
        ready["calibration"]["warnings"],
        json!([{"kind": "missing"}])
    );
}

/// NFR-USA-005 "A camera that is not connected": no session runs, so no
/// capture finds the loss. The checklist must not say that the camera is
/// ready.
#[tokio::test]
async fn nfr_usa_005_an_unplugged_camera_is_not_ready_before_a_session() {
    let folder = folder("unplugged");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;
    let camera_status = async |wanted: &str| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let camera = readiness(port, TARGET).await["camera"].clone();
            if camera["status"] == wanted || std::time::Instant::now() > deadline {
                break camera;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    };
    let ready = camera_status("ok").await;
    assert_eq!(ready["status"], "ok", "{ready}");
    let (status, body) = json_request(
        port,
        "POST",
        "/api/v1/simulator/events",
        Some(json!({"type": "camera_disconnect", "t_s": 0.0, "duration_s": 8.0})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let unplugged = camera_status("fail").await;
    assert_eq!(unplugged["status"], "fail", "{unplugged}");
    assert_eq!(unplugged["present"], false, "{unplugged}");
    assert_eq!(unplugged["link"], "idle", "no capture ran: {unplugged}");
}
