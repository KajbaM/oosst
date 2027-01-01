//! A stop request of the operating system stops the station in the correct
//! way (NFR-REL-012): the station commits the open session, closes the
//! library and ends with exit code 0.

mod common;

use common::{free_port, http, json_request};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The station child of a test. A failed test does not leave it behind.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn temporary_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-stop-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    folder
}

/// Starts the station with `command` and records a simulator session for
/// 1.5 s. The station writes its messages to a pipe that is closed at the
/// return, as when the user closes the terminal.
async fn station_with_session(mut command: Command, folder: &Path) -> (Running, u16) {
    let port = free_port();
    let child = command
        .args(["--no-open", "--no-tray", "--port", &port.to_string()])
        .env("OOSST_HISTORY_PATH", folder.join("oosst.db"))
        .env("OOSST_SETTINGS_PATH", folder.join("station-settings.json"))
        .env("OOSST_APP_SETTINGS_PATH", folder.join("app-settings.json"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("station starts");
    let mut station = Running(child);
    let deadline = Instant::now() + Duration::from_secs(30);
    while http(port, "GET", "/api/v1/info", None).await.is_err() {
        assert!(Instant::now() < deadline, "station did not start");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let (status, _) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(
            json!({"title": "stop", "target_id": "issf_10m_air_pistol", "input_mode": "simulator"}),
        ),
    )
    .await;
    assert_eq!(status, 200);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    drop(station.0.stdout.take());
    (station, port)
}

/// A camera driver that hangs does not hold the process: the library closes,
/// and the station ends without the answer of the camera.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn nfr_rel_012_a_camera_that_hangs_does_not_stop_the_end() {
    const SCENARIO: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/scenarios/basic_ap10.json"
    );
    let folder = temporary_folder("camera");
    let text = std::fs::read_to_string(SCENARIO).expect("scenario");
    let mut scenario: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    scenario["camera"]["answer_ms"] = json!(60_000);
    let path = folder.join("scenario.json");
    std::fs::write(&path, scenario.to_string()).expect("scenario file");
    let mut command = Command::new(env!("CARGO_BIN_EXE_oosst-station"));
    command.arg("--simulate").arg(&path);
    let (mut station, port) = station_with_session(command, &folder).await;
    let request =
        tokio::spawn(async move { http(port, "GET", "/api/v1/devices/cameras", None).await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!request.is_finished(), "the camera does not answer");
    send_signal(&station, libc::SIGTERM);
    assert_orderly_end(&mut station, &folder).await;
    let _ = std::fs::remove_dir_all(&folder);
}

/// Waits for the end of the station and checks its exit code and library.
async fn assert_orderly_end(station: &mut Running, folder: &Path) {
    let deadline = Instant::now() + Duration::from_secs(15);
    let status = loop {
        if let Some(status) = station.0.try_wait().expect("child status") {
            break status;
        }
        assert!(Instant::now() < deadline, "the station did not stop");
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert_eq!(status.code(), Some(0), "{status}");
    // SQLite moves the write-ahead log into the library and deletes it only
    // when the station closes the library.
    assert!(folder.join("oosst.db").is_file());
    assert!(!folder.join("oosst.db-wal").exists(), "library not closed");
    // The last lines are in the log file too (FR-DATA-010).
    let log = std::fs::read_to_string(folder.join("logs/oosst.log")).expect("log file");
    assert!(log.contains("history library closed"), "{log}");
}

#[cfg(target_os = "linux")]
fn send_signal(station: &Running, signal: libc::c_int) {
    let pid = libc::pid_t::try_from(station.0.id()).expect("process id");
    // SAFETY: a signal to the child that this test started and did not
    // reap yet, so the process id belongs to it.
    assert_eq!(unsafe { libc::kill(pid, signal) }, 0);
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn nfr_rel_012_a_signal_closes_the_library() {
    for (name, signal) in [("term", libc::SIGTERM), ("hup", libc::SIGHUP)] {
        let folder = temporary_folder(name);
        let mut command = Command::new(env!("CARGO_BIN_EXE_oosst-station"));
        // A test run that `nohup` started ignores SIGHUP, and a child gets
        // this from its parent.
        // SAFETY: `signal` is async-signal-safe.
        unsafe {
            use std::os::unix::process::CommandExt as _;
            command.pre_exec(|| {
                libc::signal(libc::SIGHUP, libc::SIG_DFL);
                Ok(())
            });
        }
        let (mut station, _) = station_with_session(command, &folder).await;
        assert!(folder.join("oosst.db-wal").exists());
        send_signal(&station, signal);
        assert_orderly_end(&mut station, &folder).await;
        let _ = std::fs::remove_dir_all(&folder);
    }
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn nfr_rel_012_nohup_keeps_the_station_without_its_terminal() {
    let folder = temporary_folder("nohup");
    let mut command = Command::new("nohup");
    command.arg(env!("CARGO_BIN_EXE_oosst-station"));
    let (mut station, port) = station_with_session(command, &folder).await;
    send_signal(&station, libc::SIGHUP);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(station.0.try_wait().expect("child status").is_none());
    let (_, session) = json_request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(session["status"], "running", "{session}");
    send_signal(&station, libc::SIGTERM);
    assert_orderly_end(&mut station, &folder).await;
    let _ = std::fs::remove_dir_all(&folder);
}

#[cfg(windows)]
#[tokio::test]
async fn nfr_rel_012_a_console_event_closes_the_library() {
    use std::os::windows::process::CommandExt as _;
    use windows_sys::Win32::System::Console::{GenerateConsoleCtrlEvent, CTRL_BREAK_EVENT};
    use windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP;
    let folder = temporary_folder("break");
    let mut command = Command::new(env!("CARGO_BIN_EXE_oosst-station"));
    // The event goes to the process group of the station only.
    command.creation_flags(CREATE_NEW_PROCESS_GROUP);
    let (mut station, _) = station_with_session(command, &folder).await;
    // SAFETY: a plain Win32 call with the process group of the child.
    let sent = unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, station.0.id()) };
    assert_ne!(sent, 0, "{}", std::io::Error::last_os_error());
    assert_orderly_end(&mut station, &folder).await;
    let _ = std::fs::remove_dir_all(&folder);
}
