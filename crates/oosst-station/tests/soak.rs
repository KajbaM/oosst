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

const BASE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);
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
/// (`history-write-timing`).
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
        "shots {}: aim latency p95 {:.2} ms; stage p95: frame to vision {:.3}, vision to actor {:.3}, in actor {:.3} ms; history write: {}; actor commit wait: {}; snapshot_json {} bytes",
        session["shots"],
        p95(&session["aim_latency_ms"]),
        p95(&stages["frame_to_vision"]),
        p95(&stages["vision_to_actor"]),
        p95(&stages["in_actor"]),
        largest(&doc["history"]["write_us"]),
        largest(&session["history_wait_us"]),
        doc["history"]["snapshot_json_bytes"]
    )
}

/// The base scenario at `fps`, long enough for the soak.
fn scenario(folder: &std::path::Path, seconds: u64, fps: u32, frame_loop: u32) -> String {
    let mut value: Value =
        serde_json::from_str(&std::fs::read_to_string(BASE).expect("scenario")).expect("json");
    value["fps"] = json!(fps);
    value["duration_s"] = json!(seconds + 180);
    value["shots"]["count"] = json!(seconds / 8 + 20);
    value["camera"]["frame_loop"] = json!(frame_loop);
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
        .unwrap_or_else(|| panic!("no aim latency p95 in 30 s: {}", latency_line(&doc)));
    (doc, p95)
}

async fn diagnostics(port: u16) -> Value {
    let (status, doc) = json_request(port, "GET", "/api/v1/diagnostics", None).await;
    assert_eq!(status, 200, "{doc}");
    doc
}

/// A client that reads every message and counts the aim samples and gaps.
async fn client(port: u16, name: &str, aims: Arc<AtomicU64>, gaps: Arc<AtomicU64>) {
    let url = format!("ws://127.0.0.1:{port}/api/v1/ws");
    let (mut socket, _) = tokio_tungstenite::connect_async(url)
        .await
        .expect("websocket");
    let hello = json!({"type": "hello", "data": {"protocol": "oosst.v1", "client_id": name,
        "client_name": name, "want": ["aim", "shot"], "aim_encoding": "json", "spike_delay": false}});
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

#[tokio::test]
#[ignore = "soak; run in release with OOSST_SOAK_SECONDS"]
async fn nfr_rel_002_soak_memory_drops_and_latency_stay_bounded() {
    let seconds: u64 = std::env::var("OOSST_SOAK_SECONDS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(1800);
    let fps = soak_fps();
    let frame_loop = soak_frame_loop(fps);
    eprintln!("soak: {seconds} s at {fps} fps, frame loop {frame_loop} frames");
    let folder = folder();
    let station = start(
        &folder,
        &["--simulate", &scenario(&folder, seconds, fps, frame_loop)],
    )
    .await;
    let port = station.port;
    let pid = station.child.id();
    let body = json!({"title": "Soak", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    let counters: Vec<(Arc<AtomicU64>, Arc<AtomicU64>)> =
        (0..2).map(|_| (Arc::default(), Arc::default())).collect();
    for (index, (aims, gaps)) in counters.iter().enumerate() {
        client(
            port,
            &format!("soak-{index}"),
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
        let drops_now = doc["camera"]["performance"]["pipeline_drops"]
            .as_u64()
            .unwrap_or(0);
        let (_, simulator) = json_request(port, "GET", "/api/v1/simulator", None).await;
        let late_now = simulator["camera"]["frames_late"].as_u64().unwrap_or(0);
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
    let drops = end_doc["camera"]["performance"]["pipeline_drops"]
        .as_u64()
        .unwrap_or(0);
    // The frames that the simulated camera skipped because it was late
    // (`replay-determinism` design D8). They are not pipeline drops, but a
    // soak with many of them does not run at its frame rate.
    let (_, simulator) = json_request(port, "GET", "/api/v1/simulator", None).await;
    let late = simulator["camera"]["frames_late"].as_u64().unwrap_or(0);
    let delivered = simulator["camera"]["frames_delivered"]
        .as_u64()
        .unwrap_or(0);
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
    // docs/19 §2.7: no accumulating latency, p95 at the end ≤ 1.1 × p95 at the start.
    assert!(
        p95_end <= p95_start * 1.1,
        "latency accumulates: p95 {p95_start:.2} → {p95_end:.2} ms"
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
