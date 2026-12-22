//! Camera and microphone disconnect and recovery with the simulated
//! devices (FR-CAP-008, FR-CAP-007, NFR-REL-003, docs/14 §10).
//!
//! The test starts the station with `--simulate`, starts a camera session
//! and injects a camera disconnect and then a microphone disconnect
//! (FR-SIM-003). For each device it checks that:
//! - the station detects the loss within 1 s of the last data;
//! - the diagnostics show the loss and its reason;
//! - the station opens the device again by itself after the fault;
//! - the stored camera control values are applied again after the reopen.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/e2e_disconnect.json"
);
const CAMERA: &str = "oosst-sim-camera";
/// `Brightness` of the simulated camera.
const BRIGHTNESS: u32 = 0x0098_0900;

async fn get(port: u16, path: &str) -> Value {
    let (status, body) = json_request(port, "GET", path, None).await;
    assert_eq!(status, 200, "GET {path}: {body}");
    body
}

/// Polls the diagnostics until `check` is true; returns the document and
/// the wait.
async fn wait_for(
    port: u16,
    what: &str,
    timeout: Duration,
    check: impl Fn(&Value) -> bool,
) -> (Value, Duration) {
    let started = Instant::now();
    loop {
        let doc = get(port, "/api/v1/diagnostics").await;
        if check(&doc) {
            return (doc, started.elapsed());
        }
        assert!(
            started.elapsed() < timeout,
            "timed out waiting for {what}: {doc}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn brightness(controls: &Value) -> Value {
    controls
        .as_array()
        .and_then(|list| {
            list.iter()
                .find(|control| control["id"].as_str() == Some(&BRIGHTNESS.to_string()))
        })
        .map(|control| control["current"].clone())
        .unwrap_or(Value::Null)
}

#[tokio::test]
async fn nfr_rel_003_camera_and_microphone_disconnects_are_detected_and_recovered() {
    let folder = std::env::temp_dir().join(format!("oosst-recovery-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;

    let path = format!("/api/v1/devices/cameras/{CAMERA}/controls/{BRIGHTNESS}");
    let (status, read_back) = json_request(port, "PUT", &path, Some(json!({"value": 200}))).await;
    assert_eq!((status, read_back), (200, json!(200)));
    let (status, session) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(
            json!({"title": "Recovery", "target_id": "issf_10m_air_pistol",
                    "input_mode": "camera"}),
        ),
    )
    .await;
    assert_eq!(status, 200, "camera session: {session}");
    wait_for(port, "both devices", Duration::from_secs(15), |doc| {
        doc["camera"]["link"]["status"] == "connected"
            && doc["audio"]["link"]["status"] == "connected"
    })
    .await;

    // Camera: detect, show, reopen, re-apply the controls.
    let (status, body) = json_request(
        port,
        "POST",
        "/api/v1/simulator/events",
        Some(json!({"type": "camera_disconnect", "t_s": 0.0, "duration_s": 3.0})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let (doc, waited) = wait_for(port, "camera loss", Duration::from_secs(5), |doc| {
        doc["camera"]["link"]["status"] == "lost"
    })
    .await;
    let link = &doc["camera"]["link"];
    let detection_ms = link["last_detection_ms"].as_u64().expect("detection time");
    assert!(
        detection_ms <= 1000,
        "camera loss detected after {detection_ms} ms"
    );
    assert!(
        waited < Duration::from_millis(1500),
        "seen after {waited:?}"
    );
    assert!(
        link["last_error"]
            .as_str()
            .is_some_and(|error| error.contains("disconnected")),
        "{link}"
    );
    wait_for(port, "camera absent", Duration::from_secs(2), |doc| {
        doc["camera"]["link"]["present"] == false
    })
    .await;
    // FR-CAP-008 "Retry each second": the time between two open attempts.
    let attempts = std::cell::RefCell::new(Vec::<(u64, Instant)>::new());
    let (doc, _) = wait_for(port, "camera recovery", Duration::from_secs(10), |doc| {
        let link = &doc["camera"]["link"];
        let retries = link["retries"].as_u64().unwrap_or(0);
        let mut attempts = attempts.borrow_mut();
        if link["status"] == "lost" && attempts.last().is_none_or(|(last, _)| *last != retries) {
            attempts.push((retries, Instant::now()));
        }
        link["status"] == "connected"
    })
    .await;
    // The first entry is the state at the start of the poll, not an attempt.
    let attempts = attempts.into_inner();
    let periods: Vec<_> = attempts
        .windows(2)
        .skip(1)
        .map(|pair| (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1))
        .collect();
    assert!(!periods.is_empty(), "{attempts:?}");
    for (count, period) in periods {
        assert_eq!(count, 1, "{attempts:?}");
        assert!(
            period > Duration::from_millis(850) && period < Duration::from_millis(2_000),
            "{attempts:?}"
        );
    }
    let link = &doc["camera"]["link"];
    assert_eq!(link["recoveries"], 1);
    assert_eq!(link["present"], true);
    assert!(link["retries"].as_u64().is_some());
    let controls = get(port, &format!("/api/v1/devices/cameras/{CAMERA}/controls")).await;
    assert_eq!(
        brightness(&controls),
        json!(200),
        "the stored value is applied again after the reopen (FR-CAP-007)"
    );
    let simulator = get(port, "/api/v1/simulator").await;
    assert!(simulator["camera"]["disconnects"].as_u64().unwrap_or(0) >= 1);

    // Microphone: detect, show, reopen.
    let (status, body) = json_request(
        port,
        "POST",
        "/api/v1/simulator/events",
        Some(json!({"type": "microphone_disconnect", "t_s": 0.0, "duration_s": 3.0})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let (doc, waited) = wait_for(port, "microphone loss", Duration::from_secs(5), |doc| {
        doc["audio"]["link"]["status"] == "lost"
    })
    .await;
    let link = &doc["audio"]["link"];
    let detection_ms = link["last_detection_ms"].as_u64().expect("detection time");
    assert!(
        detection_ms <= 1000,
        "microphone loss detected after {detection_ms} ms"
    );
    assert!(
        waited < Duration::from_millis(1500),
        "seen after {waited:?}"
    );
    assert_eq!(doc["audio"]["running"], false);
    assert!(
        doc["audio"]["error"]
            .as_str()
            .is_some_and(|error| error.starts_with("Microphone lost")),
        "{}",
        doc["audio"]
    );
    let (doc, _) = wait_for(
        port,
        "microphone recovery",
        Duration::from_secs(10),
        |doc| doc["audio"]["link"]["status"] == "connected" && doc["audio"]["running"] == true,
    )
    .await;
    let link = &doc["audio"]["link"];
    assert_eq!(link["recoveries"], 1);
    assert_eq!(link["retries"], 0, "a recovery ends the retries");
    assert!(
        link["last_error"]
            .as_str()
            .is_some_and(|error| error.contains("disconnected")),
        "{link}"
    );
    assert_eq!(doc["audio"]["input"]["id"], "oosst-sim-microphone");
    let simulator = get(port, "/api/v1/simulator").await;
    assert_eq!(simulator["microphone"]["disconnects"], 1);
    assert_eq!(simulator["microphone"]["connected"], true);

    // A microphone that stops delivering audio without an error (a
    // stalled input) is lost after the watchdog time.
    let (status, body) = json_request(
        port,
        "POST",
        "/api/v1/simulator/events",
        Some(json!({"type": "audio_dropout", "t_s": 0.0, "duration_s": 2.0})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let (doc, _) = wait_for(port, "stalled microphone", Duration::from_secs(5), |doc| {
        doc["audio"]["link"]["status"] == "lost"
    })
    .await;
    let link = &doc["audio"]["link"];
    let detection_ms = link["last_detection_ms"].as_u64().expect("detection time");
    assert!(
        (500..=1000).contains(&detection_ms),
        "stall detected after {detection_ms} ms"
    );
    assert_eq!(link["last_error"], "Microphone lost: no audio for 500 ms");
    wait_for(
        port,
        "microphone recovery",
        Duration::from_secs(10),
        |doc| {
            doc["audio"]["link"]["status"] == "connected" && doc["audio"]["link"]["recoveries"] == 2
        },
    )
    .await;

    // The session ran through all faults.
    let session = get(port, "/api/v1/session").await;
    assert_eq!(session["status"], "running");
}

/// `camera.reapply_on_open` false (FR-CAP-007, FR-SET-001): after a reopen
/// the camera keeps the values of the device; the stored value stays stored.
#[tokio::test]
async fn fr_cap_007_reapply_on_open_false_keeps_the_device_values() {
    let folder = std::env::temp_dir().join(format!("oosst-no-reapply-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;
    let (status, body) = json_request(
        port,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"camera": {"reapply_on_open": false}})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let path = format!("/api/v1/devices/cameras/{CAMERA}/controls/{BRIGHTNESS}");
    let (status, read_back) = json_request(port, "PUT", &path, Some(json!({"value": 200}))).await;
    assert_eq!((status, read_back), (200, json!(200)));
    let (status, session) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(json!({"title": "No re-apply", "target_id": "issf_10m_air_pistol", "input_mode": "camera"})),
    )
    .await;
    assert_eq!(status, 200, "{session}");
    wait_for(port, "camera", Duration::from_secs(15), |doc| {
        doc["camera"]["link"]["status"] == "connected"
    })
    .await;
    let (status, body) = json_request(
        port,
        "POST",
        "/api/v1/simulator/events",
        Some(json!({"type": "camera_disconnect", "t_s": 0.0, "duration_s": 2.0})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    wait_for(port, "camera loss", Duration::from_secs(5), |doc| {
        doc["camera"]["link"]["status"] == "lost"
    })
    .await;
    wait_for(port, "camera recovery", Duration::from_secs(10), |doc| {
        doc["camera"]["link"]["status"] == "connected" && doc["camera"]["link"]["recoveries"] == 1
    })
    .await;
    let controls = get(port, &format!("/api/v1/devices/cameras/{CAMERA}/controls")).await;
    assert_ne!(
        brightness(&controls),
        json!(200),
        "the device lost its value and the station did not write it again"
    );
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
