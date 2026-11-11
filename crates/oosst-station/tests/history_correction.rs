//! FR-CAL-011, FR-CAL-014, A5: a History correction of the ended session
//! that the session actor still holds reloads that session in the actor.
//! The next save of the actor (here: discard and undo the discard) keeps
//! the corrected positions, and the Live snapshot shows them.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

async fn action(port: u16, name: &str, args: Value) -> u16 {
    json_request(
        port,
        "POST",
        "/api/v1/session/action",
        Some(json!({"name": name, "args": args})),
    )
    .await
    .0
}

/// (number, x, y, score_tenths) of each valid shot.
fn positions(snapshot: &Value) -> Vec<(u64, f64, f64, u64)> {
    snapshot["shots"]
        .as_array()
        .expect("shots")
        .iter()
        .filter(|shot| shot["status"] == "valid")
        .map(|shot| {
            (
                shot["number"].as_u64().expect("number"),
                shot["x_mm"].as_f64().expect("x"),
                shot["y_mm"].as_f64().expect("y"),
                shot["score_tenths"].as_u64().expect("score"),
            )
        })
        .collect()
}

#[tokio::test]
async fn fr_cal_011_history_correction_of_the_held_session_survives_its_next_save() {
    let folder = std::env::temp_dir().join(format!("oosst-held-{}", uuid::Uuid::now_v7()));
    let station = start(&folder, &[]).await;
    let port = station.port;
    let (status, _) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(
            json!({"title": "Held session", "target_id": "issf_10m_air_pistol",
            "input_mode": "simulator"}),
        ),
    )
    .await;
    assert_eq!(status, 200);
    let _ = action(port, "session.start", Value::Null).await;
    // Two simulator shots.
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        let snapshot = json_request(port, "GET", "/api/v1/session", None).await.1;
        if positions(&snapshot).len() >= 2 {
            break;
        }
        assert!(Instant::now() < deadline, "the simulator fired no shots");
        let _ = action(port, "sim.shot", Value::Null).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    assert_eq!(action(port, "session.end", Value::Null).await, 200);
    let ended = json_request(port, "GET", "/api/v1/session", None).await.1;
    let id = ended["session_id"].as_str().expect("id").to_owned();
    let before = positions(&ended);
    let last = before.last().expect("shot").0;

    let (status, result) = json_request(
        port,
        "POST",
        &format!("/api/v1/sessions/{id}/correct-shot"),
        Some(json!({"shot_number": last, "x_mm": 0.0, "y_mm": 0.0, "scope": "session"})),
    )
    .await;
    assert_eq!(status, 200, "{result}");
    let (dx, dy) = (
        result["correction"]["dx_mm"].as_f64().expect("dx"),
        result["correction"]["dy_mm"].as_f64().expect("dy"),
    );
    let corrected: Vec<(u64, f64, f64)> = before
        .iter()
        .map(|(number, x, y, _)| (*number, x + dx, y + dy))
        .collect();
    let close = |snapshot: &Value| {
        let shots = positions(snapshot);
        shots.len() == corrected.len()
            && shots
                .iter()
                .zip(&corrected)
                .all(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() < 1e-9 && (a.2 - b.2).abs() < 1e-9)
    };
    // Periodic saves of the actor run in the meantime.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(
        action(port, "session.discard", json!({"confirm": true})).await,
        200
    );
    assert_eq!(action(port, "session.discard.undo", Value::Null).await, 200);
    tokio::time::sleep(Duration::from_millis(1500)).await;

    let live = json_request(port, "GET", "/api/v1/session", None).await.1;
    assert!(
        close(&live),
        "Live {:?} is not {corrected:?}",
        positions(&live)
    );
    let stored = json_request(port, "GET", &format!("/api/v1/history/sessions/{id}"), None)
        .await
        .1;
    assert!(
        close(&stored["snapshot"]),
        "stored {:?} is not {corrected:?}",
        positions(&stored["snapshot"])
    );
    assert_eq!(
        stored["snapshot"]["summary"], live["summary"],
        "the stored totals differ from Live"
    );
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}
