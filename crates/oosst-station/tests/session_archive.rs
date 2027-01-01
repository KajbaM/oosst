//! `.oosst` session files over REST (FR-DATA-004, FR-DATA-005; docs/16 §7,
//! docs/17 §4.4). Station A records a simulated session and exports it;
//! station B imports it. The tests start the station binary with temporary
//! libraries.

mod common;

use common::{json_request, start, start_with_env};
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

/// The tests of this file run one at a time. Each starts a station with
/// the simulated 100 fps camera; seven at once overloaded the Windows CI
/// runner (11 % late frames, frames of 60 ms, no continuous tracking).
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Records a session of the 3 scripted shots of `cal_shots.json` and ends
/// it. Returns its id. The tests compare the shots of the file with the
/// stored shots, so the helper waits until each scripted shot has a
/// decision, with its audio snippet, and at least one shot is stored. A
/// busy machine can reject a shot for a short tracking gap (Windows CI);
/// that is not a subject of these tests.
async fn record(port: u16) -> String {
    let body =
        json!({"title": "Archive", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    let id = session["session_id"].as_str().expect("id").to_owned();
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        let (_, session) = json_request(port, "GET", "/api/v1/session", None).await;
        let decided = session["sound_events"].as_array().map_or(0, Vec::len);
        let shots = session["shots"].as_array().map_or(0, Vec::len);
        // The audio snippet of a decision comes some 100 ms later. With the
        // default settings each decision stores one; ending before the last
        // one stores it after the end, and the stored session changes.
        let snippets = session["snippets_stored"].as_u64().unwrap_or(0);
        if decided >= 3 && shots >= 1 && snippets >= decided as u64 {
            break;
        }
        if Instant::now() >= deadline {
            panic!(
                "timed out waiting for shots: {}",
                common::camera_context(port).await
            );
        }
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
    let _serial = SERIAL.lock().await;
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
    // The actor still holds the ended session (A5). Its next periodic save
    // (`storage.stream_flush_ms`, 1000 ms) must not write the old content
    // over the replaced session (Windows CI, 2026-12-04, run 47287911788).
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let (_, detail) = json_request(
        port_a,
        "GET",
        &format!("/api/v1/history/sessions/{id}"),
        None,
    )
    .await;
    assert_eq!(detail["snapshot"]["title"], "Archive");
    assert_eq!(shot_count(port_a, &id).await, shots);
    // The station closed the replaced session in Live. An edit in History
    // changes the session of the file, and not the former one
    // (`held-session-reload`).
    let (_, live) = json_request(port_a, "GET", "/api/v1/session", None).await;
    assert_eq!(live["session_id"], Value::Null);
    let (status, row) = json_request(
        port_a,
        "PATCH",
        &format!("/api/v1/sessions/{id}"),
        Some(json!({"notes": "After the import"})),
    )
    .await;
    assert_eq!(status, 200, "{row}");
    let (_, detail) = json_request(
        port_a,
        "GET",
        &format!("/api/v1/history/sessions/{id}"),
        None,
    )
    .await;
    assert_eq!(detail["snapshot"]["title"], "Archive");
    assert_eq!(detail["snapshot"]["notes"], "After the import");
}

#[tokio::test]
async fn fr_data_005_nfr_rel_005_nfr_usa_005_refused_files_change_nothing() {
    let _serial = SERIAL.lock().await;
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
    let _serial = SERIAL.lock().await;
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
///
/// FR-DATA-004, NFR-REL-014: the station has no usable temporary folder on
/// Linux (`TMPDIR`), as on a full disk. The export must not need one.
#[tokio::test]
async fn nfr_sec_006_fr_data_004_export_in_memory_leaves_out_physiology_unless_asked() {
    let _serial = SERIAL.lock().await;
    let a = folder("archive-physiology");
    let no_folder = a.join("file");
    std::fs::write(&no_folder, b"not a folder").expect("file");
    let station = start_with_env(&a, &["--simulate", SHOTS], "TMPDIR", &no_folder).await;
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

/// A stored session whose file conflicts with it: the file has one
/// annotation, one more attachment and a rescore audit entry; the stored
/// session has one more annotation.
struct CopyCase {
    station: common::Station,
    folder: PathBuf,
    id: String,
    file: Vec<u8>,
    metrics: Value,
    traces_path: String,
    traces: Value,
}

async fn annotate(port: u16, id: &str, text: &str) {
    let (status, note) = json_request(
        port,
        "POST",
        &format!("/api/v1/sessions/{id}/annotations"),
        Some(json!({"shot_number": 1, "text": text})),
    )
    .await;
    assert_eq!(status, 201, "{note}");
}

async fn annotations(port: u16, id: &str) -> Vec<Value> {
    let (status, body) = json_request(
        port,
        "GET",
        &format!("/api/v1/sessions/{id}/annotations"),
        None,
    )
    .await;
    assert_eq!(status, 200, "{body}");
    body.as_array().expect("annotations").clone()
}

async fn copy_case(name: &str) -> CopyCase {
    let folder = folder(name);
    let station = start(&folder, &["--simulate", SHOTS]).await;
    let port = station.port;
    let id = record(port).await;
    annotate(port, &id, "flinch").await;
    let library = rusqlite::Connection::open(folder.join("oosst.db")).expect("library");
    library
        .execute(
            "INSERT INTO attachment(id,session_id,kind,t_us,mime,meta_json,data)
             VALUES (?1,?2,'photo',0,'image/png','{}',x'89504e47')",
            [uuid::Uuid::now_v7().to_string(), id.clone()],
        )
        .expect("attachment");
    // A rescore entry names its session (docs/16 §7: the copy maps it).
    library
        .execute(
            "INSERT INTO audit_entry(id,session_id,ref,created_utc,actor,action,payload_json)
             VALUES (?1,?2,'recompute:0','2026-11-27T10:00:00Z','station','rescore',
             json_object('session_id',?2,'shots',3))",
            [uuid::Uuid::now_v7().to_string(), id.clone()],
        )
        .expect("audit entry");
    drop(library);
    let (_, metrics) = json_request(
        port,
        "GET",
        &format!("/api/v1/history/sessions/{id}/metrics"),
        None,
    )
    .await;
    let (_, detail) =
        json_request(port, "GET", &format!("/api/v1/history/sessions/{id}"), None).await;
    let numbers: Vec<String> = detail["snapshot"]["shots"]
        .as_array()
        .expect("shots")
        .iter()
        .filter_map(|shot| shot["number"].as_u64().map(|n| n.to_string()))
        .collect();
    let traces_path = format!("/traces?shots={}", numbers.join(","));
    let (_, traces) = json_request(
        port,
        "GET",
        &format!("/api/v1/history/sessions/{id}{traces_path}"),
        None,
    )
    .await;
    let (status, head, file) = raw(
        port,
        "GET",
        &format!("/api/v1/history/sessions/{id}/export.oosst"),
        &[],
    )
    .await;
    assert_eq!(status, 200, "{head}");
    // The stored session changes after the export.
    annotate(port, &id, "late note").await;
    let (status, answer) = import(port, &file, "").await;
    assert_eq!(status, 409, "{answer}");
    CopyCase {
        station,
        folder,
        id,
        file,
        metrics,
        traces_path,
        traces,
    }
}

/// FR-DATA-005 (docs/16 §7, Q-DATA-12): `on_conflict=copy` adds the
/// session of the file as a new session; the stored session stays.
#[tokio::test]
async fn fr_data_005_import_as_copy() {
    let _serial = SERIAL.lock().await;
    let case = copy_case("archive-copy").await;
    let port = case.station.port;
    let id = case.id.as_str();
    let shots = shot_count(port, id).await;
    let (status, answer) = import(port, &case.file, "?on_conflict=copy").await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["status"], "copied", "{answer}");
    let copy = answer["id"].as_str().expect("new id").to_owned();
    assert_ne!(copy, id);
    assert!(uuid::Uuid::parse_str(&copy).is_ok(), "{copy}");

    // The stored session does not change.
    assert_eq!(annotations(port, id).await.len(), 2);
    assert_eq!(shot_count(port, id).await, shots);

    // The copy has the content of the file under the new id.
    let (status, detail) = json_request(
        port,
        "GET",
        &format!("/api/v1/history/sessions/{copy}"),
        None,
    )
    .await;
    assert_eq!(status, 200, "{detail}");
    assert_eq!(detail["snapshot"]["session_id"], copy.as_str());
    assert_eq!(detail["snapshot"]["title"], "Archive");
    assert_eq!(shot_count(port, &copy).await, shots);
    let (_, metrics) = json_request(
        port,
        "GET",
        &format!("/api/v1/history/sessions/{copy}/metrics"),
        None,
    )
    .await;
    assert_eq!(metrics, case.metrics);
    let (_, traces) = json_request(
        port,
        "GET",
        &format!("/api/v1/history/sessions/{copy}{}", case.traces_path),
        None,
    )
    .await;
    assert_eq!(traces, case.traces);
    let (status, copy_shots) =
        json_request(port, "GET", &format!("/api/v1/sessions/{copy}/shots"), None).await;
    assert_eq!(status, 200, "{copy_shots}");
    let notes = annotations(port, &copy).await;
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0]["text"], "flinch");
    assert_eq!(notes[0]["shot_id"], copy_shots[0]["id"]);

    let library = rusqlite::Connection::open(case.folder.join("oosst.db")).expect("library");
    let attachments = |id: &str| -> i64 {
        library
            .query_row(
                "SELECT count(*) FROM attachment WHERE session_id=?1",
                [id],
                |row| row.get(0),
            )
            .expect("attachments")
    };
    assert!(attachments(id) >= 1);
    assert_eq!(attachments(&copy), attachments(id));
    let source: String = library
        .query_row(
            "SELECT json_extract(payload_json,'$.source_id') FROM audit_entry
             WHERE session_id=?1 AND action='import_copy'",
            [&copy],
            |row| row.get(0),
        )
        .expect("import_copy audit entry");
    assert_eq!(source, id);
    let (status, audit) =
        json_request(port, "GET", &format!("/api/v1/sessions/{copy}/audit"), None).await;
    assert_eq!(status, 200, "{audit}");
    assert!(
        audit
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["action"] == "import_copy")),
        "{audit}"
    );
    drop(library);
    drop(case.station);
    let _ = std::fs::remove_dir_all(&case.folder);
}

