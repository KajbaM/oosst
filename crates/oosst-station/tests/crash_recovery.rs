//! Crash test (docs/20 M4 acceptance; NFR-REL-001, FR-DATA-002,
//! docs/19 §6 "crash recovery").
//!
//! The test starts the station binary as a child process with a temporary
//! library, runs a simulator session, follows the `aim` and `shot` channels
//! over WebSocket and kills the process with SIGKILL while it records. It
//! then starts the station again and checks the recovered library:
//!
//! - The interrupted session is `recovered`.
//! - Every shot that was published (`shot.created`) is stored with the
//!   same score.
//! - The stored trace ends at most 1 s before the last published sample.
//! - Every published sample inside the stored time span is stored, with
//!   the same time and position (no holes, no corruption).
//! - `PRAGMA integrity_check` is `ok`.
//!
//! Three kill rounds use different moments in the flush cycle.

use futures_util::{SinkExt, StreamExt};
use oosst_core::stream::{AimRecord, TimedCodec};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use tokio_tungstenite::tungstenite::Message;

struct Station {
    child: Child,
    port: u16,
}

impl Drop for Station {
    fn drop(&mut self) {
        // Only the child that this test started.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .expect("free port")
}

async fn start(folder: &Path) -> Station {
    let port = free_port();
    let child = Command::new(env!("CARGO_BIN_EXE_oosst-station"))
        .args(["--no-open", "--port", &port.to_string()])
        .env("OOSST_HISTORY_PATH", folder.join("oosst.db"))
        .env("OOSST_SETTINGS_PATH", folder.join("station-settings.json"))
        .env("OOSST_APP_SETTINGS_PATH", folder.join("app-settings.json"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("station starts");
    let station = Station { child, port };
    let deadline = Instant::now() + Duration::from_secs(30);
    while http(port, "GET", "/api/v1/info", None).await.is_err() {
        assert!(Instant::now() < deadline, "station did not start");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    station
}

/// A minimal HTTP/1.1 client (one request per connection).
async fn http(
    port: u16,
    method: &str,
    path: &str,
    body: Option<&Value>,
) -> Result<(u16, Vec<u8>), String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .map_err(|e| e.to_string())?;
    let body = body.map(Value::to_string).unwrap_or_default();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(request.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .await
        .map_err(|e| e.to_string())?;
    let split = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("no header end")?;
    let head = String::from_utf8_lossy(&response[..split]).to_string();
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .ok_or("no status")?;
    let mut payload = response[split + 4..].to_vec();
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        payload = dechunk(&payload);
    }
    Ok((status, payload))
}

fn dechunk(mut data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(line) = data.windows(2).position(|w| w == b"\r\n") {
        let size =
            usize::from_str_radix(String::from_utf8_lossy(&data[..line]).trim(), 16).unwrap_or(0);
        if size == 0 {
            break;
        }
        let start = line + 2;
        out.extend_from_slice(&data[start..start + size]);
        data = &data[start + size + 2..];
    }
    out
}

async fn json_request(port: u16, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
    let (status, bytes) = http(port, method, path, body.as_ref())
        .await
        .expect("request");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// What a client saw before the kill.
#[derive(Default)]
struct Seen {
    /// aim seq → (t_us, x_mm, y_mm)
    aims: BTreeMap<u64, (i64, f64, f64)>,
    /// shot number → score_tenths
    shots: BTreeMap<u64, u64>,
}

type Socket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

async fn subscribe(port: u16) -> Socket {
    let url = format!("ws://127.0.0.1:{port}/api/v1/ws");
    let (mut socket, _) = tokio_tungstenite::connect_async(url)
        .await
        .expect("websocket");
    let hello = json!({"type": "hello", "data": {"protocol": "oosst.v1", "client_id": "crash-test",
        "client_name": "Crash test", "want": ["aim", "shot"], "aim_encoding": "json", "spike_delay": false}});
    socket
        .send(Message::text(hello.to_string()))
        .await
        .expect("hello");
    socket
}

/// Reads published messages until `until`.
async fn follow(socket: &mut Socket, until: Instant, seen: &mut Seen) {
    while let Ok(Some(Ok(message))) = tokio::time::timeout_at(until.into(), socket.next()).await {
        let Message::Text(text) = message else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(text.as_str()) else {
            continue;
        };
        match value["type"].as_str() {
            Some("aim") => {
                let (Some(seq), Some(t), Some(x), Some(y)) = (
                    value["seq"].as_u64(),
                    value["t_us"].as_i64(),
                    value["data"]["x_mm"].as_f64(),
                    value["data"]["y_mm"].as_f64(),
                ) else {
                    continue;
                };
                seen.aims.insert(seq, (t, x, y));
            }
            Some("shot.created") => {
                if let (Some(number), Some(score)) = (
                    value["data"]["number"].as_u64(),
                    value["data"]["score_tenths"].as_u64(),
                ) {
                    seen.shots.insert(number, score);
                }
            }
            _ => {}
        }
    }
}

/// Decoded stored samples of a session: (t_us, x, y).
async fn stored_samples(port: u16, id: &str) -> Vec<(i64, f32, f32)> {
    let (_, streams) =
        json_request(port, "GET", &format!("/api/v1/sessions/{id}/streams"), None).await;
    let Some(stream) = streams
        .as_array()
        .and_then(|s| s.first())
        .and_then(|s| s["id"].as_str())
    else {
        return Vec::new();
    };
    let (status, body) = http(
        port,
        "GET",
        &format!("/api/v1/sessions/{id}/streams/{stream}/chunks"),
        None,
    )
    .await
    .expect("chunks");
    assert_eq!(status, 200);
    let mut samples = Vec::new();
    let mut rest = body.as_slice();
    while rest.len() >= 4 {
        let length = u32::from_le_bytes(rest[..4].try_into().expect("length")) as usize;
        let chunk = &rest[4..4 + length];
        for timed in AimRecord::decode_chunk(chunk).expect("valid aim.v1 chunk") {
            if timed.record.flags & 1 != 0 {
                samples.push((timed.t_us, timed.record.x_mm, timed.record.y_mm));
            }
        }
        rest = &rest[4 + length..];
    }
    samples
}

async fn snapshot(port: u16) -> Value {
    json_request(port, "GET", "/api/v1/session", None).await.1
}

/// Runs a session until the simulator has tracked for a while, then kills
/// the station. Returns the session id and what the client saw.
async fn run_and_kill(station: &mut Station, round: u32) -> (String, Seen) {
    let port = station.port;
    let (status, _) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(json!({"title": format!("crash round {round}"), "target_id": "issf_10m_air_pistol", "input_mode": "simulator"})),
    )
    .await;
    assert_eq!(status, 200);
    let id = snapshot(port).await["session_id"]
        .as_str()
        .expect("session id")
        .to_owned();
    let mut seen = Seen::default();
    let mut socket = subscribe(port).await;
    // At least one automatic shot, then a kill during tracking.
    let started = Instant::now();
    let mut tracking_since: Option<Instant> = None;
    loop {
        follow(
            &mut socket,
            Instant::now() + Duration::from_millis(100),
            &mut seen,
        )
        .await;
        let state = snapshot(port).await;
        let tracking = state["aiming_state"] == "TRACKING";
        tracking_since = if tracking {
            tracking_since.or(Some(Instant::now()))
        } else {
            None
        };
        let held = tracking_since.is_some_and(|since| {
            since.elapsed() > Duration::from_millis(400 + 200 * u64::from(round))
        });
        if (!seen.shots.is_empty() && held) || started.elapsed() > Duration::from_secs(40) {
            break;
        }
    }
    assert!(!seen.shots.is_empty(), "the simulator fired no shot");
    if round == 1 {
        // A shot right before the kill must survive too.
        let (status, _) = json_request(
            port,
            "POST",
            "/api/v1/session/action",
            Some(json!({"name": "sim.shot"})),
        )
        .await;
        if status == 200 {
            let state = snapshot(port).await;
            for shot in state["shots"].as_array().expect("shots") {
                seen.shots.insert(
                    shot["number"].as_u64().expect("number"),
                    shot["score_tenths"].as_u64().expect("score"),
                );
            }
        }
    }
    // Keep reading the stream until the kill.
    let delay = Duration::from_millis(150 + 415 * u64::from(round));
    follow(&mut socket, Instant::now() + delay, &mut seen).await;
    station.child.kill().expect("SIGKILL");
    station.child.wait().expect("exit");
    (id, seen)
}

#[tokio::test(flavor = "multi_thread")]
async fn nfr_rel_001_sigkill_loses_no_published_shot_and_at_most_one_second_of_trace() {
    let folder: PathBuf = std::env::temp_dir().join(format!("oosst-crash-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("folder");
    let mut station = start(&folder).await;
    for round in 0..3 {
        let (id, seen) = run_and_kill(&mut station, round).await;
        station = start(&folder).await;
        let port = station.port;
        let (status, detail) =
            json_request(port, "GET", &format!("/api/v1/history/sessions/{id}"), None).await;
        assert_eq!(status, 200, "round {round}: session stored");
        assert_eq!(detail["snapshot"]["status"], "recovered", "round {round}");
        let stored: BTreeMap<u64, u64> = detail["snapshot"]["shots"]
            .as_array()
            .expect("shots")
            .iter()
            .map(|shot| {
                (
                    shot["number"].as_u64().expect("n"),
                    shot["score_tenths"].as_u64().expect("s"),
                )
            })
            .collect();
        for (number, score) in &seen.shots {
            assert_eq!(
                stored.get(number),
                Some(score),
                "round {round}: published shot {number} is stored"
            );
        }
        let samples = stored_samples(port, &id).await;
        assert!(!samples.is_empty(), "round {round}: trace stored");
        let last_published = seen
            .aims
            .values()
            .map(|aim| aim.0)
            .max()
            .expect("aims seen");
        let last_stored = samples
            .iter()
            .map(|sample| sample.0)
            .max()
            .expect("samples");
        let lost_us = last_published - last_stored;
        eprintln!(
            "round {round}: {} shots, {} samples stored, trace lost {:.3} s",
            stored.len(),
            samples.len(),
            lost_us as f64 / 1e6
        );
        assert!(
            lost_us <= 1_000_000,
            "round {round}: lost {lost_us} µs of trace"
        );
        // No holes or changes inside the stored span.
        let first_stored = samples
            .iter()
            .map(|sample| sample.0)
            .min()
            .expect("samples");
        let by_time: BTreeMap<i64, (f32, f32)> =
            samples.iter().map(|s| (s.0, (s.1, s.2))).collect();
        let spans = stored_spans(&samples);
        for (seq, (t, x, y)) in &seen.aims {
            if *t < first_stored || *t > last_stored || !spans.iter().any(|(a, b)| a <= t && t <= b)
            {
                continue;
            }
            let (sx, sy) = by_time
                .get(t)
                .copied()
                .unwrap_or_else(|| panic!("round {round}: sample {seq} at {t} lost"));
            assert!((f64::from(sx) - x).abs() < 1e-3 && (f64::from(sy) - y).abs() < 1e-3);
        }
    }
    let connection = rusqlite::Connection::open(folder.join("oosst.db")).expect("library");
    let check: String = connection
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .expect("check");
    assert_eq!(check, "ok");
    let recovered: i64 = connection
        .query_row(
            "SELECT count(*) FROM session WHERE status='recovered'",
            [],
            |row| row.get(0),
        )
        .expect("count");
    assert_eq!(recovered, 3);
    drop(connection);
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Time spans of consecutive recorded samples (a new span starts after a
/// gap of more than 100 ms: the simulator samples at 30 Hz).
fn stored_spans(samples: &[(i64, f32, f32)]) -> Vec<(i64, i64)> {
    let mut times: Vec<i64> = samples.iter().map(|s| s.0).collect();
    times.sort_unstable();
    let mut spans: Vec<(i64, i64)> = Vec::new();
    for t in times {
        match spans.last_mut() {
            Some(span) if t - span.1 <= 100_000 => span.1 = t,
            _ => spans.push((t, t)),
        }
    }
    spans
}
