//! The start values of the stored app settings (apply `restart`):
//! `station.port` and `network.aim_replay_buffer_s`, and the live
//! `network.client_queue_max_mb` (FR-SET-001, A10). The CLI and the
//! environment win over the stored port.

mod common;

use common::{free_port, http, json_request, Running};
use serde_json::json;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[tokio::test]
async fn fr_set_001_stored_port_and_hub_settings_apply() {
    let folder = std::env::temp_dir().join(format!("oosst-start-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let port = free_port();
    std::fs::write(
        folder.join("app-settings.json"),
        json!({"schema": "oosst.settings.v1", "settings": {
            "station": {"port": port, "open_browser": false},
            "network": {"aim_replay_buffer_s": 60, "client_queue_max_mb": 8}
        }})
        .to_string(),
    )
    .expect("settings file");
    let child = Command::new(env!("CARGO_BIN_EXE_oosst-station"))
        .arg("--no-tray")
        .env_remove("OOSST_PORT")
        .env("OOSST_HISTORY_PATH", folder.join("oosst.db"))
        .env("OOSST_SETTINGS_PATH", folder.join("station-settings.json"))
        .env("OOSST_APP_SETTINGS_PATH", folder.join("app-settings.json"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("station");
    let child = Running(child);
    let deadline = Instant::now() + Duration::from_secs(30);
    while http(port, "GET", "/api/v1/info", None).await.is_err() {
        assert!(
            Instant::now() < deadline,
            "the station does not answer on the stored port {port}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let (_, doc) = json_request(port, "GET", "/api/v1/diagnostics", None).await;
    assert_eq!(
        doc["stream"]["hub"]["client_queue_bytes"],
        8 << 20,
        "{}",
        doc["stream"]["hub"]
    );
    // The client queue bound is live.
    let (status, body) = json_request(
        port,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"network": {"client_queue_max_mb": 2}})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let (_, doc) = json_request(port, "GET", "/api/v1/diagnostics", None).await;
    assert_eq!(doc["stream"]["hub"]["client_queue_bytes"], 2 << 20);
    drop(child);
    let _ = std::fs::remove_dir_all(&folder);
}
