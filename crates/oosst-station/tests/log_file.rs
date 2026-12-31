//! FR-DATA-010: the station writes its log to files beside the library, and
//! the diagnostics bundle has the last lines (FR-DATA-008).

mod common;

use common::{free_port, json_request, start};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn temporary_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-log-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    folder
}

fn log(folder: &Path) -> String {
    std::fs::read_to_string(folder.join("logs/oosst.log")).unwrap_or_default()
}

#[tokio::test]
async fn fr_data_010_fr_data_008_the_log_is_in_a_file_and_in_the_bundle() {
    let folder = temporary_folder("bundle");
    let station = start(&folder, &[]).await;
    let (status, doc) = json_request(station.port, "GET", "/api/v1/diagnostics", None).await;
    assert_eq!(status, 200, "{doc}");
    let state = &doc["station"]["log"];
    let file = folder.join("logs").join("oosst.log");
    assert_eq!(state["file"], file.display().to_string(), "{state}");
    assert_eq!(state["lost_lines"], 0, "{state}");
    assert!(state["error"].is_null(), "{state}");

    let (status, bundle) =
        json_request(station.port, "GET", "/api/v1/diagnostics/bundle", None).await;
    assert_eq!(status, 200);
    let lines: Vec<&str> = bundle["log"]
        .as_array()
        .expect("log lines")
        .iter()
        .filter_map(|line| line.as_str())
        .collect();
    // The first line is from before the station knew its library folder.
    assert!(lines[0].contains("storage locations"), "{lines:?}");
    assert!(
        lines.iter().any(|line| line.contains("station bound")),
        "{lines:?}"
    );
    assert_eq!(log(&folder).lines().next(), Some(lines[0]));
    drop(station);

    // The next start goes on in the same file.
    let station = start(&folder, &[]).await;
    drop(station);
    assert_eq!(log(&folder).matches("storage locations").count(), 2);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A script reads the version: the output has no log line.
#[test]
fn the_version_command_prints_only_the_version() {
    let folder = temporary_folder("version");
    let output = Command::new(env!("CARGO_BIN_EXE_oosst-station"))
        .arg("--version")
        .env("HOME", &folder)
        .env("OOSST_APP_SETTINGS_PATH", folder.join("app.json"))
        .output()
        .expect("version");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).expect("text");
    assert!(text.starts_with("oosst-station "), "{text}");
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(output.stderr.is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}

/// The log file has the reason of a failed start, also when no browser shows
/// it (NFR-INST-011).
#[test]
fn fr_data_010_nfr_rel_010_a_failed_start_is_in_the_log_file() {
    let folder = temporary_folder("start");
    std::fs::write(folder.join("oosst.db"), "not a library ".repeat(400)).expect("library");
    let port = free_port().to_string();
    let output = Command::new(env!("CARGO_BIN_EXE_oosst-station"))
        .args(["--no-open", "--no-tray", "--port", &port])
        .env("OOSST_HISTORY_PATH", folder.join("oosst.db"))
        .env("OOSST_SETTINGS_PATH", folder.join("station-settings.json"))
        .env("OOSST_APP_SETTINGS_PATH", folder.join("app-settings.json"))
        .stdin(Stdio::null())
        .output()
        .expect("station");
    assert!(!output.status.success());
    let text = log(&folder);
    let last = text.lines().last().unwrap_or_default();
    assert!(
        last.contains("ERROR") && last.contains("is damaged"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}
