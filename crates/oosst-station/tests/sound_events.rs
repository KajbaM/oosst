//! E2E-14 in the station (FR-SHOT-010, docs/19 §2, docs/09 §5.3).
//!
//! The test starts the station binary with `--simulate` and a scenario
//! of own dry-fire shots. After three accepted shots it injects a quieter
//! neighbour shot in the hold of the next shot cycle, and handling noise
//! while the gun points away from the target (FR-SIM-003). The simulated
//! microphone gives both sounds as PCM, so they go through the audio DSP,
//! the onset detector and the gates G1–G7 (docs/21 Q-SIM-4).
//!
//! Only the own shots become shots. The neighbour shot and the handling
//! noise are stored sound events with decision `rejected` and their
//! docs/09 §5.3 reason codes. Each stored event of an audio decision
//! keeps the 500 Hz envelope of 250 ms before to 250 ms after its onset.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/e2e_neighbour_handling.json"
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

async fn now_us(port: u16) -> i64 {
    get(port, "/api/v1/simulator").await["now_us"]
        .as_i64()
        .unwrap_or(0)
}

/// Injects one event `at_us` (scenario time) and returns its time.
async fn inject(port: u16, mut event: Value, at_us: i64) -> i64 {
    let delay_us = at_us - now_us(port).await;
    assert!(
        delay_us > 200_000,
        "the event time is too near: {delay_us} us"
    );
    event["t_s"] = json!(delay_us as f64 / 1e6);
    let (status, injected) =
        json_request(port, "POST", "/api/v1/simulator/events", Some(event)).await;
    assert_eq!(status, 200, "{injected}");
    (injected["event"]["t_s"].as_f64().expect("event time") * 1e6) as i64
}

/// The stored sound event with the onset nearest to `onset_us` (session
/// time), within 20 ms.
fn event_at(events: &[Value], onset_us: i64) -> &Value {
    events
        .iter()
        .filter(|event| {
            (event["t_onset_us"].as_i64().unwrap_or(i64::MIN) - onset_us).abs() < 20_000
        })
        .min_by_key(|event| (event["t_onset_us"].as_i64().unwrap_or(0) - onset_us).abs())
        .unwrap_or_else(|| panic!("no sound event at {onset_us} us: {events:?}"))
}

#[tokio::test]
async fn e2e_14_simulator_neighbour_and_handling_are_rejected_with_reasons() {
    let folder = std::env::temp_dir().join(format!("oosst-e2e14-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;
    let (status, session) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(
            json!({"title": "E2E-14", "target_id": "issf_10m_air_pistol", "input_mode": "camera"}),
        ),
    )
    .await;
    assert_eq!(status, 200, "camera session: {session}");
    let id = session["session_id"]
        .as_str()
        .expect("session id")
        .to_owned();
    let truth = get(port, "/api/v1/simulator/truth").await;
    let origin = truth["session_origin_us"].as_i64().expect("session clock");
    let planned: Vec<i64> = truth["shots"]
        .as_array()
        .expect("shots")
        .iter()
        .filter_map(|shot| shot["t_us"].as_i64())
        .filter(|t_us| *t_us > origin + 500_000)
        .collect();

    // G5 needs three accepted shots in the session.
    wait_for("three own shots", Duration::from_secs(60), async || {
        get(port, "/api/v1/session").await["shots"]
            .as_array()
            .map_or(0, Vec::len)
            >= 3
    })
    .await;
    let now = now_us(port).await;
    let next = *planned
        .iter()
        .find(|t_us| **t_us > now + 1_500_000)
        .expect("a later planned shot");
    // The hold is at least 1.6 s long: 0.9 s before the shot the aim is
    // on the target, so only G5 can reject the quieter neighbour shot.
    let neighbour = inject(
        port,
        json!({"type": "neighbour_shot", "db": -26}),
        next - 900_000,
    )
    .await;
    // 2 s after the shot the gun points away from the target (the
    // follow-through is 1 s, the off-target time 2.5 s to 3 s).
    let handling = inject(
        port,
        json!({"type": "handling_noise", "db": -20}),
        next + 2_000_000,
    )
    .await;
    let last = *planned
        .iter()
        .find(|t_us| **t_us > handling + 1_000_000)
        .expect("a planned shot after the handling noise");
    wait_for(
        "the shot after the handling noise",
        Duration::from_secs(60),
        async || now_us(port).await > last + 1_500_000,
    )
    .await;
    assert_eq!(
        json_request(
            port,
            "POST",
            "/api/v1/session/action",
            Some(json!({"name": "session.end"}))
        )
        .await
        .0,
        200
    );

    // Only own shots became shots: one shot per planned shot.
    let session = get(port, "/api/v1/session").await;
    let shots = session["shots"].as_array().expect("shots");
    let own = planned.iter().filter(|t_us| **t_us <= last).count();
    assert_eq!(shots.len(), own, "one shot per own shot: {shots:?}");
    for (shot, truth) in shots.iter().zip(&planned) {
        let dt = shot["t_us"].as_i64().unwrap_or(i64::MAX) - (truth - origin);
        assert!(dt.abs() <= 500, "shot time error {dt} us");
    }

    let events = get(port, &format!("/api/v1/sessions/{id}/sound-events")).await;
    let events = events.as_array().expect("stored sound events");
    let neighbour = event_at(events, neighbour - origin);
    assert_eq!(
        (neighbour["decision"].as_str(), neighbour["reason"].as_str()),
        (Some("rejected"), Some("relative_level")),
        "{neighbour}"
    );
    let handling = event_at(events, handling - origin);
    assert_eq!(handling["decision"], "rejected", "{handling}");
    assert_eq!(handling["reason"], "rise", "{handling}");
    let accepted: Vec<&Value> = events
        .iter()
        .filter(|event| event["decision"] == "accepted")
        .collect();
    assert_eq!(accepted.len(), own, "{events:?}");

    // FR-SHOT-010: each stored audio decision keeps its envelope. The peak
    // of an own click is at the onset, in the middle of the window.
    for event in events {
        let envelope = &event["features"]["envelope"];
        assert_eq!(envelope["rate_hz"], 500, "{event}");
        assert_eq!(
            envelope["t0_us"].as_i64(),
            event["t_onset_us"].as_i64().map(|t| t - 250_000)
        );
        let values = envelope["values"].as_array().expect("values");
        assert_eq!(values.len(), 250, "{event}");
        if event["decision"] == "accepted" {
            let peak = values
                .iter()
                .enumerate()
                .max_by_key(|(_, value)| value.as_u64().unwrap_or(0))
                .map(|(index, _)| index);
            assert!(
                peak.is_some_and(|index| (124..=131).contains(&index)),
                "peak at {peak:?}"
            );
        }
    }
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
