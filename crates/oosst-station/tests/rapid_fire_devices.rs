//! A rapid-fire series through the simulated devices (FR-TRK-006,
//! FR-SHOT-016, docs/08 §7, docs/09 §7).
//!
//! The simulated camera delivers raw frames and the simulated microphone
//! delivers raw PCM. The gun stays on the target for the complete series,
//! and each shot has a muzzle flip. The test checks that the station
//! records each shot of the window, at the correct time and position.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// Time of the first shot after the camera start, s (docs/19 §4.5).
const FIRST_SHOT_S: f64 = 3.0;
/// Time between two shots: five shots in less than 4 s. Each shot is at
/// another place between two frames of 10 ms.
const SPLIT_S: f64 = 0.703;
const SHOTS: usize = 5;
/// Muzzle flip in the 10 ms after each shot, mm.
const FLIP_MM: f64 = 40.0;

/// The gun aims at (6, -4) mm. Each shot moves the aim up by `FLIP_MM`.
fn scenario(fire_mode: &str) -> Value {
    let shots: Vec<Value> = (0..SHOTS)
        .map(|index| {
            json!({"t_s": FIRST_SHOT_S + SPLIT_S * index as f64,
                   "jolt_mm": [FLIP_MM / 5.0, FLIP_MM], "jolt_delay_ms": 1.0})
        })
        .collect();
    json!({
        "name": "Rapid fire: five shots, the gun stays on the target",
        "seed": 21, "duration_s": 60, "fps": 100, "format": "GREY",
        "resolution": [640, 480],
        "target_id": "issf_10m_air_pistol", "px_per_mm": 1.7,
        "exposure_us": 1500,
        "shots": {"count": SHOTS, "fire_mode": fire_mode},
        "audio": {"rate": 48000, "click_db": -12, "noise_db": -60, "av_offset_ms": 0.0},
        "script": {"path": [{"t_s": 0, "x_mm": 6, "y_mm": -4}], "shots": shots}
    })
}

/// One series window of 8 s that opens 1 s after the start.
fn preset() -> Value {
    json!({
        "schema": "oosst.preset.v1", "id": "rapid_devices", "name": "Rapid devices",
        "discipline": "*", "scoring_totals": "discipline_default", "start": "auto",
        "pause_stops_timer": true, "auto_end": false,
        "phases": [{
            "kind": "timed_series", "label": "Series", "shot_kind": "match",
            "duration_s": null, "max_shots": null, "series_size": SHOTS,
            "accept_shots": true,
            "windows": {"type": "series", "count": 1, "shots": SHOTS, "ready_s": 0,
                        "attention_delay_s": 1, "open_s": 8, "between_s": 30},
            "end_when": ["shots"], "out_of_window_policy": "flag", "signals": [],
            "target_id": null
        }]
    })
}

async fn get(port: u16, path: &str) -> Value {
    let (status, body) = json_request(port, "GET", path, None).await;
    assert_eq!(status, 200, "GET {path}: {body}");
    body
}

