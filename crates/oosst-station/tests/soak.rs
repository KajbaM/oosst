//! Soak test (docs/19 §2.7, docs/20 M4 and M9): a long simulated camera
//! session at 250 fps (`OOSST_SOAK_FPS`) with two connected clients. Resident memory grows by
//! less than 50 MB and stays at most 300 MB (NFR-PERF-004), the pipeline
//! drops no frame, and the aim latency does not accumulate (p95 at the end
//! ≤ 1.1 × p95 at the start). In a release build the aim latency p95 is at
//! most 25 ms plus one frame period (NFR-LAT-001).
//!
//! The memory growth counts from the end of a memory warm-up of 600 s
//! (`OOSST_SOAK_WARMUP_SECONDS`, at most a quarter of the soak), when the
//! bounded replay rings of the hub are full (NFR-REL-002, OpenSpec change
//! `soak-warmup-baseline`). The latency start value is read after 60 s.
//!
//! The simulated camera plays a frame loop of 1 s (`OOSST_SOAK_FRAME_LOOP`
//! frames, default the frame rate; 0 renders each frame), so the soak
//! measures the station and not the render workers of the simulator
//! (`soak-frame-loop`, project owner 2026-12-20).
//!
//! `nfr_perf_010_real_camera_soak_has_no_pipeline_drops` runs the same
//! checks with a real camera (`OOSST_SOAK_CAMERA`, `OOSST_SOAK_CAMERA_MODE`),
//! the acceptance test of NFR-PERF-010 on a Raspberry Pi 4.
//!
//! `OOSST_SOAK_CPU_LOAD` starts this number of busy threads at the normal
//! priority for the soak. It takes the place of other programs of the
//! computer (NFR-PERF-011), for example a virus scan.
//!
//! `OOSST_SOAK_SENSORS=1` runs the soak with all simulated sensors
//! (FR-SEN-001, `sensor-streams`): the same limits apply, no sensor queue
//! drops a batch, and the first client also reads the sensor channels.
//! Compare its aim latency and drops with a soak without sensors.
//!
//! The test is ignored in the normal run. The duration is
//! `OOSST_SOAK_SECONDS` (default 1800 s, the docs/20 M4 soak that runs by
//! hand; the nightly run sets 7200 s). Run it in release mode:
//! `OOSST_SOAK_SECONDS=7200 cargo test --release -p oosst-station --test soak -- --ignored`.

mod common;
#[path = "common/memory.rs"]
mod memory;
#[cfg(target_os = "linux")]
#[path = "common/threads.rs"]
mod threads;

use common::{json_request, start};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::Message;

/// The target of the soak session.
const TARGET: &str = "issf_10m_air_pistol";

const BASE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);
/// The scenario with all simulated sensors (docs/19 §4.6).
const SENSORS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/sensors_ap10.json"
);
/// The ids of the simulated sensors.
const SENSOR_IDS: [&str; 4] = [
    "oosst-sim-hr",
    "oosst-sim-resp",
    "oosst-sim-imu",
    "oosst-sim-trigger-force",
];
/// Growth limit of the resident memory (docs/19 §2.7).
const RSS_GROWTH_LIMIT_KB: u64 = 50 * 1024;
/// Resident memory limit in steady state (NFR-PERF-004).
const RSS_LIMIT_KB: u64 = 300 * 1024;
/// Frame rate of the soak (docs/19 §2.7). The Nightly workflow sets
/// `OOSST_SOAK_FPS` to a lower rate, because its runner cannot render the
/// simulated camera at 250 fps (project owner, 2026-12-11).
const SOAK_FPS: u32 = 250;

/// The frame rate of the soak: `OOSST_SOAK_FPS`, else [`SOAK_FPS`].
fn soak_fps() -> u32 {
    std::env::var("OOSST_SOAK_FPS")
        .ok()
        .and_then(|value| value.parse().ok())
        .filter(|fps| *fps > 0)
        .unwrap_or(SOAK_FPS)
}

/// The pixel format of the simulated camera: `OOSST_SOAK_FORMAT` (for
/// example `YUYV`, NFR-PERF-010), else the format of the base scenario.
fn soak_format() -> Option<String> {
    std::env::var("OOSST_SOAK_FORMAT")
        .ok()
        .filter(|format| !format.is_empty())
}

