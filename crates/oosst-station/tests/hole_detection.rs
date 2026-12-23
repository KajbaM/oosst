//! FR-CAL-013: live-fire hole detection with the simulated camera and
//! microphone. The simulated gun hits (6, −4) mm from the aim. The target
//! has a hole for each shot. The station compares the frames before and
//! after each live shot and moves the zero (docs/10 §6.6a).

mod common;

use common::{json_request, start};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TARGET: &str = "issf_10m_air_pistol";
const BASIC: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);
/// Hole − aim of the simulated gun, nominal mm.
const OFFSET: [f64; 2] = [6.0, -4.0];

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-hole-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    folder
}

/// Air shots with recoil and holes, about 6 s for each shot, at 50 fps:
/// a debug build is slow.
fn scenario(folder: &Path, count: u32) -> String {
    let mut scenario: Value =
        serde_json::from_str(&std::fs::read_to_string(BASIC).expect("scenario")).expect("json");
    scenario["fps"] = json!(50);
    scenario["duration_s"] = json!(120);
    let shooter = &mut scenario["shooter"];
    shooter["aim_time_s"] = json!([2.0, 2.5]);
    shooter["off_target_s"] = json!([2.0, 2.5]);
    shooter["approach_s"] = json!([0.6, 0.8]);
    shooter["follow_through_s"] = json!(1.5);
    scenario["shots"] = json!({"count": count, "fire_mode": "air", "recoil": true,
        "holes": true, "hole_offset_mm": OFFSET});
    let file = folder.join("holes.json");
    std::fs::write(&file, scenario.to_string()).expect("scenario file");
    file.to_string_lossy().into_owned()
}

async fn request(port: u16, method: &str, path: &str, body: Option<Value>) -> Value {
    let (status, body) = json_request(port, method, path, body).await;
    assert_eq!(status, 200, "{method} {path}: {body}");
    body
}

async fn session_when(port: u16, what: &str, accept: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(100);
    loop {
        let session = request(port, "GET", "/api/v1/session", None).await;
        if accept(&session) {
            return session;
        }
        assert!(
            Instant::now() < deadline,
            "timed out: {what}: {} shots, {}",
            session["shots"].as_array().map_or(0, Vec::len),
            session["hole_detection"]
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The current calibration version, or null.
async fn current_version(port: u16) -> Value {
    let path = format!("/api/v1/calibration-profiles/current?target_id={TARGET}");
    request(port, "GET", &path, None).await["version"].clone()
}

async fn start_session(folder: &Path, count: u32, settings: Value) -> common::Station {
    let scenario = scenario(folder, count);
    let station = start(folder, &["--simulate", &scenario]).await;
    let patch = json!({"calibration": {"hole_detection": settings}});
    request(station.port, "PATCH", "/api/v1/settings/app", Some(patch)).await;
    let body = json!({"title": "Holes", "target_id": TARGET, "input_mode": "camera"});
    request(station.port, "POST", "/api/v1/session", Some(body)).await;
    station
}

#[tokio::test]
async fn fr_cal_013_holes_of_live_shots_move_the_zero() {
    let folder = folder("on");
    let settings = json!({"enabled": true, "lambda": 1.0, "k": 2});
    let station = start_session(&folder, 8, settings).await;
    let port = station.port;
    let session = session_when(port, "a zero step", |session| {
        session["hole_detection"]["steps"].as_u64() >= Some(1)
    })
    .await;
    let view = &session["hole_detection"];
    println!("{view}");
    let number = |value: &Value| value.as_f64().expect("number");
    // The recorded shots do not move, and the change is in the audit list.
    let correction = &session["corrections"][0];
    assert_eq!(correction["scope"], "from_now", "{correction}");
    // The first step uses 2 holes with λ = 1: the zero is at the offset of
    // the gun. It is a calibration version.
    let version = current_version(port).await;
    assert_eq!(version["reason"], "hole", "{version}");
    for (axis, offset) in OFFSET.into_iter().enumerate() {
        let zero = number(&version["params"]["zero_mm"][axis]);
        assert!((zero - offset).abs() <= 0.7, "axis {axis} {zero}: {view}");
    }
    // A later shot is near its hole.
    let used = view["counts"]["used"].as_u64().expect("used holes");
    let later = session_when(port, "a hole after the step", |session| {
        session["hole_detection"]["counts"]["used"].as_u64() > Some(used)
    })
    .await;
    let last = &later["hole_detection"]["last"];
    println!("{}", later["hole_detection"]);
    let delta = [number(&last["delta_mm"][0]), number(&last["delta_mm"][1])];
    assert!(delta.iter().all(|axis| axis.abs() <= 0.8), "{last}");
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Hole detection is off by default: no result and no zero change.
#[tokio::test]
async fn fr_cal_013_hole_detection_is_off_by_default() {
    let folder = folder("off");
    let station = start_session(&folder, 3, json!({})).await;
    let version = current_version(station.port).await;
    session_when(station.port, "3 shots", |session| {
        session["shots"]
            .as_array()
            .is_some_and(|shots| shots.len() >= 3)
    })
    .await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let after = request(station.port, "GET", "/api/v1/session", None).await;
    assert!(after.get("hole_detection").is_none(), "{after}");
    assert_eq!(after["corrections"], json!([]), "{after}");
    assert_eq!(current_version(station.port).await, version);
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
