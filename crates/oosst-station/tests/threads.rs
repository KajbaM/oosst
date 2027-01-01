//! NFR-PERF-009: a fixed number of runtime worker threads, and a name for
//! each thread of the station (docs/14 §3, docs/15 ADR-020).

mod common;
#[path = "common/threads.rs"]
mod threads;

use common::{json_request, start};
#[cfg(target_os = "linux")]
use serde_json::json;
#[cfg(target_os = "linux")]
use std::time::Duration;

#[cfg(target_os = "linux")]
const BASE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);

/// The thread names of docs/14 §3 (kinds: without a trailing number).
#[cfg(target_os = "linux")]
const THREAD_NAMES: &[&str] = &[
    "oosst-station",
    "oosst-rt",
    "cam-capture",
    "cam-vision",
    "cam-decode",
    "cam-preview",
    "camera-exposure",
    "audio-worker",
    "history-writer",
    "log-output",
    "log-writer",
    "mdns-events",
    "sim-camera",
    "sim-render",
    "sim-mic",
    "sim-mic-play",
    "sensor",
];

#[test]
fn nfr_perf_009_stat_text_gives_the_cpu_seconds() {
    // A name with a space and a `)`; utime 250 and stime 50 ticks.
    let stat = "4242 (a b) c) S 1 2 3 4 5 6 7 8 9 10 250 50 0 0 20 0 1 0 99";
    assert!((threads::cpu_of_stat(stat) - 3.0).abs() < 1e-9);
    assert!(threads::cpu_of_stat("").abs() < 1e-9);
}

#[test]
fn nfr_perf_009_thread_kind_drops_a_trailing_number() {
    assert_eq!(threads::kind("sim-render-3"), "sim-render");
    assert_eq!(threads::kind("worker12"), "worker");
    assert_eq!(threads::kind("oosst-rt"), "oosst-rt");
    assert_eq!(threads::kind("x86-64-io"), "x86-64-io");
}

#[test]
fn nfr_perf_009_cpu_difference_and_table() {
    let before = [("a".to_owned(), (1.0, 1))].into_iter().collect();
    let after = [("a".to_owned(), (4.0, 1)), ("b".to_owned(), (2.0, 2))]
        .into_iter()
        .collect();
    let difference = threads::difference(&before, &after);
    assert_eq!(difference["a"], (3.0, 1));
    assert_eq!(difference["b"], (2.0, 2));
    let table = threads::table(&difference, 10.0);
    let lines: Vec<&str> = table.lines().collect();
    assert!(lines[0].trim_start().starts_with('a'), "{table}");
    assert!(lines[0].contains("0.30 core"), "{table}");
    assert_eq!(lines[2].trim(), "3 threads");
}

#[tokio::test]
async fn nfr_perf_009_runtime_has_a_fixed_worker_count() {
    let folder = std::env::temp_dir().join(format!("oosst-workers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("folder");
    let station = start(&folder, &[]).await;
    let (status, doc) = json_request(station.port, "GET", "/api/v1/diagnostics", None).await;
    assert_eq!(status, 200, "{doc}");
    assert_eq!(doc["station"]["runtime_workers"], 4, "{}", doc["station"]);
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn nfr_perf_009_each_station_thread_has_a_name() {
    let folder = std::env::temp_dir().join(format!("oosst-threads-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("folder");
    let station = start(&folder, &["--simulate", BASE]).await;
    let body =
        json!({"title": "Threads", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(station.port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    tokio::time::sleep(Duration::from_secs(10)).await;
    let names = threads::thread_names(station.child.id());
    assert!(!names.is_empty(), "no threads read");
    let unknown: Vec<&String> = names
        .iter()
        .filter(|name| !THREAD_NAMES.contains(&threads::kind(name).as_str()))
        .collect();
    assert!(
        unknown.is_empty(),
        "threads without a docs/14 §3 name: {unknown:?} of {names:?}"
    );
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
