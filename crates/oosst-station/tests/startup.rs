//! NFR-PERF-006 (docs/05): station start to "ready" ≤ 5 s. "Ready" is the
//! UI reachable and the devices opened. The microphone opens at the start;
//! the camera opens for the first camera session, so the test starts one at
//! once. The simulated devices have no slow firmware start, so the full
//! limit applies.

mod common;

use common::{json_request, start};
use serde_json::json;
use std::time::{Duration, Instant};

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);

#[tokio::test]
async fn nfr_perf_006_station_is_ready_within_5_s_of_the_start() {
    let folder = std::env::temp_dir().join(format!("oosst-startup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let started = Instant::now();
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let reachable = started.elapsed();
    let (status, ui) = common::http(station.port, "GET", "/", None)
        .await
        .expect("UI answers");
    assert_eq!(status, 200, "the UI is reachable ({} bytes)", ui.len());
    let (status, session) = json_request(
        station.port,
        "POST",
        "/api/v1/session",
        Some(json!({"title": "Start", "target_id": "issf_10m_air_pistol", "input_mode": "camera"})),
    )
    .await;
    assert_eq!(status, 200, "camera session: {session}");
    loop {
        let (status, doc) = json_request(station.port, "GET", "/api/v1/diagnostics", None).await;
        assert_eq!(status, 200, "{doc}");
        if doc["camera"]["link"]["status"] == "connected"
            && doc["audio"]["link"]["status"] == "connected"
        {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "devices not open 5 s after the start (UI after {reachable:?}): {doc}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let ready = started.elapsed();
    println!("station start: UI after {reachable:?}, ready after {ready:?}");
    assert!(ready <= Duration::from_secs(5), "ready after {ready:?}");
}
