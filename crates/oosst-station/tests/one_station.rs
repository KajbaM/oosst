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
    second_start_with(folder, args, path, None).await
}

/// `program` is the file that the station starts after a restore.
async fn second_start_with(
    folder: &Path,
    args: &'static [&str],
    path: Option<PathBuf>,
    program: Option<PathBuf>,
) -> Output {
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
    if let Some(program) = program {
        command.env("APPIMAGE", program);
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

/// A folder for `PATH`. Its program `xdg-open` writes the address into the
/// file of the second value.
#[cfg(target_os = "linux")]
fn browser(folder: &Path) -> (PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt as _;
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
    (bin, opened)
}

/// The address that the station opened.
#[cfg(target_os = "linux")]
async fn opened_address(opened: &Path) -> String {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let text = std::fs::read_to_string(opened).unwrap_or_default();
        if let Some(address) = text.strip_suffix('\n') {
            return address.to_owned();
        }
        assert!(std::time::Instant::now() < deadline, "no page opened");
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
}

/// NFR-INST-011 "Start from an icon": a start that fails opens a page with
/// the error. The exit code stays 1.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn nfr_inst_011_a_failed_start_opens_a_page_with_the_error() {
    let folder = temporary_folder("failed");
    std::fs::write(folder.join("oosst.db"), "not a library ".repeat(400)).expect("library");
    let (bin, opened) = browser(&folder);
    let start = {
        let folder = folder.clone();
        tokio::spawn(async move { second_start(&folder, &[], Some(bin)).await })
    };
    let address = opened_address(&opened).await;
    let port = address
        .strip_prefix("http://127.0.0.1:")
        .and_then(|rest| rest.strip_suffix('/'))
        .and_then(|port| port.parse().ok())
        .unwrap_or_else(|| panic!("{address}"));
    let (status, page) = common::http(port, "GET", "/", None).await.expect("page");
    let page = String::from_utf8_lossy(&page);
    assert_eq!(status, 200, "{page}");
    assert!(page.contains("OOSST did not start"), "{page}");
    assert!(page.contains("oosst.db is damaged"), "{page}");
    let output = start.await.expect("start");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

/// NFR-REL-013 "Start after an update": the user installed a new version and
/// did not stop the old one. The page says so, and does not show the old
/// version without a word. This test is the old station.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn nfr_rel_013_a_start_beside_another_version_says_so() {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let folder = temporary_folder("update");
    let lock = std::fs::File::create(folder.join("oosst.db.lock")).expect("lock file");
    lock.try_lock().expect("lock");
    let old = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("old station");
    let port = old.local_addr().expect("address").port();
    std::fs::write(folder.join("oosst.db.port"), port.to_string()).expect("port file");
    let old = tokio::spawn(async move {
        while let Ok((mut stream, _)) = old.accept().await {
            let mut request = [0; 1024];
            // The check of the port sends no request.
            if stream.read(&mut request).await.unwrap_or(0) == 0 {
                continue;
            }
            let answer = "HTTP/1.1 200 OK\r\nContent-Length: 19\r\n\r\n{\"version\":\"0.0.1\"}";
            let _ = stream.write_all(answer.as_bytes()).await;
        }
    });
    let (bin, opened) = browser(&folder);
    let start = {
        let folder = folder.clone();
        tokio::spawn(async move { second_start(&folder, &[], Some(bin)).await })
    };
    let address = opened_address(&opened).await;
    let host = address
        .strip_prefix("http://")
        .and_then(|rest| rest.strip_suffix('/'))
        .unwrap_or_else(|| panic!("{address}"));
    let page = send(host, "GET /", "").await;
    assert!(page.contains("OOSST 0.0.1 still runs at"), "{page}");
    let link = format!("<a href=\"http://127.0.0.1:{port}/\">");
    assert!(page.contains(&link), "{page}");
    assert_eq!(start.await.expect("start").status.code(), Some(1));
    old.abort();
    drop(lock);
    let _ = std::fs::remove_dir_all(&folder);
}

/// NFR-INST-011 "Restore button": the button puts the backup in place
/// and starts the program again with the same options. `APPIMAGE` is here a
/// program that writes its options into a file.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn nfr_inst_011_nfr_rel_010_the_page_of_a_failed_start_restores_the_library() {
    use std::os::unix::fs::PermissionsExt as _;
    let folder = temporary_folder("restore");
    let station = station_with_session(&folder).await;
    let (status, _) = json_request(station.port, "POST", "/api/v1/data/backup", None).await;
    assert_eq!(status, 200);
    drop(station);
    let library = folder.join("oosst.db");
    let _ = std::fs::remove_file(folder.join("oosst.db-wal"));
    let _ = std::fs::remove_file(folder.join("oosst.db-shm"));
    std::fs::write(&library, "not a library ".repeat(400)).expect("library");
    let (bin, opened) = browser(&folder);
    let (program, options) = (folder.join("again"), folder.join("options"));
    let script = format!("#!/bin/sh\necho \"$*\" > '{}'\n", options.display());
    std::fs::write(&program, script).expect("program");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("mode");
    let start = {
        let folder = folder.clone();
        tokio::spawn(async move {
            second_start_with(&folder, &["--port", "9731"], Some(bin), Some(program)).await
        })
    };
    let address = opened_address(&opened).await;
    let host = address
        .strip_prefix("http://")
        .and_then(|rest| rest.strip_suffix('/'))
        .unwrap_or_else(|| panic!("{address}"));
    let page = send(host, "GET /", "").await;
    assert!(page.contains("Use the backup from 20"), "{page}");
    assert!(!page.contains("restore-library"), "{page}");
    let token = page
        .split_once("name=\"token\" value=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .unwrap_or_else(|| panic!("{page}"))
        .0;
    let answer = send(host, "POST /restore", &format!("token={token}")).await;
    assert!(answer.contains("OOSST starts again"), "{answer}");
    let output = start.await.expect("start");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(opened_address(&options).await, "--no-tray --port 9731");
    assert!(folder.join("oosst.damaged-1.db").is_file());
    let station = common::start(&folder, &[]).await;
    let (_, list) = json_request(station.port, "GET", "/api/v1/sessions", None).await;
    assert!(list.to_string().contains("\"one\""), "{list}");
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// One request to `host`, and the complete answer.
#[cfg(target_os = "linux")]
async fn send(host: &str, first: &str, body: &str) -> String {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let mut stream = tokio::net::TcpStream::connect(host).await.expect("connect");
    let request = format!(
        "{first} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).await.expect("request");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.expect("answer");
    answer
}

/// The second start opens the page of the first station. A program with the
/// name `xdg-open` in `PATH` records the address.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn nfr_rel_013_a_second_start_opens_the_page_of_the_first_station() {
    let folder = temporary_folder("user");
    let station = station_with_session(&folder).await;
    let (bin, opened) = browser(&folder);
    let output = second_start(&folder, &[], Some(bin)).await;
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let expected = format!("http://127.0.0.1:{}/", station.port);
    assert_eq!(opened_address(&opened).await, expected);
    assert_session_runs(&station).await;
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
