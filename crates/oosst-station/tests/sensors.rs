//! The external sensors from the scenario to the library (FR-SEN-001 to
//! FR-SEN-008, FR-EXT-002). The simulated sensors go the way of a real
//! sensor: selection, thread, clock model, queue, session actor, live
//! channel and History.

mod common;
#[cfg(target_os = "linux")]
#[path = "common/threads.rs"]
mod threads;

use common::{http, json_request, start, Station};
use futures_util::{SinkExt, StreamExt};
use oosst_core::stream::{decode_uniform_chunk, ImuRecord};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tokio_tungstenite::tungstenite::Message;

const TARGET: &str = "issf_10m_air_pistol";
const SENSORS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/sensors_ap10.json"
);
const IMU: &str = "oosst-sim-imu";
const ALL: [&str; 4] = [
    "oosst-sim-hr",
    "oosst-sim-resp",
    IMU,
    "oosst-sim-trigger-force",
];

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-sensors-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    folder
}

/// A changed copy of the scenario with all sensors, with a small image: the
/// tests need the camera only for the shots.
fn scenario(folder: &Path, change: impl FnOnce(&mut Value)) -> String {
    let text = std::fs::read_to_string(SENSORS).expect("scenario");
    let mut value: Value = serde_json::from_str(&text).expect("json");
    value["fps"] = json!(50);
    value["resolution"] = json!([320, 240]);
    value["px_per_mm"] = json!(1.0);
    change(&mut value);
    let file = folder.join("scenario.json");
    std::fs::write(&file, value.to_string()).expect("scenario file");
    file.to_string_lossy().into_owned()
}

async fn ok(port: u16, method: &str, path: &str, body: Option<Value>) -> Value {
    let (status, answer) = json_request(port, method, path, body).await;
    assert!(
        (200..300).contains(&status),
        "{method} {path}: {status} {answer}"
    );
    answer
}

async fn status(port: u16, method: &str, id: &str) -> u16 {
    let path = format!("/api/v1/devices/sensors/{id}");
    json_request(port, method, &path, None).await.0
}

/// The sensor entries of the source list.
async fn sensors(port: u16) -> Vec<Value> {
    let sources = ok(port, "GET", "/api/v1/devices/sources", None).await;
    let list = sources.as_array().expect("list").iter();
    list.filter(|source| source["kind"] == "sensor")
        .cloned()
        .collect()
}

async fn sensor(port: u16, id: &str) -> Value {
    let list = sensors(port).await;
    let mut found = list.iter().filter(|s| s["devices"][0]["id"] == id);
    found.next().cloned().unwrap_or(Value::Null)
}

/// Turns the sensors on and selects `ids`.
async fn select(port: u16, ids: &[&str]) {
    let on = json!({"sensors": {"enabled": true}});
    ok(port, "PATCH", "/api/v1/settings/app", Some(on)).await;
    for id in ids {
        assert_eq!(status(port, "PUT", id).await, 204, "{id}");
    }
    for id in ids {
        until(port, "samples", id, |s| {
            s["sensor"]["streams"][0]["received"].as_u64() > Some(0)
        })
        .await;
    }
}

