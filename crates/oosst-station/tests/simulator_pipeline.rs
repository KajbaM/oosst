//! Simulator devices through the real pipeline (FR-CAP-011, FR-SIM-001,
//! FR-SIM-002, NFR-ACC-001; docs/19 §3.3, §4).
//!
//! The test starts the station binary with `--simulate` and a scenario
//! file. The simulated camera delivers raw GREY frames and the simulated
//! microphone delivers raw PCM, so the shots go through frame decode, the
//! detection cascade, the tracker, the calibration transform, the audio
//! DSP and onset, the gates, the shot decision and the session actor. The
//! test then compares every recorded shot with the scenario ground truth:
//!
//! - shot time within ±0.5 ms (docs/19 §3.3; NFR-ACC-001 asks p95 ≤ 3 ms);
//! - shot position within ±0.05 nominal mm (docs/19 §3.3, synthetic);
//! - one recorded shot per planned shot, and no other shot.
//!
//! A second part injects a camera disconnect (FR-SIM-003) and checks that
//! the pipeline stops and starts again by itself (docs/14 §10).

mod common;

use common::{json_request, start};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const AP: &str = include_str!("../../../data/targets/issf_10m_air_pistol.json");

/// True when the score changes inside ±0.05 mm of the true distance from
/// the centre (docs/19 §3.3).
fn truth_near_boundary(truth: &Value) -> bool {
    let target = oosst_core::Target::load(AP).expect("target");
    let (x, y) = (
        truth["x_mm"].as_f64().unwrap_or(0.0),
        truth["y_mm"].as_f64().unwrap_or(0.0),
    );
    let r = libm::hypot(x, y);
    let score_at = |radius: f64| {
        let (ux, uy) = if r > 0.0 { (x / r, y / r) } else { (1.0, 0.0) };
        oosst_core::score_shot(
            &target,
            ux * radius,
            uy * radius,
            target.default_projectile_diameter_mm,
        )
        .map(|score| score.score_tenths)
        .ok()
    };
    score_at((r - 0.05).max(0.0)) != score_at(r + 0.05)
}

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/accuracy_ap10.json"
);

async fn get(port: u16, path: &str) -> Value {
    let (status, body) = json_request(port, "GET", path, None).await;
    assert_eq!(status, 200, "GET {path}: {body}");
    body
}

