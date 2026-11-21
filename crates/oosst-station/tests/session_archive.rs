//! `.oosst` session files over REST (FR-DATA-004, FR-DATA-005; docs/16 §7,
//! docs/17 §4.4). Station A records a simulated session and exports it;
//! station B imports it. The tests start the station binary with temporary
//! libraries.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const SHOTS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/cal_shots.json"
);

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    folder
}

/// One request with a raw body. Returns the status, the head and the body.
async fn raw(port: u16, method: &str, path: &str, body: &[u8]) -> (u16, String, Vec<u8>) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.expect("tcp");
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\
         Content-Type: application/octet-stream\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await.expect("write");
    stream.write_all(body).await.expect("write body");
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await.expect("read");
    let split = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("header end");
    let head = String::from_utf8_lossy(&response[..split]).to_string();
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .expect("status");
    (status, head, response[split + 4..].to_vec())
}

async fn import(port: u16, file: &[u8], query: &str) -> (u16, Value) {
    let (status, _, body) = raw(
        port,
        "POST",
        &format!("/api/v1/history/import{query}"),
        file,
    )
    .await;
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

/// Records a session with 3 simulated shots and ends it. Returns its id.
async fn record(port: u16) -> String {
    let body =
        json!({"title": "Archive", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    let id = session["session_id"].as_str().expect("id").to_owned();
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        let (_, session) = json_request(port, "GET", "/api/v1/session", None).await;
        if session["shots"].as_array().map_or(0, Vec::len) >= 3 {
            break;
        }
        assert!(Instant::now() < deadline, "timed out waiting for shots");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let (status, body) = json_request(
        port,
        "POST",
        "/api/v1/session/action",
        Some(json!({"name": "session.end"})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    // The writer stores the ended session.
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let (status, detail) =
            json_request(port, "GET", &format!("/api/v1/history/sessions/{id}"), None).await;
        if status == 200 && detail["snapshot"]["status"] == "ended" {
            return id;
        }
        assert!(Instant::now() < deadline, "session not stored");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn shot_count(port: u16, id: &str) -> usize {
    let (status, detail) =
        json_request(port, "GET", &format!("/api/v1/history/sessions/{id}"), None).await;
    assert_eq!(status, 200, "{detail}");
    detail["snapshot"]["shots"].as_array().map_or(0, Vec::len)
}

#[tokio::test]
async fn fr_data_005_export_import_identical_conflict_and_replace() {
    let a = folder("archive-a");
    let station_a = start(&a, &["--simulate", SHOTS]).await;
    let port_a = station_a.port;
    let id = record(port_a).await;
    let shots = shot_count(port_a, &id).await;

    let (status, head, file) = raw(
        port_a,
        "GET",
        &format!("/api/v1/history/sessions/{id}/export.oosst"),
        &[],
    )
    .await;
    assert_eq!(status, 200, "{head} {}", String::from_utf8_lossy(&file));
    assert!(head.to_ascii_lowercase().contains(".oosst"), "{head}");
    assert!(file.starts_with(b"SQLite format 3\0"));

    // The same session again: nothing changes.
    let (status, answer) = import(port_a, &file, "").await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["status"], "identical");

    // Station B gets the session and its equipment profile.
    let b = folder("archive-b");
    let station_b = start(&b, &[]).await;
    let port_b = station_b.port;
    let (_, before) = json_request(port_b, "GET", "/api/v1/equipment", None).await;
    let (status, answer) = import(port_b, &file, "").await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["status"], "imported");
    assert_eq!(shot_count(port_b, &id).await, shots);
    let (_, after) = json_request(port_b, "GET", "/api/v1/equipment", None).await;
    assert_eq!(
        after["equipment"].as_array().map(Vec::len),
        before["equipment"].as_array().map(|list| list.len() + 1)
    );
    let (status, metrics) = json_request(
        port_b,
        "GET",
        &format!("/api/v1/history/sessions/{id}/metrics"),
        None,
    )
    .await;
    assert_eq!(status, 200, "{metrics}");

    // A file whose rows break a foreign key: the transaction rolls back.
    let c = folder("archive-c");
    let station_c = start(&c, &[]).await;
    let broken = c.join("broken.oosst");
    std::fs::write(&broken, &file).expect("copy");
    let connection = rusqlite::Connection::open(&broken).expect("open copy");
    connection
        .execute_batch("PRAGMA foreign_keys=OFF;")
        .expect("no checks");
    connection
        .execute(
            "INSERT INTO annotation(id,session_id,shot_id,t_us,author_role,client_name,text,created_utc)
             VALUES('bad',?1,'no-such-shot',0,'coach','test','x','2026-11-21T00:00:00Z')",
            [&id],
        )
        .expect("bad row");
    drop(connection);
    let (status, answer) = import(station_c.port, &std::fs::read(&broken).expect("read"), "").await;
    assert_eq!(status, 500, "{answer}");
    let (status, _) = json_request(
        station_c.port,
        "GET",
        &format!("/api/v1/history/sessions/{id}"),
        None,
    )
    .await;
    assert_eq!(status, 404);

    // Other content with the same id: conflict, then replace.
    let (status, row) = json_request(
        port_a,
        "PATCH",
        &format!("/api/v1/sessions/{id}"),
        Some(json!({"title": "Renamed"})),
    )
    .await;
    assert_eq!(status, 200, "{row}");
    let (status, answer) = import(port_a, &file, "").await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!(answer["error"]["code"], "conflict");
    assert_eq!(answer["error"]["details"]["stored"]["title"], "Renamed");
    assert_eq!(answer["error"]["details"]["file"]["title"], "Archive");
    let (status, answer) = import(port_a, &file, "?on_conflict=replace").await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["status"], "replaced");
    let (_, detail) = json_request(
        port_a,
        "GET",
        &format!("/api/v1/history/sessions/{id}"),
        None,
    )
    .await;
    assert_eq!(detail["snapshot"]["title"], "Archive");
    assert_eq!(shot_count(port_a, &id).await, shots);
}

#[tokio::test]
async fn fr_data_005_refused_files_change_nothing() {
    let b = folder("archive-refused");
    let station = start(&b, &[]).await;
    let port = station.port;
    let (_, before) = json_request(port, "GET", "/api/v1/history/sessions", None).await;
    let (status, answer) = import(port, b"not a database", "").await;
    assert_eq!(status, 400, "{answer}");
    assert_eq!(answer["error"]["code"], "invalid_args");
    // An empty library file has no session.
    let empty = b.join("empty.oosst");
    let connection = rusqlite::Connection::open(&empty).expect("empty");
    connection
        .execute_batch(
            "PRAGMA application_id=1330598740; PRAGMA user_version=1; CREATE TABLE x(a);",
        )
        .expect("empty file");
    drop(connection);
    let (status, answer) = import(port, &std::fs::read(&empty).expect("read"), "").await;
    assert_eq!(status, 400, "{answer}");
    let (_, after) = json_request(port, "GET", "/api/v1/history/sessions", None).await;
    assert_eq!(before, after);
}