/// The ids of the session `id` and of every row with its `session_id`.
fn session_ids(library: &rusqlite::Connection, id: &str) -> Vec<String> {
    let mut ids = vec![id.to_owned()];
    for table in tables_with(library, "session_id") {
        if !columns_of(library, &table).contains(&"id".to_owned()) {
            continue;
        }
        let mut statement = library
            .prepare(&format!("SELECT id FROM \"{table}\" WHERE session_id=?1"))
            .expect("ids");
        let rows = statement
            .query_map([id], |row| row.get::<_, String>(0))
            .expect("rows");
        ids.extend(rows.map(|row| row.expect("id")));
    }
    ids
}

fn columns_of(library: &rusqlite::Connection, table: &str) -> Vec<String> {
    let mut statement = library
        .prepare("SELECT name FROM pragma_table_info(?1)")
        .expect("columns");
    let rows = statement
        .query_map([table], |row| row.get::<_, String>(0))
        .expect("rows");
    rows.map(|row| row.expect("column")).collect()
}

fn tables_with(library: &rusqlite::Connection, column: &str) -> Vec<String> {
    let mut statement = library
        .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
        .expect("tables");
    let tables: Vec<String> = statement
        .query_map([], |row| row.get::<_, String>(0))
        .expect("rows")
        .map(|row| row.expect("table"))
        .collect();
    tables
        .into_iter()
        .filter(|table| columns_of(library, table).contains(&column.to_owned()))
        .collect()
}

