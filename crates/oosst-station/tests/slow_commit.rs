//! A slow History commit (OpenSpec change `history-write-outbox`): a second
//! connection holds the write lock of the library, so the commit of the
//! station waits.
//!
//! - NFR-LAT-001: the aim samples continue and no sample is lost.
//! - NFR-REL-001: a shot is published only after its commit, and a crash
//!   during the commit loses no published shot.
//!
//! `OOSST_SLOW_COMMIT_FPS` (default 100) and `OOSST_SLOW_COMMIT_SECONDS`
//! (default 2, at most 4) change the camera rate and the time of the lock.

mod common;

use common::{json_request, start};
use futures_util::{SinkExt, StreamExt};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tokio::{sync::mpsc, time};
use tokio_tungstenite::tungstenite::Message;

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/accuracy_ap10.json"
);

/// One test at a time: each test runs a station with a simulated camera at
/// 100 fps.
static ONE_STATION: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn setting(name: &str, default: u32) -> u32 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

/// The scenario of the test at `fps`.
fn scenario(folder: &Path, fps: u32) -> String {
    let text = std::fs::read_to_string(SCENARIO).expect("scenario");
    let mut value: Value = serde_json::from_str(&text).expect("json");
    value["fps"] = json!(fps);
    let path = folder.join("slow_commit.json");
    std::fs::write(&path, value.to_string()).expect("write scenario");
    path.to_string_lossy().into_owned()
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("folder");
    folder
}

/// The write lock of the library, until the drop of the connection.
fn lock(folder: &Path) -> Connection {
    let connection = Connection::open(folder.join("oosst.db")).expect("library");
    connection
        .busy_timeout(Duration::from_secs(5))
        .expect("busy timeout");
    connection.execute_batch("BEGIN IMMEDIATE").expect("lock");
    connection
}