async fn wait_for(what: &str, timeout: Duration, mut check: impl AsyncFnMut() -> bool) {
    let deadline = Instant::now() + timeout;
    while !check().await {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test]
async fn fr_cap_011_simulated_devices_give_ground_truth_shots_through_the_pipeline() {
    let folder = std::env::temp_dir().join(format!("oosst-sim-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;

    let info = get(port, "/api/v1/info").await;
    assert_eq!(info["devices"], "simulated");
    // NFR-PORT-001: the UI names the simulator as the camera back end.
    assert_eq!(info["platform"]["os"], std::env::consts::OS);
    assert_eq!(info["platform"]["camera_backend"], "simulator");
    let cameras = get(port, "/api/v1/devices/cameras").await;
    assert_eq!(cameras.as_array().map(Vec::len), Some(1));
    assert_eq!(cameras[0]["id"], "oosst-sim-camera");
    let inputs = get(port, "/api/v1/devices/audio").await;
    assert_eq!(inputs[0]["id"], "oosst-sim-microphone");
    let audio = get(port, "/api/v1/audio").await;
    assert_eq!(
        audio["running"], true,
        "the simulated microphone starts with the station"
    );
    assert_eq!(audio["config"]["device_id"], "oosst-sim-microphone");

    let (status, session) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(
            json!({"title": "Simulator accuracy", "target_id": "issf_10m_air_pistol",
                    "input_mode": "camera"}),
        ),
    )
    .await;
    assert_eq!(status, 200, "camera session: {session}");

    let truth = get(port, "/api/v1/simulator/truth").await;
    let origin = truth["session_origin_us"]
        .as_i64()
        .expect("session clock runs");
    for (window, answer) in [
        ("from_ms=0&to_ms=1000&step_ms=10", 200),
        (
            "from_ms=-2147483648&to_ms=2147483647&step_ms=2147483647",
            200,
        ),
        ("from_ms=9223372036854775807&step_ms=1", 400),
        ("to_ms=-9223372036854775808&step_ms=1", 400),
        ("step_ms=9223372036854775807", 400),
    ] {
        let path = format!("/api/v1/simulator/truth?{window}");
        let (status, document) = json_request(port, "GET", &path, None).await;
        assert_eq!(status, answer, "{window}: {}", document["error"]);
    }
    let planned: Vec<&Value> = truth["shots"]
        .as_array()
        .expect("shots")
        .iter()
        .filter(|shot| shot["t_us"].as_i64().unwrap_or(0) > origin + 500_000)
        .collect();
    assert!(
        planned.len() >= 3,
        "{} planned shots after the start",
        planned.len()
    );
    let last_us = planned
        .last()
        .and_then(|shot| shot["t_us"].as_i64())
        .unwrap_or(0);
    wait_for(
        "the last planned shot",
        Duration::from_secs(60),
        async || {
            get(port, "/api/v1/simulator").await["now_us"]
                .as_i64()
                .unwrap_or(0)
                > last_us + 1_500_000
        },
    )
    .await;

    let session = get(port, "/api/v1/session").await;
    let shots = session["shots"].as_array().expect("shots").clone();
    // The decision of each sound, for a failure message (docs/09 §5.3).
    let decisions: Vec<Value> = session["sound_events"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|event| {
            serde_json::json!([
                event["t_us"],
                event["accepted"],
                event["reason"],
                event["message"]
            ])
        })
        .collect();
    let planned_us: Vec<&Value> = planned.iter().map(|shot| &shot["t_us"]).collect();
    assert_eq!(
        shots.len(),
        planned.len(),
        "one shot per planned shot; planned at {planned_us:?}; decisions {decisions:?}; {}",
        common::camera_context(port).await
    );
    let (mut worst_dt, mut worst_mm) = (0_i64, 0.0_f64);
    for (shot, truth) in shots.iter().zip(&planned) {
        let dt = shot["t_us"].as_i64().unwrap_or(i64::MAX)
            - (truth["t_us"].as_i64().unwrap_or(0) - origin);
        let dx = shot["x_mm"].as_f64().unwrap_or(f64::NAN) - truth["x_mm"].as_f64().unwrap_or(0.0);
        let dy = shot["y_mm"].as_f64().unwrap_or(f64::NAN) - truth["y_mm"].as_f64().unwrap_or(0.0);
        let distance = libm::hypot(dx, dy);
        worst_dt = worst_dt.max(dt.abs());
        worst_mm = worst_mm.max(distance);
        let tenths = |value: &Value| value["score_tenths"].as_i64().unwrap_or(-100);
        // docs/19 §3.3: the decimal score is exact when no 0.1 boundary is
        // within the position tolerance (0.05 mm) of the true position.
        let near_boundary = truth_near_boundary(truth);
        assert!(
            tenths(shot) == tenths(truth)
                || (near_boundary && (tenths(shot) - tenths(truth)).abs() <= 1),
            "score {} vs truth {} (near a boundary: {near_boundary})",
            tenths(shot),
            tenths(truth)
        );
    }
    println!("simulator accuracy: worst shot time error {worst_dt} us, worst position error {worst_mm:.4} mm");
    assert!(worst_dt <= 500, "shot time error {worst_dt} us > 0.5 ms");
    assert!(
        worst_mm <= 0.05,
        "shot position error {worst_mm} mm > 0.05 mm"
    );

    // FR-TRK-001: every processed frame reaches the session actor, valid or
    // rejected, and the input loop keeps up with the frame rate.
    let diagnostics = get(port, "/api/v1/diagnostics").await;
    let performance = &diagnostics["camera"]["performance"];
    let processed = performance["processed"].as_u64().unwrap_or(0);
    let forwarded = diagnostics["session"]["camera_samples"]
        .as_u64()
        .unwrap_or(0);
    assert_eq!(performance["forward_overruns"], 0, "{performance}");
    assert!(
        forwarded + 50 >= processed && forwarded <= processed,
        "{forwarded} samples forwarded of {processed} processed frames"
    );

    // Fault injection: the camera disconnects for 1.5 s and comes back.
    let (status, injected) = json_request(
        port,
        "POST",
        "/api/v1/simulator/events",
        Some(json!({"type": "camera_disconnect", "t_s": 0.1, "duration_s": 1.5})),
    )
    .await;
    assert_eq!(status, 200, "{injected}");
    let running = async |port| -> bool {
        get(port, "/api/v1/diagnostics").await["camera"]["performance"]["running"] == true
    };
    wait_for("the camera loss", Duration::from_secs(5), async || {
        !running(port).await
    })
    .await;
    wait_for("the camera recovery", Duration::from_secs(10), async || {
        running(port).await
    })
    .await;
    let simulator = get(port, "/api/v1/simulator").await;
    assert!(simulator["camera"]["disconnects"].as_u64().unwrap_or(0) >= 1);
    assert_eq!(get(port, "/api/v1/session").await["status"], "running");
    let _ = std::fs::remove_dir_all(&folder);
}