/// The frames of the frame loop: `OOSST_SOAK_FRAME_LOOP`, else 1 s of
/// frames, at most the scenario limit. 0: no loop.
fn soak_frame_loop(fps: u32) -> u32 {
    std::env::var("OOSST_SOAK_FRAME_LOOP")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(fps)
        .min(oosst_core::simulator::scenario::MAX_FRAME_LOOP)
}

/// Aim latency limit (NFR-LAT-001): 25 ms plus one frame period for the
/// spike look-ahead, 29 ms at 250 fps.
fn aim_latency_p95_limit_ms(fps: u32) -> f64 {
    25.0 + 1000.0 / f64::from(fps)
}

fn folder() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-soak-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    folder
}

/// The shot count, the aim latency p95 and the p95 of its stages in a
/// diagnostics document (NFR-REL-002, `shot-work-flat` design D1). Then the
/// largest History write and the largest actor wait for a commit, in the
/// last 5 s and since start, and the `snapshot_json` bytes
/// (`history-write-timing`), the camera samples lost before the actor and
/// the write outbox (`history-write-outbox`).
fn latency_line(doc: &Value) -> String {
    let session = &doc["session"];
    let p95 = |value: &Value| value["p95"].as_f64().unwrap_or(f64::NAN);
    let stages = &session["aim_latency_stages_ms"];
    let largest = |value: &Value| {
        format!(
            "5 s {} µs ({}), start {} µs ({})",
            value["window_max_us"], value["window_max_kind"], value["max_us"], value["max_kind"]
        )
    };
    format!(
        "shots {}: aim latency p95 {:.2} ms; stage p95: frame to vision {:.3}, vision to actor {:.3}, in actor {:.3} ms; history write: {}; actor commit wait: {}; snapshot_json {} bytes; forward overruns {}; longest frame wait {} µs (vision priority raised: {}); outbox {}; {}",
        session["shots"],
        p95(&session["aim_latency_ms"]),
        p95(&stages["frame_to_vision"]),
        p95(&stages["vision_to_actor"]),
        p95(&stages["in_actor"]),
        largest(&doc["history"]["write_us"]),
        largest(&session["history_wait_us"]),
        doc["history"]["snapshot_json_bytes"],
        doc["camera"]["performance"]["forward_overruns"],
        doc["camera"]["performance"]["max_queue_wait_us"],
        doc["camera"]["performance"]["vision_priority_raised"],
        session["history_outbox"],
        write_cost_line(&doc["history"])
    )
}

/// The largest value of each write phase in the last 5 s and since start,
/// the WAL checkpoints and the file sizes (`windows-write-cost` design D4).
fn write_cost_line(history: &Value) -> String {
    let phase = |name: &str| {
        let value = &history["write_phases_us"][name];
        format!(
            "{name} {} µs ({}), start {} µs ({})",
            value["window_max_us"], value["window_max_kind"], value["max_us"], value["max_kind"]
        )
    };
    let checkpoints = &history["checkpoints"];
    format!(
        "write phases (5 s, since start): {}; {}; {}; checkpoints {} (failed {}), last {} of {} WAL pages, WAL pages {}; library {} bytes, WAL {} bytes",
        phase("statements"),
        phase("commit"),
        phase("checkpoint"),
        checkpoints["count"],
        checkpoints["failed"],
        checkpoints["last_checkpointed_pages"],
        checkpoints["last_wal_pages"],
        checkpoints["wal_pages"],
        history["size_bytes"],
        history["wal_bytes"]
    )
}

/// Busy threads at the normal priority (`OOSST_SOAK_CPU_LOAD`, default 0).
/// They stop at the drop.
struct CpuLoad(Arc<std::sync::atomic::AtomicBool>);

impl CpuLoad {
    fn start() -> Self {
        let threads: u32 = std::env::var("OOSST_SOAK_CPU_LOAD")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        for index in 0..threads {
            let stop = Arc::clone(&stop);
            std::thread::Builder::new()
                .name(format!("load-{index}"))
                .spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        std::hint::spin_loop();
                    }
                })
                .expect("load thread");
        }
        if threads > 0 {
            eprintln!("soak: CPU load of {threads} busy threads");
        }
        Self(stop)
    }
}

