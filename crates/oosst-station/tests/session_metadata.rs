//! FR-SES-008: session title, notes, tags and conditions at `session.new`
//! and through `PATCH /api/v1/sessions/{id}` (docs/17 §4.4). The session
//! actor changes the session that it holds (A5). The history writer
//! changes the other stored sessions.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};

async fn create(port: u16, body: Value) -> (u16, Value) {
    json_request(port, "POST", "/api/v1/session", Some(body)).await
}

async fn end(port: u16) {
    let (status, body) = json_request(
        port,
        "POST",
        "/api/v1/session/action",
        Some(json!({"name": "session.end"})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
}

async fn patch(port: u16, id: &str, body: Value) -> (u16, Value) {
    json_request(port, "PATCH", &format!("/api/v1/sessions/{id}"), Some(body)).await
}

async fn row(port: u16, id: &str) -> Value {
    let (status, body) = json_request(port, "GET", &format!("/api/v1/sessions/{id}"), None).await;
    assert_eq!(status, 200, "{body}");
    body
}

/// The ids that `GET /api/v1/sessions?q=` finds.
async fn found(port: u16, q: &str) -> Vec<String> {
    let body = json_request(port, "GET", &format!("/api/v1/sessions?q={q}"), None)
        .await
        .1;
    body["sessions"]
        .as_array()
        .expect("sessions")
        .iter()
        .map(|session| session["id"].as_str().expect("id").to_owned())
        .collect()
}

#[tokio::test]
async fn fr_ses_008_patch_stored_session_metadata() {
    let folder = std::env::temp_dir().join(format!("oosst-meta-{}", uuid::Uuid::now_v7()));
    let station = start(&folder, &[]).await;
    let port = station.port;

    // The New session fields go to the session row.
    let (status, refused) = create(
        port,
        json!({"title": "Bad", "input_mode": "simulator", "tags": ["x".repeat(41)]}),
    )
    .await;
    assert_eq!(status, 400, "{refused}");
    assert_eq!(refused["error"]["code"], "invalid_args", "{refused}");
    assert_eq!(refused["error"]["details"]["field"], "tags", "{refused}");
    let (status, created) = create(
        port,
        json!({"title": "Morning", "input_mode": "simulator", "notes": "Calm",
            "tags": ["club"], "conditions": {"location": "Range 2"}}),
    )
    .await;
    assert_eq!(status, 200, "{created}");
    let first = created["session_id"].as_str().expect("id").to_owned();
    let stored = row(port, &first).await;
    assert_eq!(
        (&stored["title"], &stored["notes"]),
        (&json!("Morning"), &json!("Calm"))
    );
    assert_eq!(stored["tags"], json!(["club"]), "{stored}");
    assert_eq!(
        stored["conditions"],
        json!({"location": "Range 2"}),
        "{stored}"
    );

    // The actor holds the ended session: the change goes through it, and
    // its next save keeps the change.
    end(port).await;
    let (status, changed) = patch(
        port,
        &first,
        json!({"title": "Morning match", "conditions": {"temperature": "18 C"}}),
    )
    .await;
    assert_eq!(status, 200, "{changed}");
    let live = json_request(port, "GET", "/api/v1/session", None).await.1;
    assert_eq!(live["title"], "Morning match", "{live}");
    let stored = row(port, &first).await;
    assert_eq!(stored["title"], "Morning match", "{stored}");
    assert_eq!(stored["notes"], "Calm", "a missing field keeps its value");
    assert_eq!(stored["conditions"], json!({"temperature": "18 C"}));

    // A second session: the actor no longer holds the first one, so the
    // history writer changes it.
    let (status, second) =
        create(port, json!({"title": "Evening", "input_mode": "simulator"})).await;
    assert_eq!(status, 200, "{second}");
    let (status, changed) = patch(
        port,
        &first,
        json!({"tags": ["club", "wind"], "notes": "Gusts"}),
    )
    .await;
    assert_eq!(status, 200, "{changed}");
    assert_eq!(changed["tags"], json!(["club", "wind"]), "{changed}");
    let stored = row(port, &first).await;
    assert_eq!(stored["title"], "Morning match", "{stored}");
    assert_eq!(stored["notes"], "Gusts", "{stored}");
    assert_eq!(stored["tags"], json!(["club", "wind"]), "{stored}");
    // History shows the values and finds the session by a tag.
    let history = json_request(
        port,
        "GET",
        &format!("/api/v1/history/sessions/{first}"),
        None,
    )
    .await
    .1;
    assert_eq!(
        history["snapshot"]["tags"],
        json!(["club", "wind"]),
        "{history}"
    );
    assert_eq!(history["snapshot"]["notes"], "Gusts", "{history}");
    let list = json_request(port, "GET", "/api/v1/history/sessions", None)
        .await
        .1;
    let listed = list
        .as_array()
        .expect("list")
        .iter()
        .find(|session| session["id"] == first.as_str())
        .expect("listed")
        .clone();
    assert_eq!(listed["tags"], json!(["club", "wind"]), "{listed}");
    assert_eq!(found(port, "wind").await, std::slice::from_ref(&first));

    // Validation: 400 `invalid_args` with `details.field`.
    for (body, field) in [
        (json!({"tags": [""]}), "tags"),
        (json!({"tags": ["x".repeat(41)]}), "tags"),
        (json!({"notes": "n".repeat(2001)}), "notes"),
        (json!({"title": ""}), "title"),
    ] {
        let (status, refused) = patch(port, &first, body).await;
        assert_eq!(status, 400, "{refused}");
        assert_eq!(refused["error"]["code"], "invalid_args", "{refused}");
        assert_eq!(refused["error"]["details"]["field"], field, "{refused}");
    }
    assert_eq!(row(port, &first).await["notes"], "Gusts");
    let (status, refused) = patch(port, &first, json!({"mood": "good"})).await;
    assert_eq!(status, 400, "{refused}");
    let (status, missing) = patch(port, "no-such-session", json!({"notes": "x"})).await;
    assert_eq!(status, 404, "{missing}");
    assert_eq!(missing["error"]["code"], "not_found", "{missing}");
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}