/// The text of every column of every row of the session `id`: the session
/// row, the rows with its `session_id` and their metrics and chunks.
fn session_text(library: &rusqlite::Connection, id: &str) -> Vec<(String, String)> {
    let mut parts = vec![("session".to_owned(), "id=?1".to_owned())];
    for table in tables_with(library, "session_id") {
        // The `import_copy` entry names the source session on purpose.
        let filter = if table == "audit_entry" {
            "session_id=?1 AND action!='import_copy'"
        } else {
            "session_id=?1"
        };
        parts.push((table, filter.to_owned()));
    }
    parts.push((
        "shot_metric".to_owned(),
        "shot_id IN (SELECT id FROM shot WHERE session_id=?1)".to_owned(),
    ));
    parts.push((
        "stream_chunk".to_owned(),
        "stream_id IN (SELECT id FROM stream WHERE session_id=?1)".to_owned(),
    ));
    let mut out = Vec::new();
    for (table, filter) in parts {
        for column in columns_of(library, &table) {
            let mut statement = library
                .prepare(&format!(
                    "SELECT \"{column}\" FROM \"{table}\" WHERE {filter} AND typeof(\"{column}\")='text'"
                ))
                .expect("text");
            let rows = statement
                .query_map([id], |row| row.get::<_, String>(0))
                .expect("rows");
            out.extend(rows.map(|row| (format!("{table}.{column}"), row.expect("text"))));
        }
    }
    out
}

/// FR-DATA-005 (Q-DATA-12, design decision 3): no text or JSON column of
/// the copy holds an id of the source session.
#[tokio::test]
async fn fr_data_005_copy_shares_no_ids() {
    let _serial = SERIAL.lock().await;
    let case = copy_case("archive-copy-ids").await;
    let port = case.station.port;
    let (status, answer) = import(port, &case.file, "?on_conflict=copy").await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["status"], "copied", "{answer}");
    let copy = answer["id"].as_str().expect("new id").to_owned();
    let library = rusqlite::Connection::open(case.folder.join("oosst.db")).expect("library");
    let old = session_ids(&library, &case.id);
    assert!(old.len() > 10, "the source session has too few rows");
    let text = session_text(&library, &copy);
    assert!(text.len() > 10, "{text:?}");
    for (column, value) in &text {
        for id in &old {
            assert!(
                !value.contains(id.as_str()),
                "{column} holds an id: {value}"
            );
        }
    }
    drop(library);
    drop(case.station);
    let _ = std::fs::remove_dir_all(&case.folder);
}

