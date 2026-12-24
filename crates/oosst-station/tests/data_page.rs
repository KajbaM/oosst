//! Settings → Data over REST (FR-SET-009, docs/16 §8). The tests start the
//! station binary with a temporary library and a simulated camera.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const SHOTS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/cal_shots.json"
);

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    folder
}

async fn wait_until(what: &str, mut check: impl AsyncFnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(40);
    while !check().await {
        assert!(Instant::now() < deadline, "timed out: {what}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn data(port: u16) -> Value {
    let (status, body) = json_request(port, "GET", "/api/v1/data", None).await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn action(port: u16, name: &str) -> (u16, Value) {
    json_request(
        port,
        "POST",
        "/api/v1/session/action",
        Some(json!({"name": name})),
    )
    .await
}

#[tokio::test]
async fn fr_set_009_fr_data_006_nfr_rel_006_backup_delete_restore_and_open_session_refusal() {
    let folder = folder("data-page");
    let station = start(&folder, &["--simulate", SHOTS]).await;
    let port = station.port;
    // The daily backup runs at start.
    wait_until("daily backup", async || {
        data(port).await["backups"]
            .as_array()
            .is_some_and(|list| list.iter().any(|item| item["kind"] == "auto"))
    })
    .await;

    // A session with shots; while it is open, restore and delete answer 409.
    let body = json!({"title": "Data", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    wait_until("shots", async || {
        let (_, session) = json_request(port, "GET", "/api/v1/session", None).await;
        session["shots"].as_array().map_or(0, Vec::len) >= 1
    })
    .await;
    let (status, _) = json_request(
        port,
        "POST",
        "/api/v1/data/delete-sessions",
        Some(json!({"confirm": "DELETE"})),
    )
    .await;
    assert_eq!(status, 409);
    let (status, _) = action(port, "session.end").await;
    assert_eq!(status, 200);
    wait_until("stored session", async || data(port).await["sessions"] == 1).await;

    // Backup now, then delete all sessions with the typed confirmation.
    let (status, manual) = json_request(port, "POST", "/api/v1/data/backup", None).await;
    assert_eq!(status, 200, "{manual}");
    assert_eq!(manual["kind"], "manual");
    let (status, _) = json_request(
        port,
        "POST",
        "/api/v1/data/delete-sessions",
        Some(json!({"confirm": "yes"})),
    )
    .await;
    assert_eq!(status, 400);
    let (status, deleted) = json_request(
        port,
        "POST",
        "/api/v1/data/delete-sessions",
        Some(json!({"confirm": "DELETE"})),
    )
    .await;
    assert_eq!(status, 200, "{deleted}");
    assert_eq!(deleted["deleted"], 1);
    assert_eq!(deleted["safety"]["kind"], "safety");
    assert_eq!(data(port).await["sessions"], 0);

    // Restore the manual backup: the session is back.
    let (status, restored) = json_request(
        port,
        "POST",
        "/api/v1/data/restore",
        Some(json!({"name": manual["name"]})),
    )
    .await;
    assert_eq!(status, 200, "{restored}");
    assert_eq!(data(port).await["sessions"], 1);
    let (status, _) = json_request(
        port,
        "POST",
        "/api/v1/data/restore",
        Some(json!({"name": "../oosst.db"})),
    )
    .await;
    assert_eq!(status, 404);
    let kinds: Vec<Value> = data(port).await["backups"]
        .as_array()
        .expect("backups")
        .iter()
        .map(|item| item["kind"].clone())
        .collect();
    assert_eq!(
        kinds.iter().filter(|kind| *kind == "safety").count(),
        2,
        "{kinds:?}"
    );

    // Delete the manual backup, also while a session is open. Another
    // delete, and a file that is not a backup, answer 404.
    assert!(data(port).await["free_bytes"].as_u64().is_some());
    let body = json!({"title": "Open", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    let name = manual["name"].as_str().expect("name");
    let route = format!("/api/v1/data/backups/{name}");
    let (status, answer) = json_request(port, "DELETE", &route, None).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["deleted"]["name"], name);
    let left = data(port).await["backups"].as_array().map_or(0, Vec::len);
    assert_eq!(left, kinds.len() - 1);
    for name in [name, "..%2Foosst.db"] {
        let route = format!("/api/v1/data/backups/{name}");
        let (status, answer) = json_request(port, "DELETE", &route, None).await;
        assert_eq!(status, 404, "{answer}");
    }
    assert!(folder.join("oosst.db").is_file());
}