/// Reads the sensor `id` until `done`. A busy computer can be late.
async fn until(port: u16, what: &str, id: &str, done: impl Fn(&Value) -> bool) -> Value {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let sensor = sensor(port, id).await;
        if done(&sensor) {
            return sensor;
        }
        assert!(Instant::now() < end, "{what}: {sensor}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn new_session(port: u16) -> String {
    let body = json!({"title": "Sensors", "target_id": TARGET, "input_mode": "camera"});
    let session = ok(port, "POST", "/api/v1/session", Some(body)).await;
    session["session_id"].as_str().expect("id").to_owned()
}

async fn inject(port: u16, event: Value) {
    ok(port, "POST", "/api/v1/simulator/events", Some(event)).await;
}

/// The stored stream `kind` of a session, and the times of its samples.
async fn stored_imu(port: u16, id: &str) -> (Value, Vec<i64>) {
    let path = format!("/api/v1/sessions/{id}/streams");
    let streams = ok(port, "GET", &path, None).await;
    let mut list = streams.as_array().expect("streams").iter();
    let stream = list
        .find(|stream| stream["kind"] == "imu.v1")
        .unwrap_or_else(|| panic!("no imu.v1: {streams}"))
        .clone();
    let path = format!("{path}/{}/chunks", stream["id"].as_str().expect("id"));
    let (status, body) = http(port, "GET", &path, None).await.expect("chunks");
    assert_eq!(status, 200);
    let mut times = Vec::new();
    let mut rest = body.as_slice();
    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        let (chunk, next) = after.split_at(u32::from_le_bytes(*length) as usize);
        let rows = decode_uniform_chunk::<ImuRecord>(chunk, 1_000.0).expect("imu.v1 chunk");
        times.extend(rows.iter().map(|row| row.t_us));
        rest = next;
    }
    (stream, times)
}

