//! Only one station opens a library (NFR-REL-013). A second start ends and
//! leaves the open session of the first station as it is.

mod common;

use common::{json_request, start, Station};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn temporary_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-one-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    folder
}

async fn station_with_session(folder: &Path) -> Station {
    let station = start(folder, &[]).await;
    let (status, _) = json_request(
        station.port,
        "POST",
        "/api/v1/session",
        Some(
            json!({"title": "one", "target_id": "issf_10m_air_pistol", "input_mode": "simulator"}),
        ),
    )
    .await;
    assert_eq!(status, 200);
    station
}

/// Starts the station again with the library of `folder` and waits for its
/// end.
async fn second_start(folder: &Path, args: &'static [&str], path: Option<PathBuf>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_oosst-station"));
    command
        .arg("--no-tray")
        .args(args)
        .env_remove("OOSST_PORT")
        .env("OOSST_HISTORY_PATH", folder.join("oosst.db"))
        .env("OOSST_SETTINGS_PATH", folder.join("station-settings.json"))
        .env("OOSST_APP_SETTINGS_PATH", folder.join("app-settings.json"));
    if let Some(path) = path {
        command.env("PATH", path);
    }
    tokio::task::spawn_blocking(move || command.output())
        .await
        .expect("task")
        .expect("second start")
}

async fn assert_session_runs(station: &Station) {
    let (_, session) = json_request(station.port, "GET", "/api/v1/session", None).await;
    assert_eq!(session["status"], "running", "{session}");
    let (_, list) = json_request(station.port, "GET", "/api/v1/sessions", None).await;
    assert!(!list.to_string().contains("recovered"), "{list}");
}

#[tokio::test]
async fn nfr_rel_013_a_second_start_without_a_browser_is_an_error() {
    let folder = temporary_folder("service");
    let station = station_with_session(&folder).await;
    let output = second_start(&folder, &["--no-open"], None).await;
    assert_eq!(output.status.code(), Some(1));
    let message = String::from_utf8_lossy(&output.stderr).into_owned();
    let url = format!("OOSST runs already at http://127.0.0.1:{}/", station.port);
    assert!(message.contains(&url), "{message}");
    assert_session_runs(&station).await;
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The second start opens the page of the first station. A program with the
/// name `xdg-open` in `PATH` records the address.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn nfr_rel_013_a_second_start_opens_the_page_of_the_first_station() {
    use std::os::unix::fs::PermissionsExt as _;
    let folder = temporary_folder("user");
    let station = station_with_session(&folder).await;
    let bin = folder.join("bin");
    std::fs::create_dir_all(&bin).expect("bin folder");
    let opened = folder.join("opened");
    let program = bin.join("xdg-open");
    std::fs::write(
        &program,
        format!("#!/bin/sh\necho \"$1\" > '{}'\n", opened.display()),
    )
    .expect("xdg-open");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("mode");
    let output = second_start(&folder, &[], Some(bin)).await;
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let expected = format!("http://127.0.0.1:{}/\n", station.port);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::fs::read_to_string(&opened).unwrap_or_default() != expected {
        assert!(std::time::Instant::now() < deadline, "no page opened");
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_session_runs(&station).await;
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
