//! FR-SES-011: change the kind of a shot after the fact, with an audit
//! entry (docs/12 §4). During a session, `shot.set_kind` goes to the
//! session engine. For a stored session, `POST /api/v1/sessions/{id}/set-kind`
//! changes the shot, the numbers and the summary in one transaction
//! (docs/17 §4.4). When the session actor still holds the ended session,
//! the actor makes the change (A5).

mod common;

use common::{json_request, start};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

async fn action(port: u16, name: &str, args: Value) -> (u16, Value) {
    json_request(
        port,
        "POST",
        "/api/v1/session/action",
        Some(json!({"name": name, "args": args})),
    )
    .await
}

async fn set_kind(port: u16, id: &str, body: Value) -> (u16, Value) {
    json_request(
        port,
        "POST",
        &format!("/api/v1/sessions/{id}/set-kind"),
        Some(body),
    )
    .await
}

/// Creates a free training session without sighters and records `count`
/// simulator shots.
/// Returns the session id.
async fn session_with_shots(port: u16, title: &str, count: usize) -> String {
    // The tests change the kind of practice shots.
    let (status, body) = json_request(
        port,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"session": {"start_with_sighters": false}})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let (status, created) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(json!({"title": title, "target_id": "issf_10m_air_pistol",
            "input_mode": "simulator"})),
    )
    .await;
    assert_eq!(status, 200, "{created}");
    let id = created["session_id"].as_str().expect("id").to_owned();
    let _ = action(port, "session.start", Value::Null).await;
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let snapshot = json_request(port, "GET", "/api/v1/session", None).await.1;
        let valid = snapshot["shots"].as_array().map_or(0, |shots| {
            shots.iter().filter(|s| s["status"] == "valid").count()
        });
        if valid >= count {
            break;
        }
        assert!(Instant::now() < deadline, "the simulator fired no shots");
        let _ = action(port, "sim.shot", Value::Null).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    id
}

/// (record number, kind, display number) of each shot.
fn kinds(snapshot: &Value) -> Vec<(u64, String, Option<u64>)> {
    snapshot["shots"]
        .as_array()
        .expect("shots")
        .iter()
        .map(|shot| {
            (
                shot["number"].as_u64().expect("number"),
                shot["kind"].as_str().expect("kind").to_owned(),
                shot["display_number"].as_u64(),
            )
        })
        .collect()
}

/// The audit actions of the stored `audit_entry` rows.
async fn stored_audit(port: u16, id: &str) -> Vec<String> {
    let (status, rows) =
        json_request(port, "GET", &format!("/api/v1/sessions/{id}/audit"), None).await;
    assert_eq!(status, 200, "{rows}");
    rows.as_array()
        .expect("rows")
        .iter()
        .map(|row| row["action"].as_str().expect("action").to_owned())
        .collect()
}

async fn stored(port: u16, id: &str) -> Value {
    let (status, detail) =
        json_request(port, "GET", &format!("/api/v1/history/sessions/{id}"), None).await;
    assert_eq!(status, 200, "{detail}");
    detail["snapshot"].clone()
}

fn kind_shots(snapshot: &Value, kind: &str) -> u64 {
    snapshot["summary"]["by_kind"][kind]["shots"]
        .as_u64()
        .unwrap_or(0)
}