fn end(station: Station, folder: &Path) {
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-SEN-002, FR-EXT-002, FR-SEN-006: off by default without a thread and
/// without a source; then the way of a selection, over a restart.
#[tokio::test]
async fn fr_sen_002_fr_ext_002_the_user_selects_a_simulated_sensor() {
    let folder = folder("select");
    let scenario = scenario(&folder, |_| {});
    let args = ["--simulate", scenario.as_str()];
    let station = start(&folder, &args).await;
    let port = station.port;
    assert_eq!(sensors(port).await, Vec::<Value>::new());
    assert_eq!(status(port, "PUT", IMU).await, 409);
    let ways = ok(port, "GET", "/api/v1/devices/sensors", None).await;
    assert_eq!(ways, json!({"enabled": false, "transports": ["simulator"]}));
    #[cfg(target_os = "linux")]
    let threads = |station: &Station| {
        let names = threads::thread_names(station.child.id());
        let own = names.iter().filter(|name| threads::kind(name) == "sensor");
        own.count()
    };
    #[cfg(target_os = "linux")]
    assert_eq!(threads(&station), 0);

    let on = json!({"sensors": {"enabled": true}});
    ok(port, "PATCH", "/api/v1/settings/app", Some(on)).await;
    let list = sensors(port).await;
    let ids: Vec<&str> = list
        .iter()
        .filter_map(|s| s["devices"][0]["id"].as_str())
        .collect();
    assert_eq!(ids, ALL);
    assert!(list.iter().all(|s| s["sensor"]["selected"] == false));
    let imu = &list[2];
    assert_eq!(imu["devices"][0]["transport"], "simulator", "{imu}");
    assert_eq!(imu["devices"][0]["capabilities"], json!(["imu.v1"]));
    assert_eq!(imu["streams"][0]["kind"]["id"], "imu.v1", "{imu}");
    assert_eq!(imu["streams"][0]["rate_hz"], 1000.0, "{imu}");
    #[cfg(target_os = "linux")]
    assert_eq!(threads(&station), 0, "no sensor is selected");

    assert_eq!(status(port, "PUT", "unknown").await, 404);
    select(port, &[IMU]).await;
    #[cfg(target_os = "linux")]
    assert_eq!(threads(&station), 1);
    drop(station);

    // The station opens the sensor again after a restart.
    let station = start(&folder, &args).await;
    let port = station.port;
    let open = until(port, "restart", IMU, |s| s["status"]["connected"] == true).await;
    assert_eq!(open["sensor"]["selected"], true, "{open}");
    assert_eq!(open["sensor"]["number"], 1, "{open}");
    assert_eq!(status(port, "DELETE", IMU).await, 204);
    assert_eq!(status(port, "DELETE", IMU).await, 404);
    assert_eq!(sensor(port, IMU).await["sensor"]["selected"], false);
    #[cfg(target_os = "linux")]
    assert_eq!(threads(&station), 0);
    end(station, &folder);
}

/// FR-SEN-006: a selected sensor that is off gives `warn`, and a session
/// can start. The diagnostics and the bundle have no value and no id.
#[tokio::test]
async fn fr_sen_006_a_lost_sensor_warns_and_the_diagnostics_are_anonymous() {
    let folder = folder("status");
    let scenario = scenario(&folder, |_| {});
    let station = start(&folder, &["--simulate", &scenario]).await;
    let port = station.port;
    let readiness = format!("/api/v1/readiness?target_id={TARGET}");
    let ready = ok(port, "GET", &readiness, None).await;
    assert_eq!(ready["sensors"], Value::Null, "{ready}");
    select(port, &ALL).await;
    let ready = ok(port, "GET", &readiness, None).await;
    assert_eq!(ready["sensors"]["status"], "ok", "{ready}");
    let lost = json!({"type": "sensor_disconnect", "t_s": 0, "duration_s": 600, "sensor": "imu"});
    inject(port, lost).await;
    until(port, "the loss", IMU, |s| s["status"]["connected"] == false).await;
    let ready = ok(port, "GET", &readiness, None).await;
    assert_eq!(ready["sensors"]["status"], "warn", "{ready}");
    let devices = ready["sensors"]["devices"].as_array().expect("devices");
    let imu = devices.iter().find(|d| d["name"] == "Simulated IMU");
    let imu = imu.unwrap_or_else(|| panic!("{ready}"));
    assert_eq!(imu["connected"], false, "{imu}");
    assert!(imu["error"].as_str().is_some_and(|e| !e.is_empty()));
    new_session(port).await;
    until(port, "the residual", ALL[3], |s| {
        s["sensor"]["clock"]["residual_us"].is_number()
    })
    .await;

    let document = ok(port, "GET", "/api/v1/diagnostics", None).await;
    let devices = document["sensors"]["devices"].as_array().expect("devices");
    assert_eq!(devices.len(), 4, "{}", document["sensors"]);
    let force = devices
        .iter()
        .find(|d| d["streams"][0]["kind"] == "trigger.force.v1")
        .expect("force");
    for counter in ["received", "lost", "refused"] {
        assert!(force["streams"][0][counter].is_u64(), "{force}");
    }
    assert!(force["clock"]["residual_us"].is_number(), "{force}");
    let heart = devices
        .iter()
        .find(|d| d["streams"][0]["kind"] == "hr.bpm.v1")
        .expect("heart rate");
    assert_eq!(heart["streams"][0]["received"], Value::Null, "{heart}");
    let text = document["sensors"].to_string();
    assert!(
        !text.contains("oosst-sim") && !text.contains("bpm\":"),
        "{text}"
    );
    let (status, bundle) = http(port, "GET", "/api/v1/diagnostics/bundle", None)
        .await
        .expect("bundle");
    assert_eq!(status, 200);
    assert!(!bundle.is_empty());
    end(station, &folder);
}

/// Reads the binary frames of the IMU channel until `end`. Returns the
/// numbers of the frames, their modes and the number of lost samples.
async fn follow_imu(port: u16, end: Instant) -> (Vec<u64>, Vec<u8>, u64) {
    let url = format!("ws://127.0.0.1:{port}/api/v1/ws");
    let (mut socket, _) = tokio_tungstenite::connect_async(url).await.expect("socket");
    let hello = json!({"type": "hello", "data": {"protocol": "oosst.v1", "client_id": "sensors",
        "client_name": "Sensors", "want": ["sensor.imu.v1"]}});
    socket
        .send(Message::text(hello.to_string()))
        .await
        .expect("hello");
    let (mut numbers, mut modes, mut lost) = (Vec::new(), Vec::new(), 0);
    while let Ok(Some(Ok(message))) = tokio::time::timeout_at(end.into(), socket.next()).await {
        match message {
            Message::Text(text) => {
                let text: Value = serde_json::from_str(text.as_str()).expect("json");
                assert_ne!(text["type"], "gap", "{text}");
                if text["type"] == "welcome" {
                    let code = &text["data"]["binary_codes"]["sensor.imu.v1"];
                    assert_eq!(*code, 0x12, "{text}");
                }
            }
            Message::Binary(frame) => {
                assert_eq!(frame[..2], [0x12, 1]);
                numbers.push(u64::from_le_bytes(frame[4..12].try_into().expect("seq")));
                modes.push(frame[12]);
                lost += u64::from(u32::from_le_bytes(frame[16..20].try_into().expect("lost")));
            }
            _ => {}
        }
    }
    (numbers, modes, lost)
}

/// FR-SEN-004, FR-SEN-005: a session of 60 s with an IMU at 1000 Hz stores
/// each sample, and a client gets each frame of the reduced view.
#[tokio::test(flavor = "multi_thread")]
async fn fr_sen_004_a_session_of_60_s_stores_60_000_imu_samples() {
    let folder = folder("stored");
    let scenario = scenario(&folder, |_| {});
    let station = start(&folder, &["--simulate", &scenario]).await;
    let port = station.port;
    select(port, &ALL).await;
    let id = new_session(port).await;
    let live = follow_imu(port, Instant::now() + Duration::from_millis(60_500)).await;
    let end_session = json!({"name": "session.end"});
    ok(port, "POST", "/api/v1/session/action", Some(end_session)).await;

    let (stream, times) = stored_imu(port, &id).await;
    let minute = times.iter().filter(|t| (0..60_000_000).contains(*t));
    let count = minute.count();
    eprintln!("{count} samples in 60 s, {stream}");
    assert!((59_980..=60_020).contains(&count), "{count}: {stream}");
    assert!(times.windows(2).all(|pair| pair[0] < pair[1]));
    for key in ["acc_lsb_per_g", "gyro_lsb_per_dps"] {
        assert!(stream["meta"][key].as_f64() > Some(0.0), "{stream}");
    }
    assert_eq!(stream["meta"]["lost_samples"].as_u64().unwrap_or(0), 0);
    assert_eq!(stream["clock"]["method"], "round_trip", "{stream}");
    let segments = stream["clock"]["segments"].as_array().map_or(0, Vec::len);
    assert!(segments >= 1, "{stream}");
    let path = format!("/api/v1/sessions/{id}/streams");
    let streams = ok(port, "GET", &path, None).await;
    for kind in [
        "hr.bpm.v1",
        "hr.rr.v1",
        "resp.v1",
        "resp.rate.v1",
        "trigger.force.v1",
    ] {
        let list = streams.as_array().expect("streams");
        let found = list.iter().filter(|stream| stream["kind"] == kind).count();
        assert_eq!(found, 1, "{kind}: {streams}");
    }

    let (numbers, modes, lost) = live;
    assert!(numbers.len() > 600, "{} frames", numbers.len());
    assert!(numbers.windows(2).all(|pair| pair[1] == pair[0] + 1));
    assert!(modes.iter().all(|mode| *mode == 1));
    assert_eq!(lost, 0);
    end(station, &folder);
}

/// FR-SEN-004: a kill after 30 s loses at most the last second.
#[tokio::test]
async fn fr_sen_004_a_crash_loses_at_most_one_second() {
    let folder = folder("crash");
    let scenario = scenario(&folder, |_| {});
    let args = ["--simulate", scenario.as_str()];
    let mut station = start(&folder, &args).await;
    select(station.port, &[IMU]).await;
    let id = new_session(station.port).await;
    tokio::time::sleep(Duration::from_secs(30)).await;
    let state = ok(station.port, "GET", "/api/v1/diagnostics", None).await;
    station.child.kill().expect("kill");
    station.child.wait().expect("exit");
    let station = start(&folder, &args).await;
    let (stream, times) = stored_imu(station.port, &id).await;
    let last_us = *times.last().expect("samples");
    eprintln!("stored up to {last_us} µs");
    // The scenario of the requirement has commits below 100 ms.
    let commit = &state["history"]["write_phases_us"]["commit"]["max_us"];
    assert!(
        last_us >= 29_000_000 || commit.as_u64() > Some(100_000),
        "{last_us}, commit {commit}: {stream}"
    );
    end(station, &folder);
}

/// FR-SEN-001: the IMU disconnects for 3 s in a session with 10 shots. The
/// session has the 10 shots and the camera loses no frame.
#[tokio::test(flavor = "multi_thread")]
async fn fr_sen_001_a_sensor_disconnect_does_not_disturb_the_shots() {
    let folder = folder("disconnect");
    let scenario = scenario(&folder, |value| {
        // A shot each 4.5 s. Between two shots the aim leaves the target.
        let path = (0..10).flat_map(|shot| {
            let t_s = 4.5 * f64::from(shot);
            [(0.5, 1), (2.5, 1), (3.0, -300), (4.0, -300)]
                .map(|(at, y)| json!({"t_s": t_s + at, "x_mm": 1, "y_mm": y}))
        });
        let shots = (0..10).map(|shot| json!({"t_s": 4.5 * f64::from(shot) + 2.0}));
        value["script"] =
            json!({"path": path.collect::<Vec<_>>(), "shots": shots.collect::<Vec<_>>()});
        value["shots"] = json!({"count": 10, "fire_mode": "air"});
        value["duration_s"] = json!(60);
    });
    let station = start(&folder, &["--simulate", &scenario]).await;
    let port = station.port;
    select(port, &ALL).await;
    let id = new_session(port).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let drops = |document: &Value| {
        let camera = &document["camera"]["performance"];
        let of = |key: &str| {
            camera[key]
                .as_u64()
                .unwrap_or_else(|| panic!("{key}: {camera}"))
        };
        (of("pipeline_drops"), of("backpressure_drops"))
    };
    let before = drops(&ok(port, "GET", "/api/v1/diagnostics", None).await);
    inject(
        port,
        json!({"type": "sensor_disconnect", "t_s": 0.1, "duration_s": 3, "sensor": "imu"}),
    )
    .await;
    let fault_end = Instant::now() + Duration::from_millis(3_100);
    until(port, "the loss", IMU, |s| s["status"]["connected"] == false).await;
    until(port, "the return", IMU, |s| {
        s["status"]["connected"] == true
    })
    .await;
    let back = Instant::now().saturating_duration_since(fault_end);
    eprintln!("open {back:?} after the return");
    assert!(back < Duration::from_secs(2), "{back:?}");

    let limit = Instant::now() + Duration::from_secs(60);
    loop {
        let session = ok(port, "GET", "/api/v1/session", None).await;
        if session["shots"].as_array().map_or(0, Vec::len) >= 10 {
            break;
        }
        assert!(
            Instant::now() < limit,
            "not 10 shots: {}",
            common::camera_context(port).await
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let after = ok(port, "GET", "/api/v1/diagnostics", None).await;
    assert_eq!(drops(&after), before, "{}", after["camera"]["performance"]);
    let (_, times) = stored_imu(port, &id).await;
    let gap = times.windows(2).map(|pair| pair[1] - pair[0]).max();
    assert!(gap >= Some(3_000_000), "the gap of the disconnect: {gap:?}");
    end(station, &folder);
}

/// FR-SET-009 "Restore with selected sensors": the station uses the sensors
/// of the restored library at once, and not only after its next start.
#[tokio::test]
async fn fr_set_009_a_restore_selects_the_sensors_of_the_backup() {
    let folder = folder("restore");
    let station = start(&folder, &["--simulate", &scenario(&folder, |_| {})]).await;
    let port = station.port;
    select(port, &["oosst-sim-hr"]).await;
    let backup = ok(port, "POST", "/api/v1/data/backup", None).await;
    assert_eq!(status(port, "DELETE", "oosst-sim-hr").await, 204);
    select(port, &[IMU]).await;

    let name = json!({"name": backup["name"]});
    ok(port, "POST", "/api/v1/data/restore", Some(name)).await;
    assert_eq!(sensor(port, IMU).await["sensor"]["selected"], false);
    until(port, "samples", "oosst-sim-hr", |sensor| {
        sensor["sensor"]["selected"] == true
            && sensor["sensor"]["streams"][0]["received"].as_u64() > Some(0)
    })
    .await;
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}
