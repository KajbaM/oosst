//! Shared harness of the station integration tests: start the station
//! binary as a child process and send HTTP requests to it.
#![allow(dead_code)]

use serde_json::Value;
use std::{
    path::Path,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

pub struct Station {
    pub child: Child,
    pub port: u16,
}

impl Drop for Station {
    fn drop(&mut self) {
        // Only the child that this test started.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The child of a test that starts the station with its own command. A
/// failed test does not leave it behind: such a station takes processor
/// time from all later tests.
pub struct Running(pub Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The first port of the tests and the number of blocks. The ports are
/// below the range that the OS uses for connections (from 32768 on Linux,
/// from 49152 on Windows).
const FIRST_PORT: u32 = 25_000;
const BLOCKS: u32 = 350;
/// The number of ports of one test program.
const BLOCK: u32 = 20;

/// A port that no other test uses. Each test program has its own block,
/// and each call gives the next port of the block. A port from the OS can
/// go to two programs, because the station opens it some time later.
pub fn free_port() -> u16 {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let block = FIRST_PORT + std::process::id() % BLOCKS * BLOCK;
    (0..BLOCK)
        .map(|_| block + NEXT.fetch_add(1, Ordering::Relaxed) % BLOCK)
        .filter_map(|port| u16::try_from(port).ok())
        .find(|&port| std::net::TcpListener::bind(("127.0.0.1", port)).is_ok())
        .expect("free port")
}

/// Starts the station binary with a temporary library in `folder` and
/// the extra command-line `args`.
pub async fn start(folder: &Path, args: &[&str]) -> Station {
    let mut command = Command::new(env!("CARGO_BIN_EXE_oosst-station"));
    command.env("OOSST_HISTORY_PATH", folder.join("oosst.db"));
    spawn(command, folder, args).await
}

/// As [`start`], with one more environment variable.
pub async fn start_with_env(folder: &Path, args: &[&str], name: &str, value: &Path) -> Station {
    let mut command = Command::new(env!("CARGO_BIN_EXE_oosst-station"));
    command
        .env("OOSST_HISTORY_PATH", folder.join("oosst.db"))
        .env(name, value);
    spawn(command, folder, args).await
}

/// As [`start`], with each folder of the user in `folder`, so that the
/// station cannot read the data of this computer. The library is
/// `folder/oosst.db`, and the settings files are `folder/app-settings.json`
/// and `folder/station-settings.json`.
pub async fn start_isolated(folder: &Path, args: &[&str]) -> Station {
    let mut command = Command::new(env!("CARGO_BIN_EXE_oosst-station"));
    command
        .env("OOSST_HISTORY_PATH", folder.join("oosst.db"))
        .env("OOSST_NO_TRAY", "1")
        .env("HOME", folder)
        .env("XDG_DATA_HOME", folder.join("data"))
        .env("XDG_CONFIG_HOME", folder.join("config"))
        .env("LOCALAPPDATA", folder.join("data"))
        .env("APPDATA", folder.join("config"));
    spawn(command, folder, args).await
}

/// The name of the station folder in the OS folders (docs/16 §2):
/// `%LOCALAPPDATA%\OOSST` on Windows, `$XDG_DATA_HOME/oosst` else.
#[allow(dead_code)]
pub const APP_FOLDER: &str = if cfg!(windows) { "OOSST" } else { "oosst" };

/// Starts the station binary with the default library of a data folder in
/// `folder` (`XDG_DATA_HOME`, and `LOCALAPPDATA` on Windows), without
/// `OOSST_HISTORY_PATH`. The library is `folder/APP_FOLDER/oosst.db`.
pub async fn start_with_default_library(folder: &Path, args: &[&str]) -> Station {
    let mut command = Command::new(env!("CARGO_BIN_EXE_oosst-station"));
    command
        .env_remove("OOSST_HISTORY_PATH")
        .env("XDG_DATA_HOME", folder)
        .env("LOCALAPPDATA", folder);
    spawn(command, folder, args).await
}

/// The station stdout and stderr: appended to the file that
/// `OOSST_TEST_STATION_LOG` names, else discarded. The Nightly soak sets
/// it and uploads the file after a failure (`history-write-timing`).
fn station_output() -> (Stdio, Stdio) {
    let Some(path) = std::env::var_os("OOSST_TEST_STATION_LOG") else {
        return (Stdio::null(), Stdio::null());
    };
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .unwrap_or_else(|error| panic!("station log {}: {error}", path.to_string_lossy()));
    let stderr = file.try_clone().expect("station log handle");
    (file.into(), stderr.into())
}

async fn spawn(mut command: Command, folder: &Path, args: &[&str]) -> Station {
    let port = free_port();
    let (stdout, stderr) = station_output();
    let child = command
        .args(["--no-open", "--no-tray", "--port", &port.to_string()])
        .args(args)
        .env("OOSST_SETTINGS_PATH", folder.join("station-settings.json"))
        .env("OOSST_APP_SETTINGS_PATH", folder.join("app-settings.json"))
        .stdout(stdout)
        .stderr(stderr)
        .spawn()
        .expect("station starts");
    let station = Station { child, port };
    let deadline = Instant::now() + Duration::from_secs(30);
    while http(port, "GET", "/api/v1/info", None).await.is_err() {
        assert!(Instant::now() < deadline, "station did not start");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    station
}

/// A minimal HTTP/1.1 client (one request per connection).
pub async fn http(
    port: u16,
    method: &str,
    path: &str,
    body: Option<&Value>,
) -> Result<(u16, Vec<u8>), String> {
    let body = body.map(Value::to_string).unwrap_or_default();
    send(port, method, path, "application/json", body.as_bytes()).await
}

/// Sends the bytes of a file, for example to the import of a session file.
pub async fn send_file(port: u16, path: &str, file: &[u8]) -> Result<(u16, Vec<u8>), String> {
    send(port, "POST", path, "application/octet-stream", file).await
}

async fn send(
    port: u16,
    method: &str,
    path: &str,
    content_type: &str,
    body: &[u8],
) -> Result<(u16, Vec<u8>), String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .map_err(|e| e.to_string())?;
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    let request = [head.as_bytes(), body].concat();
    stream
        .write_all(&request)
        .await
        .map_err(|e| e.to_string())?;
    // Read until the response is complete, not until the end of the
    // stream: a connection reset after a complete response is not an
    // error of the request (`fr_pro_002`, openspec/GAPS.md "Flaky tests").
    let mut response = Vec::new();
    let mut chunk = [0_u8; 16 * 1024];
    loop {
        match stream.read(&mut chunk).await {
            Ok(0) => break,
            Ok(count) => response.extend_from_slice(&chunk[..count]),
            Err(_) if response_complete(&response) => break,
            Err(error) => return Err(error.to_string()),
        }
        if response_complete(&response) {
            break;
        }
    }
    let split = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("no header end")?;
    let head = String::from_utf8_lossy(&response[..split]).to_string();
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .ok_or("no status")?;
    let mut payload = response[split + 4..].to_vec();
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        payload = dechunk(&payload);
    }
    Ok((status, payload))
}

/// True when `response` has the whole header and the whole body (by
/// `Content-Length`, or the last chunk of a chunked body).
fn response_complete(response: &[u8]) -> bool {
    let Some(split) = response.windows(4).position(|w| w == b"\r\n\r\n") else {
        return false;
    };
    let head = String::from_utf8_lossy(&response[..split]).to_ascii_lowercase();
    let body = &response[split + 4..];
    if head.contains("transfer-encoding: chunked") {
        return body.ends_with(b"0\r\n\r\n");
    }
    head.lines()
        .find_map(|line| line.strip_prefix("content-length:"))
        .and_then(|value| value.trim().parse::<usize>().ok())
        .is_some_and(|length| body.len() >= length)
}

fn dechunk(mut data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(line) = data.windows(2).position(|w| w == b"\r\n") {
        let size =
            usize::from_str_radix(String::from_utf8_lossy(&data[..line]).trim(), 16).unwrap_or(0);
        if size == 0 {
            break;
        }
        let start = line + 2;
        out.extend_from_slice(&data[start..start + size]);
        data = &data[start + size + 2..];
    }
    out
}

pub async fn json_request(
    port: u16,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let (status, bytes) = http(port, method, path, body.as_ref())
        .await
        .expect("request");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// The JSON answer of a request that must succeed. A failure names the line
/// of the test that sent the request.
#[track_caller]
pub fn request<'a>(
    port: u16,
    method: &'a str,
    path: &'a str,
    body: Option<Value>,
) -> impl std::future::Future<Output = Value> + 'a {
    let caller = std::panic::Location::caller();
    async move {
        let (status, body) = json_request(port, method, path, body).await;
        assert_eq!(status, 200, "{method} from {caller}: {body}");
        body
    }
}

/// The camera pipeline counters, the simulator camera, and the decision of
/// each sound, for a failure message of a camera test (A10).
pub async fn camera_context(port: u16) -> Value {
    let (_, doc) = json_request(port, "GET", "/api/v1/diagnostics", None).await;
    let (_, session) = json_request(port, "GET", "/api/v1/session", None).await;
    let performance = &doc["camera"]["performance"];
    let pick = |keys: &[&str]| -> Value {
        keys.iter()
            .map(|key| ((*key).to_owned(), performance[*key].clone()))
            .collect::<serde_json::Map<_, _>>()
            .into()
    };
    let decisions: Vec<Value> = session["sound_events"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|event| {
            serde_json::json!([
                event["t_us"],
                event["accepted"],
                event["reason"],
                event["message"]
            ])
        })
        .collect();
    serde_json::json!({
        "performance": pick(&[
            "captured", "processed", "capture_fps", "processing_mean_us", "driver_gaps",
            "pipeline_drops", "backpressure_drops", "forward_overruns", "first_frame_us",
            "max_read_gap_us", "detections", "tracker", "rate",
        ]),
        "simulator": doc["simulator"]["camera"],
        "shots": session["shots"].as_array().map_or(0, Vec::len),
        "decisions": decisions,
    })
}