#[tokio::test]
async fn fr_ses_011_set_kind_renumbers_and_audits() {
    let folder = std::env::temp_dir().join(format!("oosst-kind-{}", uuid::Uuid::now_v7()));
    let station = start(&folder, &[]).await;
    let port = station.port;
    let id = session_with_shots(port, "Kind change", 3).await;
    let live = json_request(port, "GET", "/api/v1/session", None).await.1;
    let first = live["shots"][0].clone();

    // During the session: `shot.set_kind` renumbers the shots of each kind.
    let (status, body) = action(
        port,
        "shot.set_kind",
        json!({"shot_id": first["id"], "kind": "match"}),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let live = json_request(port, "GET", "/api/v1/session", None).await.1;
    let numbers = kinds(&live);
    assert_eq!(numbers[0], (1, "match".to_owned(), Some(1)), "{numbers:?}");
    assert_eq!(
        numbers[1],
        (2, "practice".to_owned(), Some(1)),
        "{numbers:?}"
    );
    assert_eq!(
        numbers[2],
        (3, "practice".to_owned(), Some(2)),
        "{numbers:?}"
    );
    assert!(
        live["audit"]
            .as_array()
            .expect("audit")
            .iter()
            .any(|entry| entry["action"] == "change_kind" && entry["shot_id"] == first["id"]),
        "{}",
        live["audit"]
    );

    // After the end, the actor still holds the session: the route goes to
    // the session engine, and the stored session gets the same values.
    let (status, body) = action(port, "session.end", Value::Null).await;
    assert_eq!(status, 200, "{body}");
    let (status, result) = set_kind(port, &id, json!({"shot_number": 2, "kind": "sighter"})).await;
    assert_eq!(status, 200, "{result}");
    assert_eq!(result["session_id"], id.as_str(), "{result}");
    assert_eq!(result["shot_number"], 2, "{result}");
    assert_eq!(result["kind"], "sighter", "{result}");
    let live = json_request(port, "GET", "/api/v1/session", None).await.1;
    let numbers = kinds(&live);
    assert_eq!(
        numbers[1],
        (2, "sighter".to_owned(), Some(1)),
        "{numbers:?}"
    );
    assert_eq!(
        numbers[2],
        (3, "practice".to_owned(), Some(1)),
        "{numbers:?}"
    );
    let saved = stored(port, &id).await;
    assert_eq!(
        kinds(&saved),
        numbers,
        "the stored numbers differ from Live"
    );
    assert_eq!(
        saved["summary"], live["summary"],
        "the stored totals differ"
    );
    for kind in ["match", "sighter"] {
        assert_eq!(kind_shots(&saved, kind), 1, "{}", saved["summary"]);
    }
    let audit = stored_audit(port, &id).await;
    assert_eq!(
        audit
            .iter()
            .filter(|action| *action == "change_kind")
            .count(),
        2,
        "{audit:?}"
    );
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

#[tokio::test]
async fn fr_ses_011_set_kind_of_a_stored_session() {
    let folder = std::env::temp_dir().join(format!("oosst-kind-{}", uuid::Uuid::now_v7()));
    let station = start(&folder, &[]).await;
    let port = station.port;
    let first = session_with_shots(port, "Stored kind change", 2).await;
    let (status, body) = action(port, "session.end", Value::Null).await;
    assert_eq!(status, 200, "{body}");
    let before = stored(port, &first).await;
    let practice = kind_shots(&before, "practice");
    assert!(practice >= 2, "{}", before["summary"]);

    // A second session: the actor no longer holds the first one, so the
    // history writer changes it.
    let second = session_with_shots(port, "Active session", 1).await;
    let (status, result) = set_kind(port, &first, json!({"shot_number": 1, "kind": "match"})).await;
    assert_eq!(status, 200, "{result}");
    assert_eq!(result["kind"], "match", "{result}");
    let saved = stored(port, &first).await;
    let numbers = kinds(&saved);
    assert_eq!(numbers[0], (1, "match".to_owned(), Some(1)), "{numbers:?}");
    assert_eq!(
        numbers[1],
        (2, "practice".to_owned(), Some(1)),
        "{numbers:?}"
    );
    assert_eq!(kind_shots(&saved, "match"), 1, "{}", saved["summary"]);
    assert_eq!(
        kind_shots(&saved, "practice"),
        practice - 1,
        "{}",
        saved["summary"]
    );
    assert!(
        saved["audit"]
            .as_array()
            .expect("audit")
            .iter()
            .any(|entry| entry["action"] == "change_kind"),
        "{}",
        saved["audit"]
    );
    assert_eq!(stored_audit(port, &first).await, vec!["change_kind"]);
    // The shot rows have the new kind and number.
    let (status, rows) = json_request(
        port,
        "GET",
        &format!("/api/v1/sessions/{first}/shots"),
        None,
    )
    .await;
    assert_eq!(status, 200, "{rows}");
    let row = rows
        .as_array()
        .expect("rows")
        .iter()
        .find(|row| row["number"] == 1)
        .expect("shot row");
    assert_eq!(
        (&row["kind"], &row["display_number"]),
        (&json!("match"), &json!(1))
    );

    // Errors: as the other stored-session routes.
    let (status, body) = set_kind(
        port,
        "no-such-session",
        json!({"shot_number": 1, "kind": "match"}),
    )
    .await;
    assert_eq!(status, 404, "{body}");
    let (status, body) = set_kind(port, &first, json!({"shot_number": 99, "kind": "match"})).await;
    assert_eq!(status, 404, "{body}");
    let (status, body) = set_kind(port, &second, json!({"shot_number": 1, "kind": "match"})).await;
    assert_eq!(status, 409, "{body}");
    let (status, body) = set_kind(port, &first, json!({"shot_number": 1, "kind": "bogus"})).await;
    assert_eq!(status, 400, "{body}");
    let (status, body) = set_kind(
        port,
        &first,
        json!({"shot_number": 1, "kind": "match", "extra": true}),
    )
    .await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(stored_audit(port, &first).await, vec!["change_kind"]);
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}