async fn wait_for_scenario_time(port: u16, t_s: f64) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while get(port, "/api/v1/simulator").await["now_us"]
        .as_i64()
        .unwrap_or(0)
        < (t_s * 1e6) as i64
    {
        assert!(
            Instant::now() < deadline,
            "the scenario did not reach {t_s} s"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn fr_trk_006_fr_shot_016_devices_record_each_live_shot_of_a_rapid_fire_series() {
    record_series("standard", "air").await;
}

/// A dry shot has no recoil: its position does not use the correction.
#[tokio::test]
async fn fr_trk_006_fr_shot_016_a_dry_series_keeps_the_next_frame() {
    record_series("standard", "dry").await;
}

/// The refractory time of this preset is 800 ms, longer than the time
/// between two shots.
#[tokio::test]
async fn fr_trk_006_a_rapid_fire_series_with_the_cartridge_preset() {
    record_series("live_cartridge", "air").await;
}

/// Records one series with the sound preset `sound` and the recoil
/// correction, and compares each shot with the ground truth.
async fn record_series(sound: &str, fire_mode: &str) {
    let name = format!("oosst-rapid-{sound}-{fire_mode}-{}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let file = folder.join("rapid.json");
    std::fs::write(&file, scenario(fire_mode).to_string()).expect("scenario file");
    let station = start(&folder, &["--simulate", file.to_str().expect("path")]).await;
    let port = station.port;

    let choice = Some(json!({"preset": sound}));
    let (status, answer) = json_request(port, "PUT", "/api/v1/audio/preset", choice).await;
    assert_eq!(status, 200, "{answer}");
    let kind = if fire_mode == "dry" { "dry" } else { "live" };
    let changes = Some(json!({"trace": {"recoil_correction": true},
                              "shot": {"untaught_fire_kind": kind}}));
    let (status, answer) = json_request(port, "PATCH", "/api/v1/settings/app", changes).await;
    assert_eq!(status, 200, "{answer}");
    let (status, preset) = json_request(port, "POST", "/api/v1/presets", Some(preset())).await;
    assert_eq!(status, 201, "{preset}");
    let (status, session) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(
            json!({"title": "Rapid fire", "target_id": "issf_10m_air_pistol",
                    "input_mode": "camera", "preset": preset["id"]}),
        ),
    )
    .await;
    assert_eq!(status, 200, "camera session: {session}");

    let truth = get(port, "/api/v1/simulator/truth").await;
    let origin = truth["session_origin_us"]
        .as_i64()
        .expect("session clock runs");
    let planned: Vec<i64> = truth["shots"]
        .as_array()
        .expect("planned shots")
        .iter()
        .filter_map(|shot| shot["t_us"].as_i64())
        .collect();
    assert_eq!(planned.len(), SHOTS);
    wait_for_scenario_time(port, planned[SHOTS - 1] as f64 / 1e6 + 2.0).await;

    // A loaded host can need more than these 2 s for the last decision. The
    // shot must come, and its time and position have the same limits.
    let deadline = Instant::now() + Duration::from_secs(20);
    let session = loop {
        let session = get(port, "/api/v1/session").await;
        let count = session["shots"].as_array().map_or(0, Vec::len);
        if count >= SHOTS || Instant::now() > deadline {
            break session;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    let shots = session["shots"].as_array().expect("shots");
    let sounds = &session["sound_events"];
    assert_eq!(shots.len(), SHOTS, "sounds {sounds}");
    let mut distances = Vec::new();
    for (index, (shot, planned_us)) in shots.iter().zip(&planned).enumerate() {
        let error_us = shot["t_us"].as_i64().unwrap_or(i64::MAX) - (planned_us - origin);
        assert!(error_us.abs() <= 500, "shot {index}: {error_us} us");
        assert_eq!(shot["fire_mode"], fire_mode, "shot {index}: {shot}");
        let weight = shot["interp"]["weight"].as_f64().expect("weight");
        if fire_mode == "dry" {
            assert!(weight < 1.0, "shot {index}: {shot}");
            continue;
        }
        // FR-SHOT-016: the flip does not move the position. A frame just
        // after the shot shows a movement below the limit of 1 mm, which
        // is not recoil.
        let distance = libm::hypot(
            shot["x_mm"].as_f64().unwrap_or(f64::NAN) - 6.0,
            shot["y_mm"].as_f64().unwrap_or(f64::NAN) + 4.0,
        );
        assert!(distance <= 1.0, "shot {index}: {distance:.3} mm");
        distances.push(distance);
    }
    distances.sort_by(f64::total_cmp);
    if let Some(median) = distances.get(SHOTS / 2) {
        assert!(*median <= 0.2, "{distances:.3?} mm");
    }
    let _ = std::fs::remove_dir_all(&folder);
}