impl Drop for CpuLoad {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// The largest aim latency p95 at the end of a soak, ms: 1.1 × the p95 at
/// the start, but at least the p95 at the start + 1 ms (docs/19 §2.7,
/// NFR-REL-002, `soak-drift-floor`, project owner 2026-12-22). Reason: at a
/// p95 of 2 to 3 ms, the 5 s samples of one run move by 0.2 to 0.6 ms
/// without a trend.
fn drift_limit_ms(p95_start: f64) -> f64 {
    (p95_start * 1.1).max(p95_start + 1.0)
}

/// NFR-REL-002 (`soak-drift-floor`): the floor of 1 ms applies to a small
/// start value, and the factor 1.1 to a start value above 10 ms.
#[test]
fn nfr_rel_002_drift_limit_has_a_floor_of_1_ms() {
    for (start, limit) in [(2.33, 3.33), (2.77, 3.77), (10.0, 11.0), (20.0, 22.0)] {
        assert!((drift_limit_ms(start) - limit).abs() < 1e-9, "{start}");
    }
    // The failures of 2026-12-22 pass, a real trend does not.
    assert!(2.56 <= drift_limit_ms(2.33));
    assert!(2.04 <= drift_limit_ms(1.81));
    assert!(7.12 > drift_limit_ms(2.68));
}

/// True for the soak with all simulated sensors (`OOSST_SOAK_SENSORS=1`).
fn soak_sensors() -> bool {
    std::env::var("OOSST_SOAK_SENSORS").is_ok_and(|value| value == "1")
}

/// Turns the simulated sensors on and selects each one (FR-SEN-002).
async fn select_sensors(port: u16) {
    let on = json!({"sensors": {"enabled": true}});
    let (status, body) = json_request(port, "PATCH", "/api/v1/settings/app", Some(on)).await;
    assert_eq!(status, 200, "{body}");
    for id in SENSOR_IDS {
        let path = format!("/api/v1/devices/sensors/{id}");
        let (status, body) = json_request(port, "PUT", &path, None).await;
        assert_eq!(status, 204, "{id}: {body}");
    }
    eprintln!("soak: with all simulated sensors");
}

/// The sensors at the end of a soak (FR-SEN-001): each one is connected,
/// and the queues dropped no batch. Prints the counters.
fn check_sensors(doc: &Value) {
    let devices = doc["sensors"]["devices"].as_array().expect("sensors");
    eprintln!("soak sensors: {}", doc["sensors"]);
    assert_eq!(devices.len(), SENSOR_IDS.len(), "{}", doc["sensors"]);
    for device in devices {
        assert_eq!(device["connected"], true, "{device}");
        assert_eq!(device["losses"], 0, "{device}");
        for stream in device["streams"].as_array().expect("streams") {
            assert_eq!(stream["dropped_batches"], 0, "{device}");
        }
    }
}

/// The base scenario at `fps`, long enough for the soak.
fn scenario(folder: &std::path::Path, seconds: u64, fps: u32, frame_loop: u32) -> String {
    let mut value: Value =
        serde_json::from_str(&std::fs::read_to_string(BASE).expect("scenario")).expect("json");
    value["fps"] = json!(fps);
    if let Some(format) = soak_format() {
        value["format"] = json!(format);
    }
    value["duration_s"] = json!(seconds + 180);
    value["shots"]["count"] = json!(seconds / 8 + 20);
    value["camera"]["frame_loop"] = json!(frame_loop);
    if soak_sensors() {
        let text = std::fs::read_to_string(SENSORS).expect("sensor scenario");
        let sensors: Value = serde_json::from_str(&text).expect("json");
        value["sensors"] = sensors["sensors"].clone();
    }
    let path = folder.join("soak.json");
    std::fs::write(&path, value.to_string()).expect("write scenario");
    path.to_string_lossy().into_owned()
}

/// The resident memory of the station in kB: `VmRSS` on Linux, the
/// working set on Windows. On Windows the log also shows the private
/// bytes (`windows-soak`). Panics when the measurement fails (A10).
fn rss_kb(pid: u32, label: &str) -> u64 {
    let memory = memory::memory(pid);
    if let Some(private_kb) = memory.private_kb {
        eprintln!(
            "soak: memory {label}: working set {} kB, private bytes {private_kb} kB",
            memory.resident_kb
        );
    }
    memory.resident_kb
}

/// A diagnostics document with an aim latency p95, and the p95. A 5 s
/// window without aim points (for example during a shot) has no p95; then
/// the soak samples again, at most 6 times with 5 s between them. Without
/// this, a missing p95 at the end compared as 0 ms and the drift check
/// passed without data.
async fn latency_sample(port: u16) -> (Value, f64) {
    let mut doc = diagnostics(port).await;
    for _ in 0..6 {
        if let Some(p95) = doc["session"]["aim_latency_ms"]["p95"].as_f64() {
            return (doc, p95);
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
        doc = diagnostics(port).await;
    }
    let p95 = doc["session"]["aim_latency_ms"]["p95"]
        .as_f64()
        .unwrap_or_else(|| {
            panic!(
                "no aim latency p95 in 30 s (a real-camera soak needs the target card in view): {}",
                latency_line(&doc)
            )
        });
    (doc, p95)
}

/// The late camera frames: the frames that the simulated camera skipped,
/// or the driver sequence gaps of a real camera.
async fn late_frames(port: u16, simulated: bool, doc: &Value) -> u64 {
    if simulated {
        let (_, simulator) = json_request(port, "GET", "/api/v1/simulator", None).await;
        simulator["camera"]["frames_late"].as_u64().unwrap_or(0)
    } else {
        doc["camera"]["performance"]["driver_gaps"]
            .as_u64()
            .unwrap_or(0)
    }
}

async fn diagnostics(port: u16) -> Value {
    let (status, doc) = json_request(port, "GET", "/api/v1/diagnostics", None).await;
    assert_eq!(status, 200, "{doc}");
    doc
}

/// A client that reads every message and counts the aim samples and gaps.
async fn client(port: u16, name: &str, want: &[&str], aims: Arc<AtomicU64>, gaps: Arc<AtomicU64>) {
    let url = format!("ws://127.0.0.1:{port}/api/v1/ws");
    let (mut socket, _) = tokio_tungstenite::connect_async(url)
        .await
        .expect("websocket");
    let hello = json!({"type": "hello", "data": {"protocol": "oosst.v1", "client_id": name,
        "client_name": name, "want": want, "aim_encoding": "json", "spike_delay": false}});
    socket
        .send(Message::text(hello.to_string()))
        .await
        .expect("hello");
    tokio::spawn(async move {
        while let Some(Ok(message)) = socket.next().await {
            let Message::Text(text) = message else {
                continue;
            };
            let kind = serde_json::from_str::<Value>(text.as_str())
                .ok()
                .and_then(|value| value["type"].as_str().map(str::to_owned));
            match kind.as_deref() {
                Some("aim") => {
                    aims.fetch_add(1, Ordering::Relaxed);
                }
                Some("gap") => {
                    gaps.fetch_add(1, Ordering::Relaxed);
                }
                _ => {}
            }
        }
    });
}

/// The frame source of a soak.
enum Source {
    /// The simulated camera with a frame loop of this many frames.
    Simulated { frame_loop: u32 },
    /// A real camera (NFR-PERF-010): the device id and the mode.
    Camera { device: String, mode: Value },
}

/// The soak duration: `OOSST_SOAK_SECONDS`, default 1800 s.
fn soak_seconds() -> u64 {
    std::env::var("OOSST_SOAK_SECONDS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(1800)
}

/// Writes the camera settings of the soak folder with the camera
/// `device` and a scale lock for the soak target. A camera session needs
/// the lock, and the camera of a soak need not see a target: the soak
/// measures the pipeline, not the score (NFR-PERF-010).
fn write_calibration(folder: &std::path::Path, device: &str, mode: &Value) {
    let width = mode["width"].as_u64().unwrap_or(640);
    let height = mode["height"].as_u64().unwrap_or(480);
    #[allow(clippy::cast_precision_loss)] // A frame width is far below 2^52.
    let px_per_mm = width as f64 / 200.0;
    let settings = json!({
        "schema_version": 1,
        "selected_device_id": device,
        "calibrations": {
            format!("{device}|{TARGET}"): {
                "target_id": TARGET,
                "px_per_nominal_mm": px_per_mm,
                "image_width": width,
                "image_height": height,
                "zero_x_mm": 0.0,
                "zero_y_mm": 0.0,
            }
        }
    });
    std::fs::write(
        folder.join("station-settings.json"),
        serde_json::to_vec_pretty(&settings).expect("settings json"),
    )
    .expect("write the camera settings");
}

/// A camera mode from `OOSST_SOAK_CAMERA_MODE`, for example
/// `YUYV 640x480 100`: the mode body of `PUT /api/v1/devices/cameras/{id}/mode`
/// and the frame rate.
fn camera_mode(text: &str) -> (Value, u32) {
    let parts: Vec<&str> = text.split_whitespace().collect();
    let [fourcc, size, fps] = parts[..] else {
        panic!("OOSST_SOAK_CAMERA_MODE is not `FOURCC WIDTHxHEIGHT FPS`: {text}");
    };
    let (width, height) = size
        .split_once('x')
        .and_then(|(width, height)| Some((width.parse::<u32>().ok()?, height.parse::<u32>().ok()?)))
        .unwrap_or_else(|| panic!("bad size in OOSST_SOAK_CAMERA_MODE: {size}"));
    let fps: u32 = fps
        .parse()
        .unwrap_or_else(|_| panic!("bad frame rate in OOSST_SOAK_CAMERA_MODE: {fps}"));
    let mode = json!({"fourcc": fourcc, "width": width, "height": height,
        "interval_numerator": 1, "interval_denominator": fps});
    (mode, fps)
}

#[tokio::test]
#[ignore = "soak; run in release with OOSST_SOAK_SECONDS"]
async fn nfr_rel_002_soak_memory_drops_and_latency_stay_bounded() {
    let fps = soak_fps();
    soak(
        soak_seconds(),
        fps,
        Source::Simulated {
            frame_loop: soak_frame_loop(fps),
        },
    )
    .await;
}

/// NFR-PERF-010 acceptance (project owner, 2026-12-20): the same soak with
/// a real camera, `OOSST_SOAK_CAMERA` (a device id of
/// `GET /api/v1/devices/cameras`) in `OOSST_SOAK_CAMERA_MODE`. Put a
/// target in front of the camera, so the aim latency has samples. Without
/// `OOSST_SOAK_CAMERA` the test prints that it did not run and passes.
#[tokio::test]
#[ignore = "soak with a real camera; set OOSST_SOAK_CAMERA and OOSST_SOAK_CAMERA_MODE"]
async fn nfr_perf_010_real_camera_soak_has_no_pipeline_drops() {
    let Ok(device) = std::env::var("OOSST_SOAK_CAMERA") else {
        eprintln!("soak: not run, OOSST_SOAK_CAMERA is not set (NFR-PERF-010)");
        return;
    };
    let text =
        std::env::var("OOSST_SOAK_CAMERA_MODE").unwrap_or_else(|_| "MJPG 640x480 60".to_owned());
    let (mode, fps) = camera_mode(&text);
    soak(soak_seconds(), fps, Source::Camera { device, mode }).await;
}

/// The soak: a session with two clients for `seconds` at `fps` from
/// `source`, then the checks of docs/19 §2.7.
async fn soak(seconds: u64, fps: u32, source: Source) {
    let folder = folder();
    let station = match &source {
        Source::Simulated { frame_loop } => {
            eprintln!(
                "soak: {seconds} s at {fps} fps, format {}, frame loop {frame_loop} frames",
                soak_format().unwrap_or_else(|| "of the scenario".to_owned())
            );
            start(
                &folder,
                &["--simulate", &scenario(&folder, seconds, fps, *frame_loop)],
            )
            .await
        }
        Source::Camera { device, mode } => {
            eprintln!("soak: {seconds} s with camera {device} in {mode}");
            write_calibration(&folder, device, mode);
            let station = start(&folder, &[]).await;
            let body = json!({"device_id": device});
            let (status, answer) =
                json_request(station.port, "PUT", "/api/v1/settings/camera", Some(body)).await;
            assert_eq!(status, 200, "select the camera: {answer}");
            let path = format!("/api/v1/devices/cameras/{device}/mode");
            let (status, answer) =
                json_request(station.port, "PUT", &path, Some(mode.clone())).await;
            assert_eq!(status, 200, "set the mode: {answer}");
            eprintln!("soak: camera mode {answer}");
            station
        }
    };
    let simulated = matches!(source, Source::Simulated { .. });
    let port = station.port;
    let pid = station.child.id();
    let sensors = simulated && soak_sensors();
    if sensors {
        select_sensors(port).await;
    }
    let body = json!({"title": "Soak", "target_id": TARGET, "input_mode": "camera"});
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    let counters: Vec<(Arc<AtomicU64>, Arc<AtomicU64>)> =
        (0..2).map(|_| (Arc::default(), Arc::default())).collect();
    for (index, (aims, gaps)) in counters.iter().enumerate() {
        let mut want = vec!["aim", "shot"];
        if sensors && index == 0 {
            want.extend([
                "sensor.imu.v1",
                "sensor.trigger.force.v1",
                "sensor.hr.bpm.v1",
            ]);
        }
        client(
            port,
            &format!("soak-{index}"),
            &want,
            Arc::clone(aims),
            Arc::clone(gaps),
        )
        .await;
    }

    // Warm-up, then the start values. The memory start value comes later,
    // after the replay rings of the hub are full (NFR-REL-002).
    let memory_warmup = Duration::from_secs(
        std::env::var("OOSST_SOAK_WARMUP_SECONDS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(600)
            .min(seconds / 4),
    );
    let _load = CpuLoad::start();
    let session_started = Instant::now();
    tokio::time::sleep(Duration::from_secs(60.min(seconds / 4).max(5))).await;
    let rss_early = rss_kb(pid, "early");
    let mut rss_start = None;
    let (start_doc, p95_start) = latency_sample(port).await;
    eprintln!("soak: start {}", latency_line(&start_doc));
    let aims_start: Vec<u64> = counters
        .iter()
        .map(|(aims, _)| aims.load(Ordering::Relaxed))
        .collect();
    let started = Instant::now();
    // The largest aim latency p95 of the samples every 30 s. A sample
    // without aim points in its window has no p95.
    let mut p95_max = p95_start;
    let mut drops_seen = (0_u64, 0_u64);
    while started.elapsed() < Duration::from_secs(seconds) {
        tokio::time::sleep(Duration::from_secs(30.min(seconds))).await;
        let doc = diagnostics(port).await;
        if let Some(p95) = doc["session"]["aim_latency_ms"]["p95"].as_f64() {
            p95_max = p95_max.max(p95);
        }
        // The time of each new pipeline drop or late camera frame, so that a
        // failed soak shows if they came together with a latency peak.
        let drops_now = doc["camera"]["performance"]["pipeline_drops_since_station_start"]
            .as_u64()
            .unwrap_or(0);
        let late_now = late_frames(port, simulated, &doc).await;
        if (drops_now, late_now) != drops_seen {
            eprintln!(
                "soak: {} s drops {drops_now}, camera late {late_now}: {}",
                session_started.elapsed().as_secs(),
                latency_line(&doc)
            );
            drops_seen = (drops_now, late_now);
        }
        // The trend of the latency stages, each 5 min (`shot-work-flat`
        // design D1).
        if started.elapsed().as_secs() % 300 < 30 {
            eprintln!(
                "soak: {} s {}",
                session_started.elapsed().as_secs(),
                latency_line(&doc)
            );
        }
        if rss_start.is_none() && session_started.elapsed() >= memory_warmup {
            rss_start = Some(rss_kb(pid, "start"));
            eprintln!(
                "soak: memory start value after {} s: {} kB (at 60 s: {rss_early} kB)",
                session_started.elapsed().as_secs(),
                rss_start.unwrap_or(0)
            );
        }
    }

    let (end_doc, p95_end) = latency_sample(port).await;
    p95_max = p95_max.max(p95_end);
    let rss_end = rss_kb(pid, "end");
    // A run shorter than its warm-ups has no later start value.
    let rss_start = rss_start.unwrap_or(rss_early);
    eprintln!("soak: end {}", latency_line(&end_doc));
    // The drops of all starts of the camera pipeline: the scenario camera
    // disconnects at 120 s, and the new start sets `pipeline_drops` to 0
    // (`drop-count-restart`).
    let drops = end_doc["camera"]["performance"]["pipeline_drops_since_station_start"]
        .as_u64()
        .expect("pipeline_drops_since_station_start");
    // The frames that the simulated camera skipped because it was late
    // (`replay-determinism` design D8). They are not pipeline drops, but a
    // soak with many of them does not run at its frame rate.
    let late = late_frames(port, simulated, &end_doc).await;
    let delivered = if simulated {
        let (_, simulator) = json_request(port, "GET", "/api/v1/simulator", None).await;
        simulator["camera"]["frames_delivered"]
            .as_u64()
            .unwrap_or(0)
    } else {
        end_doc["camera"]["performance"]["captured"]
            .as_u64()
            .unwrap_or(0)
    };
    // NFR-PERF-009: the CPU time of each thread kind since the start.
    #[cfg(target_os = "linux")]
    eprintln!(
        "soak CPU for each thread kind over {} s:\n{}",
        session_started.elapsed().as_secs(),
        threads::table(
            &threads::thread_cpu(pid),
            session_started.elapsed().as_secs_f64()
        )
    );
    eprintln!(
        "soak {seconds} s: rss {rss_start} → {rss_end} kB, p95 {p95_start:.2} → {p95_end:.2} ms (max {p95_max:.2}), drops {drops}, camera late {late} of {}",
        late + delivered
    );
    eprintln!(
        "soak clients: {}",
        counters
            .iter()
            .enumerate()
            .map(|(index, (aims, gaps))| format!(
                "client {index} aim samples {} gaps {}",
                aims.load(Ordering::Relaxed) - aims_start[index],
                gaps.load(Ordering::Relaxed)
            ))
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert!(
        rss_end.saturating_sub(rss_start) < RSS_GROWTH_LIMIT_KB,
        "resident memory grew by {} kB",
        rss_end.saturating_sub(rss_start)
    );
    assert!(
        rss_early.max(rss_start).max(rss_end) <= RSS_LIMIT_KB,
        "resident memory {} kB is above {RSS_LIMIT_KB} kB",
        rss_early.max(rss_start).max(rss_end)
    );
    assert_eq!(drops, 0, "pipeline drops in track mode");
    if sensors {
        check_sensors(&end_doc);
    }
    // NFR-PERF-010: a real camera keeps the rate of its mode (FR-CAP-012).
    if !simulated {
        let rate = &end_doc["camera"]["performance"]["rate"];
        assert_eq!(rate["low"], false, "the camera rate is low: {rate}");
    }
    // NFR-LAT-001: p95 ≤ 25 ms after the mid-exposure time, plus one frame
    // period (4 ms at 250 fps) for the spike look-ahead. A debug build is
    // too slow for this limit, so only a release build checks it.
    if !cfg!(debug_assertions) {
        let limit = aim_latency_p95_limit_ms(fps);
        assert!(
            p95_max > 0.0 && p95_max <= limit,
            "aim latency p95 {p95_max:.2} ms is not in (0, {limit}] ms"
        );
    }
    // docs/19 §2.7: no accumulating latency (`soak-drift-floor`).
    let drift_limit = drift_limit_ms(p95_start);
    assert!(
        p95_end <= drift_limit,
        "latency accumulates: p95 {p95_start:.2} → {p95_end:.2} ms (limit {drift_limit:.2} ms)"
    );
    for (index, (aims, gaps)) in counters.iter().enumerate() {
        let received = aims.load(Ordering::Relaxed) - aims_start[index];
        assert!(
            received > seconds * 50,
            "client {index} received only {received} aim samples"
        );
        assert_eq!(
            gaps.load(Ordering::Relaxed),
            0,
            "client {index} got gap messages"
        );
    }
    // A passed soak removes its library (about 60 MB after 2 h). A failed
    // soak keeps it for the analysis.
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
