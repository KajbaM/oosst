//! FR-REP-008, A5: delete a saved session from History. The session actor
//! still holds the ended session, so the delete must survive the next save
//! of the actor. The station refuses to delete the running session, and
//! the undo window comes from `session.discard_undo_s`.

mod common;

use common::{json_request, start};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::Message;

async fn action(port: u16, name: &str) -> u16 {
    json_request(
        port,
        "POST",
        "/api/v1/session/action",
        Some(json!({"name": name})),
    )
    .await
    .0
}

/// Creates and starts a simulator session. Returns its id.
async fn started(port: u16, title: &str) -> String {
    let (status, created) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(
            json!({"title": title, "target_id": "issf_10m_air_pistol", "input_mode": "simulator"}),
        ),
    )
    .await;
    assert_eq!(status, 200, "{created}");
    let _ = action(port, "session.start").await;
    created["session_id"].as_str().expect("id").to_owned()
}

/// The ids in the History list.
async fn listed(port: u16) -> Vec<String> {
    json_request(port, "GET", "/api/v1/history/sessions", None)
        .await
        .1
        .as_array()
        .expect("sessions")
        .iter()
        .map(|session| session["id"].as_str().expect("id").to_owned())
        .collect()
}

#[tokio::test]
async fn fr_rep_008_history_delete_of_the_held_session_survives_the_actor_save() {
    let folder = std::env::temp_dir().join(format!("oosst-delete-{}", uuid::Uuid::now_v7()));
    let station = start(&folder, &[]).await;
    let port = station.port;
    let id = started(port, "Delete me").await;
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        let snapshot = json_request(port, "GET", "/api/v1/session", None).await.1;
        if snapshot["shots"]
            .as_array()
            .is_some_and(|shots| !shots.is_empty())
        {
            break;
        }
        assert!(Instant::now() < deadline, "the simulator fired no shots");
        let _ = action(port, "sim.shot").await;
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    // The running session is protected.
    let path = format!("/api/v1/history/sessions/{id}");
    let (status, body) = json_request(port, "DELETE", &path, None).await;
    assert_eq!(status, 409, "{body}");
    assert!(listed(port).await.contains(&id));

    assert_eq!(action(port, "session.end").await, 200);
    let shots = json_request(port, "GET", &path, None).await.1["snapshot"]["shots"]
        .as_array()
        .expect("shots")
        .len();
    let (status, deleted) = json_request(port, "DELETE", &path, None).await;
    assert_eq!(status, 200, "{deleted}");
    assert_eq!(deleted["undo_ms"], 10_000);
    assert!(!listed(port).await.contains(&id));
    // The actor no longer holds the session.
    let live = json_request(port, "GET", "/api/v1/session", None).await.1;
    assert_ne!(live["session_id"], Value::String(id.clone()));
    // Periodic saves of the actor run in the meantime.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(
        !listed(port).await.contains(&id),
        "the actor save restored it"
    );

    let (status, restored) =
        json_request(port, "POST", &format!("{path}/restore"), Some(json!({}))).await;
    assert_eq!(status, 200, "{restored}");
    assert_eq!(restored["status"], "ended");
    assert!(listed(port).await.contains(&id));
    let detail = json_request(port, "GET", &path, None).await.1;
    assert_eq!(
        detail["snapshot"]["shots"].as_array().map(Vec::len),
        Some(shots)
    );

    // A short undo window: the session is gone after it.
    let (status, _) = json_request(
        port,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"session": {"discard_undo_s": 1}})),
    )
    .await;
    assert_eq!(status, 200);
    let (status, deleted) = json_request(port, "DELETE", &path, None).await;
    assert_eq!(status, 200, "{deleted}");
    assert_eq!(deleted["undo_ms"], 1_000);
    let deadline = Instant::now() + Duration::from_secs(10);
    while json_request(port, "GET", &path, None).await.0 != 404 {
        assert!(Instant::now() < deadline, "the session was not deleted");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let (status, _) = json_request(port, "POST", &format!("{path}/restore"), Some(json!({}))).await;
    assert_eq!(status, 404);
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

/// Waits at most `limit` for the next `history.changed`; gives its revision.
async fn change<S>(socket: &mut S, limit: Duration) -> Option<u64>
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let until = tokio::time::Instant::now() + limit;
    while let Ok(Some(Ok(message))) = tokio::time::timeout_at(until, socket.next()).await {
        let Message::Text(text) = message else {
            continue;
        };
        let value: Value = serde_json::from_str(text.as_str()).expect("json");
        if value["type"] == "history.changed" {
            return value["data"]["revision"].as_u64();
        }
    }
    None
}

/// FR-HIST-001: each client gets `history.changed` after the commit of a
/// change of a stored session, and none for the saves of the live session.
#[tokio::test]
async fn fr_hist_001_each_client_gets_a_message_about_a_change() {
    let folder = std::env::temp_dir().join(format!("oosst-changed-{}", uuid::Uuid::now_v7()));
    let station = start(&folder, &[]).await;
    let port = station.port;
    let url = format!("ws://127.0.0.1:{port}/api/v1/ws");
    let (mut socket, _) = tokio_tungstenite::connect_async(url).await.expect("socket");
    let hello = json!({"type": "hello", "data": {"protocol": "oosst.v1",
        "client_id": "other", "client_name": "Other", "want": ["state"]}});
    socket
        .send(Message::text(hello.to_string()))
        .await
        .expect("hello");
    let id = started(port, "Shared").await;
    let none = change(&mut socket, Duration::from_secs(3)).await;
    assert_eq!(none, None, "only saves");
    assert_eq!(action(port, "session.end").await, 200);

    let path = format!("/api/v1/history/sessions/{id}");
    let (status, body) = json_request(port, "DELETE", &path, None).await;
    assert_eq!(status, 200, "{body}");
    let first = change(&mut socket, Duration::from_secs(10)).await;
    let restore = format!("{path}/restore");
    let (status, body) = json_request(port, "POST", &restore, Some(json!({}))).await;
    assert_eq!(status, 200, "{body}");
    let second = change(&mut socket, Duration::from_secs(10)).await;
    assert!(
        first.is_some() && second > first,
        "{first:?} and {second:?}"
    );
    // A refused change sends nothing.
    let (status, _) = json_request(port, "POST", &restore, Some(json!({}))).await;
    assert_eq!(status, 404);
    assert_eq!(change(&mut socket, Duration::from_secs(1)).await, None);
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}