/// The `aim` and `shot` messages of a client with their arrival times.
async fn client(port: u16) -> mpsc::UnboundedReceiver<(Instant, Value)> {
    let url = format!("ws://127.0.0.1:{port}/api/v1/ws");
    let (mut socket, _) = tokio_tungstenite::connect_async(url)
        .await
        .expect("websocket");
    let hello = json!({"type": "hello", "data": {"protocol": "oosst.v1",
        "client_id": "slow-commit", "client_name": "Slow commit", "want": ["aim", "shot"],
        "aim_encoding": "json", "spike_delay": false}});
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

async fn camera_session(port: u16) -> String {
    let body =
        json!({"title": "Slow commit", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    session["session_id"].as_str().expect("id").to_owned()
}

async fn diagnostics(port: u16) -> Value {
    json_request(port, "GET", "/api/v1/diagnostics", None)
        .await
        .1
}

/// The messages that arrived until now.
fn arrived(client: &mut mpsc::UnboundedReceiver<(Instant, Value)>) -> Vec<(Instant, Value)> {
    std::iter::from_fn(|| client.try_recv().ok()).collect()
}

fn count(messages: &[(Instant, Value)], kind: &str) -> usize {
    messages.iter().filter(|(_, m)| m["type"] == kind).count()
}

/// The longest time between two messages of `kind`.
fn longest_pause(messages: &[(Instant, Value)], kind: &str) -> Duration {
    let times: Vec<Instant> = messages
        .iter()
        .filter(|(_, m)| m["type"] == kind)
        .map(|(at, _)| *at)
        .collect();
    times
        .windows(2)
        .map(|pair| pair[1].saturating_duration_since(pair[0]))
        .max()
        .unwrap_or_default()
}

/// Waits for the next message of `kind` and returns it.
async fn next(client: &mut mpsc::UnboundedReceiver<(Instant, Value)>, kind: &str) -> Value {
    time::timeout(Duration::from_secs(20), async {
        loop {
            let (_, message) = client.recv().await.expect("client open");
            if message["type"] == kind {
                return message;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no {kind} message"))
}

/// NFR-LAT-001, "A slow commit does not delay the aim samples".
#[tokio::test(flavor = "multi_thread")]
async fn nfr_lat_001_slow_commit_does_not_delay_aim() {
    let _one = ONE_STATION.lock().await;
    let fps = setting("OOSST_SLOW_COMMIT_FPS", 100);
    // A longer lock can end without an aim sample in the last 5 s, and then
    // there is no latency to check.
    let hold = Duration::from_secs(setting("OOSST_SLOW_COMMIT_SECONDS", 2).min(4).into());
    // NFR-LAT-001: 25 ms plus one frame period.
    let limit_ms = 25.0 + 1000.0 / f64::from(fps);
    let folder = folder("slow-commit");
    let scenario = scenario(&folder, fps);
    let station = start(&folder, &["--simulate", &scenario]).await;
    let port = station.port;
    let mut client = client(port).await;
    camera_session(port).await;
    // The scenario times of the shots on the clock of this test.
    let (_, truth) = json_request(port, "GET", "/api/v1/simulator/truth", None).await;
    let (_, status) = json_request(port, "GET", "/api/v1/simulator", None).await;
    let (now, now_us) = (Instant::now(), status["now_us"].as_i64().expect("now"));
    let shots: Vec<Instant> = truth["shots"]
        .as_array()
        .expect("shots")
        .iter()
        .map(|shot| shot["t_us"].as_i64().expect("shot time") - now_us)
        .map(|after_us| now + Duration::from_micros(after_us.max(0).unsigned_abs()))
        .collect();
    next(&mut client, "shot.created").await;

    // Lock 1 ends 200 ms before a shot (the aim is on the target for more
    // than 1.6 s). Lock 2 starts 700 ms before a later shot. On a computer
    // with a high load the station can refuse a shot after a gap in the
    // frames, so each lock takes the next shot that is still ahead.
    let leads = [
        hold + Duration::from_millis(200),
        Duration::from_millis(700),
    ];
    for (index, lead) in leads.into_iter().enumerate() {
        let now = Instant::now();
        let start = shots
            .iter()
            .map(|shot| *shot - lead)
            .find(|start| *start > now)
            .expect("a later shot");
        time::sleep_until(start.into()).await;
        // The lock waits for a commit that runs. The shot of this commit is
        // not in the time of the lock.
        let held = lock(&folder);
        let locked = Instant::now();
        let transit = Duration::from_millis(100);
        time::sleep(transit).await;
        arrived(&mut client);
        time::sleep(hold - transit).await;
        let during = arrived(&mut client);
        drop(held);
        let aims = count(&during, "aim");
        // The counters tell where samples were lost: the simulated camera was
        // late (`driver_gaps`), the pipeline was slow, or the client waited.
        if aims <= fps as usize {
            let camera = diagnostics(port).await["camera"]["performance"].take();
            let counters: Vec<String> = [
                "captured",
                "processed",
                "pipeline_drops",
                "driver_gaps",
                "forward_overruns",
            ]
            .iter()
            .map(|name| format!("{name} {}", camera[name]))
            .collect();
            panic!(
                "lock {index}: {aims} aim messages, longest pause {} ms, camera: {}",
                longest_pause(&during, "aim").as_millis(),
                counters.join(", ")
            );
        }
        let early: Vec<Duration> = during
            .iter()
            .filter(|(_, message)| message["type"] == "shot.created")
            .map(|(at, _)| at.saturating_duration_since(locked))
            .collect();
        assert!(
            early.is_empty(),
            "lock {index}: shots {early:?} after the lock, which came {:?} late",
            locked.saturating_duration_since(start)
        );
        next(&mut client, "shot.created").await;
        // The 5 s window of the latency has the time of the lock.
        let doc = diagnostics(port).await;
        let p95 = doc["session"]["aim_latency_ms"]["p95"]
            .as_f64()
            .expect("latency");
        let wait_us = doc["session"]["history_wait_us"]["max_us"]
            .as_u64()
            .expect("wait");
        let overruns = &doc["camera"]["performance"]["forward_overruns"];
        let drops = &doc["camera"]["performance"]["pipeline_drops"];
        println!(
            "{fps} fps, lock {index} of {hold:?}: {aims} aim messages, p95 {p95:.2} ms, \
             overruns {overruns}, drops {drops}, largest commit {wait_us} us"
        );
        assert!(
            wait_us > (hold.as_micros() / 2) as u64,
            "the lock stops a commit: {wait_us}"
        );
        assert!(p95 <= limit_ms, "lock {index}: aim latency p95 {p95} ms");
        assert_eq!(*overruns, 0, "lock {index}");
    }
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// NFR-REL-001, "Crash during a slow commit".
#[tokio::test(flavor = "multi_thread")]
async fn nfr_rel_001_kill_during_a_slow_commit() {
    let _one = ONE_STATION.lock().await;
    let folder = folder("slow-commit-kill");
    let mut station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;
    let mut client = client(port).await;
    let id = camera_session(port).await;
    let shot = next(&mut client, "shot.created").await;
    // The lock starts when the shooter aims at shot 2.
    next(&mut client, "aim").await;
    time::sleep(Duration::from_millis(1500)).await;
    next(&mut client, "aim").await;
    let held = lock(&folder);
    let write = time::timeout(Duration::from_secs(5), async {
        loop {
            let outbox = diagnostics(port).await["session"]["history_outbox"].clone();
            if outbox["in_flight_us"].as_u64() > Some(100_000) {
                return outbox;
            }
        }
    });
    write.await.expect("a commit waits for the lock");
    time::sleep(Duration::from_secs(2)).await;
    let outbox = diagnostics(port).await["session"]["history_outbox"].clone();
    let in_flight_us = outbox["in_flight_us"].as_i64().expect("write");
    let last_aim = arrived(&mut client)
        .iter()
        .filter(|(_, m)| m["type"] == "aim")
        .filter_map(|(_, m)| m["t_us"].as_i64())
        .max();
    station.child.kill().expect("SIGKILL");
    station.child.wait().expect("exit");
    drop(held);

    let station = start(&folder, &[]).await;
    let path = format!("/api/v1/history/sessions/{id}");
    let (status, detail) = json_request(station.port, "GET", &path, None).await;
    assert_eq!(status, 200, "{detail}");
    assert_eq!(detail["snapshot"]["status"], "recovered");
    assert_eq!(
        detail["snapshot"]["shots"][0]["score_tenths"],
        shot["data"]["score_tenths"]
    );
    let connection = Connection::open(folder.join("oosst.db")).expect("library");
    let last_stored: i64 = connection
        .query_row(
            "SELECT max(c.t1_us) FROM stream_chunk c JOIN stream s ON s.id=c.stream_id
             WHERE s.session_id=?1 AND s.kind='aim.v1'",
            [&id],
            |row| row.get(0),
        )
        .expect("stored trace");
    let lost_us = last_aim.expect("aim during the commit") - last_stored;
    // 1 s, the commit in progress, and 200 ms for the commit before it and
    // for the time from the diagnostics to the kill.
    let limit_us = 1_000_000 + in_flight_us + 200_000;
    println!("lost {lost_us} us, commit in progress {in_flight_us} us");
    assert!(lost_us <= limit_us, "lost {lost_us} us, limit {limit_us}");
    let check: String = connection
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .expect("check");
    assert_eq!(check, "ok");
    drop(connection);
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