/// FR-DATA-005: an `on_conflict` value other than `replace` or `copy` is
/// refused and changes nothing.
#[tokio::test]
async fn fr_data_005_invalid_conflict_choice() {
    let _serial = SERIAL.lock().await;
    let case = copy_case("archive-copy-invalid").await;
    let port = case.station.port;
    let (_, before) = json_request(port, "GET", "/api/v1/history/sessions", None).await;
    let (status, answer) = import(port, &case.file, "?on_conflict=merge").await;
    assert_eq!(status, 400, "{answer}");
    assert_eq!(answer["error"]["code"], "invalid_args");
    let (_, after) = json_request(port, "GET", "/api/v1/history/sessions", None).await;
    assert_eq!(before, after);
    assert_eq!(annotations(port, &case.id).await.len(), 2);
    drop(case.station);
    let _ = std::fs::remove_dir_all(&case.folder);
}

/// FR-DATA-005 "Answer to a refused upload": the client reads the answer
/// after it sent a large file. Without the rest of the upload, the station
/// closed the connection with a reset, and the answer was lost.
#[tokio::test]
async fn fr_data_005_the_answer_to_a_refused_upload_arrives() {
    let _serial = SERIAL.lock().await;
    let folder = folder("archive-refused-upload");
    let station = start(&folder, &["--simulate", SHOTS]).await;
    let file = vec![0_u8; 32 << 20];
    let (status, answer) = import(station.port, &file, "?on_conflict=merge").await;
    assert_eq!(status, 400, "{answer}");
    assert_eq!(answer["error"]["code"], "invalid_args");
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// FR-DATA-005 "File of a deleted session": the rows of a deleted session
/// stay until the end of the undo time (FR-REP-008). An import in this time
/// gives the session back without a question, and the timer of the delete
/// does not remove it.
#[tokio::test]
async fn fr_data_005_fr_rep_008_import_in_the_undo_time_of_a_delete() {
    let _serial = SERIAL.lock().await;
    let case = copy_case("archive-after-delete").await;
    let port = case.station.port;
    let shots = shot_count(port, &case.id).await;
    let path = format!("/api/v1/history/sessions/{}", case.id);
    let (status, deleted) = json_request(port, "DELETE", &path, None).await;
    assert_eq!(status, 200, "{deleted}");
    let undo = Duration::from_millis(deleted["undo_ms"].as_u64().expect("undo time"));
    let (status, answer) = import(port, &case.file, "").await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["id"], case.id.as_str());
    assert_eq!(shot_count(port, &case.id).await, shots);
    tokio::time::sleep(undo + Duration::from_secs(1)).await;
    let (_, sessions) = json_request(port, "GET", "/api/v1/history/sessions", None).await;
    let listed = sessions.as_array().expect("sessions");
    assert!(listed.iter().any(|row| row["id"] == case.id.as_str()));
    drop(case.station);
    let _ = std::fs::remove_dir_all(&case.folder);
}

/// FR-DATA-005, A5: a Replace import of the session that runs in Live is
/// refused with 409 `invalid_state`. The session continues.
#[tokio::test]
async fn fr_data_005_replace_of_the_active_session_is_refused() {
    let _serial = SERIAL.lock().await;
    let folder = folder("archive-active");
    let station = start(&folder, &["--simulate", SHOTS]).await;
    let port = station.port;
    let body =
        json!({"title": "Active", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    let id = session["session_id"].as_str().expect("id").to_owned();
    // The actor saves the active session within `storage.stream_flush_ms`.
    let deadline = Instant::now() + Duration::from_secs(10);
    let file = loop {
        let (status, _, file) = raw(
            port,
            "GET",
            &format!("/api/v1/history/sessions/{id}/export.oosst"),
            &[],
        )
        .await;
        if status == 200 {
            break file;
        }
        assert!(Instant::now() < deadline, "session not stored");
        tokio::time::sleep(Duration::from_millis(100)).await;
    };

    let (status, answer) = import(port, &file, "?on_conflict=replace").await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!(answer["error"]["code"], "invalid_state");

    let (_, live) = json_request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(live["session_id"], id.as_str());
    assert!(
        matches!(
            live["status"].as_str(),
            Some("created" | "running" | "paused")
        ),
        "{}",
        live["status"]
    );
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
