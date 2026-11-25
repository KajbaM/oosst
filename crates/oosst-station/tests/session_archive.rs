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
async fn fr_data_005_nfr_port_005_export_import_identical_conflict_and_replace() {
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
async fn fr_data_005_nfr_rel_005_nfr_usa_005_refused_files_change_nothing() {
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
    // A file of a newer station says so (NFR-DATA-002).
    let newer = b.join("newer.oosst");
    let connection = rusqlite::Connection::open(&newer).expect("newer");
    connection
        .execute_batch("PRAGMA application_id=1330598740; PRAGMA user_version=999;")
        .expect("newer file");
    drop(connection);
    let (status, answer) = import(port, &std::fs::read(&newer).expect("read"), "").await;
    assert_eq!(status, 400, "{answer}");
    assert!(
        answer["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("newer station"),
        "{answer}"
    );
    let (_, after) = json_request(port, "GET", "/api/v1/history/sessions", None).await;
    assert_eq!(before, after);
}

/// E2E-10 (docs/19 §5): export `.oosst`, delete the session, import it:
/// identical data (shots, traces, metrics).
#[tokio::test]
async fn e2e_10_export_delete_import_gives_identical_data() {
    let folder = folder("archive-e2e10");
    let station = start(&folder, &["--simulate", SHOTS]).await;
    let port = station.port;
    let (status, _) = json_request(
        port,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"session": {"discard_undo_s": 0}})),
    )
    .await;
    assert_eq!(status, 200);
    let id = record(port).await;
    let detail = |port: u16, id: String| async move {
        let (status, detail) =
            json_request(port, "GET", &format!("/api/v1/history/sessions/{id}"), None).await;
        (status, detail)
    };
    let (_, before) = detail(port, id.clone()).await;
    let (_, metrics_before) = json_request(
        port,
        "GET",
        &format!("/api/v1/history/sessions/{id}/metrics"),
        None,
    )
    .await;
    let shots: Vec<u64> = before["snapshot"]["shots"]
        .as_array()
        .expect("shots")
        .iter()
        .filter_map(|shot| shot["number"].as_u64())
        .collect();
    let traces_path = format!(
        "/api/v1/history/sessions/{id}/traces?shots={}",
        shots
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(",")
    );
    let (_, traces_before) = json_request(port, "GET", &traces_path, None).await;
    let (status, _, file) = raw(
        port,
        "GET",
        &format!("/api/v1/history/sessions/{id}/export.oosst"),
        &[],
    )
    .await;
    assert_eq!(status, 200);

    let (status, body) = json_request(
        port,
        "DELETE",
        &format!("/api/v1/history/sessions/{id}"),
        None,
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let deadline = Instant::now() + Duration::from_secs(10);
    while detail(port, id.clone()).await.0 != 404 {
        assert!(Instant::now() < deadline, "session not deleted");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    let (status, answer) = import(port, &file, "").await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["status"], "imported");
    let (_, after) = detail(port, id.clone()).await;
    assert_eq!(after["snapshot"], before["snapshot"]);
    assert_eq!(after["target"], before["target"]);
    let (_, metrics_after) = json_request(
        port,
        "GET",
        &format!("/api/v1/history/sessions/{id}/metrics"),
        None,
    )
    .await;
    assert_eq!(metrics_after, metrics_before);
    let (_, traces_after) = json_request(port, "GET", &traces_path, None).await;
    assert_eq!(traces_after, traces_before);
}

/// NFR-SEC-006 (docs/18 §7): a session file leaves out physiological
/// streams unless the export asks for them.
#[tokio::test]
async fn nfr_sec_006_export_leaves_out_physiology_streams_unless_asked() {
    let a = folder("archive-physiology");
    let station = start(&a, &["--simulate", SHOTS]).await;
    let port = station.port;
    let id = record(port).await;
    // A heart-rate stream of a future sensor, with one chunk.
    let library = rusqlite::Connection::open(a.join("oosst.db")).expect("library");
    library
        .execute(
            "INSERT INTO stream(id,session_id,kind,source_json,layout,rate_hz,meta_json,clock_json,created_utc)
             VALUES ('hr-1',?1,'hr.bpm.v1','{}','u16',1.0,'{}','{}','2026-11-25T10:00:00Z')",
            [&id],
        )
        .expect("stream");
    library
        .execute(
            "INSERT INTO stream_chunk(stream_id,chunk_index,t0_us,t1_us,n,codec,data)
             VALUES ('hr-1',0,0,1000000,1,'raw',x'4800')",
            [],
        )
        .expect("chunk");
    drop(library);
    let kinds = |file: &[u8], name: &str| -> Vec<String> {
        let path = a.join(name);
        std::fs::write(&path, file).expect("file");
        let connection = rusqlite::Connection::open(&path).expect("open file");
        let mut statement = connection
            .prepare("SELECT kind FROM stream ORDER BY kind")
            .expect("query");
        statement
            .query_map([], |row| row.get::<_, String>(0))
            .expect("rows")
            .collect::<Result<_, _>>()
            .expect("kinds")
    };
    let export = |query: &'static str| {
        let id = id.clone();
        async move {
            let (status, head, file) = raw(
                port,
                "GET",
                &format!("/api/v1/history/sessions/{id}/export.oosst{query}"),
                &[],
            )
            .await;
            assert_eq!(status, 200, "{head}");
            file
        }
    };
    let plain = kinds(&export("").await, "plain.oosst");
    assert!(plain.contains(&"aim.v1".to_owned()), "{plain:?}");
    assert!(!plain.contains(&"hr.bpm.v1".to_owned()), "{plain:?}");
    let opted = kinds(&export("?include_physiology=true").await, "opted.oosst");
    assert!(opted.contains(&"hr.bpm.v1".to_owned()), "{opted:?}");
    drop(station);
    let _ = std::fs::remove_dir_all(&a);
}
