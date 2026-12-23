//! NFR-LAT-004 and NFR-LAT-005 (docs/05) with the simulated devices and two
//! WebSocket clients on the loopback interface:
//! - the time from the true shot time to `shot.created` at each client is
//!   at most 100 ms (G7 is off for the dry fire mode);
//! - the time from a pause or resume command to the new state at every
//!   client is at most 150 ms.
//!
//! NFR-LAT-001: a camera sample does not wait for the input tick.

mod common;

use common::{json_request, start};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/accuracy_ap10.json"
);

/// Every message of one client with its arrival instant.
async fn client(port: u16, name: &str) -> mpsc::UnboundedReceiver<(Instant, Value)> {
    let url = format!("ws://127.0.0.1:{port}/api/v1/ws");
    let (mut socket, _) = tokio_tungstenite::connect_async(url)
        .await
        .expect("websocket");
    let hello = json!({"type": "hello", "data": {"protocol": "oosst.v1", "client_id": name,
        "client_name": name, "want": ["shot", "state"], "aim_encoding": "json",
        "spike_delay": false}});
    socket
        .send(Message::text(hello.to_string()))
        .await
        .expect("hello");
    let (sender, receiver) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Some(Ok(message)) = socket.next().await {
            let at = Instant::now();
            if let Message::Text(text) = message {
                if let Ok(value) = serde_json::from_str::<Value>(text.as_str()) {
                    if sender.send((at, value)).is_err() {
                        return;
                    }
                }
            }
        }
    });
    receiver
}

/// The first message of `kind` that `accept` takes, within 10 s.
async fn next_of(
    receiver: &mut mpsc::UnboundedReceiver<(Instant, Value)>,
    kind: &str,
    accept: impl Fn(&Value) -> bool,
) -> Option<(Instant, Value)> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let next = tokio::time::timeout_at(deadline, receiver.recv())
            .await
            .ok()?
            .expect("client open");
        if next.1["type"] == kind && accept(&next.1) {
            return Some(next);
        }
    }
}

/// [`next_of`] for a message that must come.
async fn wait_for(
    receiver: &mut mpsc::UnboundedReceiver<(Instant, Value)>,
    kind: &str,
    accept: impl Fn(&Value) -> bool,
) -> (Instant, Value) {
    next_of(receiver, kind, accept)
        .await
        .unwrap_or_else(|| panic!("no {kind} message"))
}

async fn action(port: u16, name: &str) {
    let (status, body) = json_request(
        port,
        "POST",
        "/api/v1/session/action",
        Some(json!({"name": name})),
    )
    .await;
    assert_eq!(status, 200, "{name}: {body}");
}

#[tokio::test]
async fn nfr_lat_004_nfr_lat_005_shot_and_command_latency_at_two_clients() {
    let folder = std::env::temp_dir().join(format!("oosst-latency-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;
    let mut clients = vec![client(port, "lat-a").await, client(port, "lat-b").await];
    let body =
        json!({"title": "Latency", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");

    // The scenario clock against the local clock: the request time and the
    // simulator time of its answer (the round trip on loopback is about
    // 1 ms).
    let sent = Instant::now();
    let (_, status) = json_request(port, "GET", "/api/v1/simulator", None).await;
    let received = Instant::now();
    let now_us = status["now_us"].as_i64().expect("simulator time");
    let local_at = sent + (received - sent) / 2;
    let (_, truth) = json_request(port, "GET", "/api/v1/simulator/truth", None).await;
    let origin_us = truth["session_origin_us"].as_i64().expect("session origin");
    let instant_of = |scenario_us: i64| -> Instant {
        let offset = scenario_us - now_us;
        if offset >= 0 {
            local_at + Duration::from_micros(offset as u64)
        } else {
            local_at - Duration::from_micros(offset.unsigned_abs())
        }
    };

    // NFR-LAT-004: the first shot at both clients.
    let mut worst = Duration::ZERO;
    for receiver in &mut clients {
        let Some((at, message)) = next_of(receiver, "shot.created", |_| true).await else {
            // The reason of a missed shot: the decision, or no sound at all.
            let (_, session) = json_request(port, "GET", "/api/v1/session", None).await;
            panic!(
                "no shot.created message: now {}, first true shot {}, shots {}, sound events {}, \
                 rejections {}, episodes {}, aiming state {}",
                session["now_us"],
                truth["shots"][0],
                session["shots"],
                session["sound_events"],
                session["rejections"],
                session["episodes"],
                session["aiming_state"],
            );
        };
        let t_shot = message["data"]["t_us"].as_i64().expect("shot time");
        let latency = at.saturating_duration_since(instant_of(t_shot + origin_us));
        worst = worst.max(latency);
    }
    println!("shot latency {worst:?}");
    if worst > Duration::from_millis(100) {
        // `shot.created` comes after the commit of the shot, so a slow disk
        // is a part of the latency. The two values show how large it is.
        let (_, doc) = json_request(port, "GET", "/api/v1/diagnostics", None).await;
        panic!(
            "t_shot to shot.created {worst:?}; History writes {}, waits of the actor {}, \
             stages of the aim latency {}",
            doc["history"]["write_us"],
            doc["session"]["history_wait_us"],
            doc["session"]["aim_latency_stages_ms"],
        );
    }

    // NFR-LAT-005: pause and resume reach both clients within 150 ms.
    for (name, wanted) in [("session.pause", "paused"), ("session.resume", "running")] {
        let sent = Instant::now();
        action(port, name).await;
        for receiver in &mut clients {
            let (at, _) = wait_for(receiver, "state", |message| {
                message["data"]["status"] == wanted
            })
            .await;
            let latency = at.saturating_duration_since(sent);
            println!("{name} latency {latency:?}");
            assert!(latency <= Duration::from_millis(150), "{name}: {latency:?}");
        }
    }
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// NFR-LAT-001: the vision thread wakes the input loop, so a sample does not
/// wait for the 5 ms tick. At 97 fps the phase between the frames and the
/// tick takes each value, so with a poll the median wait is about 2.5 ms.
#[tokio::test]
async fn nfr_lat_001_camera_samples_do_not_wait_for_the_input_tick() {
    let folder = std::env::temp_dir().join(format!("oosst-aim-wake-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let text = std::fs::read_to_string(SCENARIO).expect("scenario");
    let mut value: Value = serde_json::from_str(&text).expect("json");
    value["fps"] = json!(97);
    let scenario = folder.join("aim_wake.json");
    std::fs::write(&scenario, value.to_string()).expect("write scenario");
    let station = start(&folder, &["--simulate", &scenario.to_string_lossy()]).await;
    let port = station.port;
    let body =
        json!({"title": "Aim wake", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");

    // The smallest median of the 5 s windows: a short load of the test
    // computer must not decide the result.
    let mut best = f64::INFINITY;
    for _ in 0..10 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let (_, doc) = json_request(port, "GET", "/api/v1/diagnostics", None).await;
        let stage = &doc["session"]["aim_latency_stages_ms"]["vision_to_actor"];
        if let Some(p50) = stage["p50"].as_f64() {
            best = best.min(p50);
        }
    }
    println!("vision to actor p50 {best} ms");
    assert!(best <= 1.0, "vision to actor p50 {best} ms");
    drop(station);
}
