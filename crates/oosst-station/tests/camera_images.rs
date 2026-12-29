//! FR-DATA-011: the owner records camera images in the running station and
//! downloads one `tar` file. `replay` plays the unpacked file.
//! FR-DATA-012: `check-images` finds the target in it.

mod common;

use common::{http, json_request, start};
use serde_json::{json, Value};
use std::process::Command;
use std::time::{Duration, Instant};

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);
const IMAGES: &str = "/api/v1/diagnostics/camera-images";

async fn performance(port: u16) -> Value {
    let (_, doc) = json_request(port, "GET", "/api/v1/diagnostics", None).await;
    doc["camera"]["performance"].clone()
}

#[tokio::test]
async fn fr_data_011_the_owner_records_camera_images_and_replay_plays_them() {
    let folder = std::env::temp_dir().join(format!("oosst-images-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    // The images of a former run: the station deletes them at its start.
    let kept = folder.join("camera-images");
    std::fs::create_dir_all(&kept).expect("temporary folder");
    std::fs::write(kept.join("oosst-camera-images.tar"), "old").expect("old file");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;
    assert!(!kept.exists(), "the station deletes the old images");

    // Without a running camera there is nothing to record.
    let (status, body) = json_request(port, "POST", IMAGES, None).await;
    assert_eq!(status, 409, "{body}");
    let (_, idle) = json_request(port, "GET", IMAGES, None).await;
    assert_eq!(idle, json!({"state": "none", "duration_s": 10}));
    let (status, _) = json_request(port, "GET", &format!("{IMAGES}/file"), None).await;
    assert_eq!(status, 404);

    let session = json!({"title": "Images", "target_id": "issf_10m_air_pistol",
                         "input_mode": "camera"});
    let (status, body) = json_request(port, "POST", "/api/v1/session", Some(session)).await;
    assert_eq!(status, 200, "{body}");
    let deadline = Instant::now() + Duration::from_secs(20);
    while performance(port).await["running"] != true {
        assert!(Instant::now() < deadline, "the camera does not start");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let (status, started) = json_request(port, "POST", IMAGES, None).await;
    assert_eq!((status, &started["state"]), (202, &json!("recording")));
    // One recording at a time.
    let (status, _) = json_request(port, "POST", IMAGES, None).await;
    assert_eq!(status, 409);
    let (status, _) = json_request(port, "DELETE", IMAGES, None).await;
    assert_eq!(status, 409);
    let mut ready = started;
    let deadline = Instant::now() + Duration::from_secs(40);
    while ready["state"] == "recording" {
        assert!(Instant::now() < deadline, "the recording does not end");
        tokio::time::sleep(Duration::from_millis(200)).await;
        ready = json_request(port, "GET", IMAGES, None).await.1;
    }
    assert_eq!(ready["state"], "ready", "{ready}");
    assert_eq!(ready["dropped_frames"], 0, "{ready}");
    assert_eq!(ready["size_limit"], false, "{ready}");
    let frames = ready["frames"].as_u64().unwrap_or(0);
    assert!(
        frames >= 500,
        "about 1000 frames in 10 s at 100 fps: {ready}"
    );
    // The recording does not disturb the pipeline (A4).
    let camera = performance(port).await;
    assert_eq!(camera["running"], true, "{camera}");

    let (status, tar) = http(port, "GET", &format!("{IMAGES}/file"), None)
        .await
        .expect("download");
    assert_eq!(status, 200);
    assert_eq!(Some(tar.len() as u64), ready["file_bytes"].as_u64());
    // The `tar` program of the system reads the file.
    let dataset = folder.join("dataset");
    std::fs::create_dir_all(&dataset).expect("dataset folder");
    std::fs::write(folder.join("images.tar"), &tar).expect("tar file");
    let unpacked = Command::new("tar")
        .args(["-xf", "../images.tar"])
        .current_dir(&dataset)
        .status()
        .expect("tar runs");
    assert!(unpacked.success(), "{unpacked}");
    let read = |name: &str| -> Value {
        let text = std::fs::read_to_string(dataset.join(name)).expect("file");
        serde_json::from_str(&text).expect("json")
    };
    let manifest = read("manifest.json");
    assert_eq!(manifest["frames"].as_u64(), Some(frames), "{manifest}");
    assert_eq!(manifest["target_id"], "issf_10m_air_pistol");
    assert_eq!(manifest["complete"], true, "{manifest}");
    let bundle = read("diagnostics.json");
    assert_eq!(bundle["schema"], "oosst.diagnostics_bundle.v1");

    let (status, _) = http(port, "DELETE", IMAGES, None).await.expect("delete");
    assert_eq!(status, 204);
    assert!(!kept.exists(), "the station deletes the images");
    drop(station);

    let home = folder.join("replay");
    std::fs::create_dir_all(&home).expect("replay folder");
    let output = Command::new(env!("CARGO_BIN_EXE_oosst-station"))
        .arg("replay")
        .arg(&dataset)
        .arg("--emit")
        .arg(home.join("out.json"))
        .env("OOSST_HISTORY_PATH", home.join("oosst.db"))
        .env("OOSST_SETTINGS_PATH", home.join("station-settings.json"))
        .env("OOSST_APP_SETTINGS_PATH", home.join("app-settings.json"))
        .env("OOSST_NO_TRAY", "1")
        .output()
        .expect("replay runs");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{text}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    // FR-DATA-012: the check finds the target in the recorded images.
    let report = folder.join("report");
    let output = Command::new(env!("CARGO_BIN_EXE_oosst-station"))
        .arg("check-images")
        .arg(&dataset)
        .arg("--out")
        .arg(&report)
        .output()
        .expect("check-images runs");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{text}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let table = std::fs::read_to_string(report.join("frames.csv")).expect("table");
    let rows: Vec<Vec<&str>> = table
        .lines()
        .skip(1)
        .map(|line| line.split(',').collect())
        .collect();
    assert_eq!(rows.len() as u64, frames, "one row for each frame");
    let found = rows.iter().filter(|row| row[2] == "1").count();
    let line = format!("Target found in {found} of {frames} frames");
    assert!(found > 100 && text.contains(&line), "{text}");
    let _ = std::fs::remove_dir_all(&folder);
}
