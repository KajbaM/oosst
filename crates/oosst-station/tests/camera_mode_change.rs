//! FR-CAP-002: a mode change applies to a camera that runs now. The
//! preview clients keep their streams, and a session keeps its camera.

mod common;

use common::{json_request, start, Station};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);
/// The rate of the simulated camera. A slow computer also reaches it with two
/// previews, and the camera has the rates 20, 10 and 5 fps.
const FPS: u32 = 20;
const CAMERA: &str = "/api/v1/devices/cameras/oosst-sim-camera";

async fn station(name: &str) -> Station {
    let folder = std::env::temp_dir().join(format!("oosst-mode-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let text = std::fs::read_to_string(SCENARIO).expect("scenario");
    let mut scenario: Value = serde_json::from_str(&text).expect("JSON");
    scenario["fps"] = json!(FPS);
    let path = folder.join("scenario.json");
    std::fs::write(&path, scenario.to_string()).expect("scenario file");
    start(&folder, &["--simulate", path.to_str().expect("UTF-8 path")]).await
}

async fn preview(port: u16) -> TcpStream {
    let mut stream = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connection");
    let request = format!("GET {CAMERA}/preview HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n\r\n");
    stream.write_all(request.as_bytes()).await.expect("request");
    stream
}

/// The number of preview frames that `stream` gives during `window`.
async fn frames(stream: &mut TcpStream, window: Duration) -> usize {
    let mut out = Vec::new();
    let mut buffer = vec![0u8; 1 << 16];
    let deadline = tokio::time::Instant::now() + window;
    while let Ok(Ok(n)) = tokio::time::timeout_at(deadline, stream.read(&mut buffer)).await {
        assert!(n > 0, "the preview stream ended");
        out.extend_from_slice(&buffer[..n]);
    }
    out.windows(16)
        .filter(|part| part == b"Content-Length: ")
        .count()
}

fn mode(width: u32, height: u32, divider: u32) -> Value {
    json!({"fourcc": "MJPG", "width": width, "height": height,
        "interval_numerator": divider, "interval_denominator": FPS})
}

async fn set_rate(port: u16, divider: u32) {
    let mode = mode(640, 480, divider);
    let (status, answer) =
        json_request(port, "PUT", &format!("{CAMERA}/mode"), Some(mode.clone())).await;
    assert_eq!((status, &answer), (200, &mode));
}

/// Waits until the running camera delivers `fps` frames per second.
async fn wait_for_rate(port: u16, fps: f64) -> Value {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let (_, doc) = json_request(port, "GET", &format!("{CAMERA}/performance"), None).await;
        let delivered = doc["rate"]["delivered_fps"].as_f64().unwrap_or(0.0);
        if doc["running"] == true && (delivered / fps - 1.0).abs() < 0.1 {
            assert_eq!(doc["rate"]["requested_fps"], fps, "{doc}");
            return doc;
        }
        assert!(Instant::now() < deadline, "not {fps} fps: {doc}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn fr_cap_002_a_mode_change_applies_while_two_previews_run() {
    let station = station("previews").await;
    let mut first = preview(station.port).await;
    let mut second = preview(station.port).await;
    // The clients read all the time, else the station gets a full connection.
    let read = tokio::spawn(async move {
        let mut counts = Vec::new();
        for _ in 0..8 {
            counts.push(tokio::join!(
                frames(&mut first, Duration::from_millis(1000)),
                frames(&mut second, Duration::from_millis(1000))
            ));
        }
        counts
    });
    wait_for_rate(station.port, 20.0).await;
    set_rate(station.port, 2).await;
    let halved = wait_for_rate(station.port, 10.0).await;
    // The same mode again does not stop the camera.
    set_rate(station.port, 2).await;
    let same = wait_for_rate(station.port, 10.0).await;
    assert!(
        same["captured"].as_u64() >= halved["captured"].as_u64(),
        "{same}"
    );
    let counts = read.await.expect("both streams stay open");
    for (first, second) in &counts[6..] {
        assert!(*first >= 5 && *second >= 5, "{counts:?}");
    }
}

#[tokio::test]
async fn fr_cap_002_a_mode_change_applies_during_a_session() {
    let station = station("session").await;
    let body = json!({"title": "Mode", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(station.port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    wait_for_rate(station.port, 20.0).await;
    set_rate(station.port, 4).await;
    // No preview client is open, so the session holds this capture.
    let doc = wait_for_rate(station.port, 5.0).await;
    assert_eq!(doc["error"], Value::Null, "{doc}");
}

/// NFR-PERF-011: only the capture thread of a session has the raised
/// priority. So the thread of a preview client must not start the capture
/// again when a session uses the camera.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn fr_cap_002_the_session_thread_opens_the_camera_again() {
    let station = station("thread").await;
    let has_session_thread = || {
        std::fs::read_dir(format!("/proc/{}/task", station.child.id()))
            .expect("threads")
            .flatten()
            .filter_map(|task| std::fs::read_to_string(task.path().join("comm")).ok())
            .any(|name| name.trim() == "cam-capture")
    };
    let body = json!({"title": "Mode", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(station.port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    wait_for_rate(station.port, 20.0).await;
    let mut client = preview(station.port).await;
    let read = tokio::spawn(async move {
        loop {
            frames(&mut client, Duration::from_millis(200)).await;
        }
    });
    for (divider, fps) in [(2, 10.0), (1, 20.0), (4, 5.0)] {
        set_rate(station.port, divider).await;
        wait_for_rate(station.port, fps).await;
        assert!(has_session_thread(), "{fps} fps");
    }
    assert!(!read.is_finished(), "the preview stream ended");
    read.abort();
}

/// The scale of a session belongs to one image size.
#[tokio::test]
async fn fr_cap_002_a_session_keeps_its_image_size() {
    let station = station("size").await;
    let body = json!({"title": "Mode", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(station.port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    wait_for_rate(station.port, 20.0).await;
    let uri = format!("{CAMERA}/mode");
    let other = mode(320, 240, 1);
    let (status, answer) = json_request(station.port, "PUT", &uri, Some(other)).await;
    assert_eq!(status, 400, "{answer}");
    assert!(
        answer.to_string().contains("End the session first"),
        "{answer}"
    );
    wait_for_rate(station.port, 20.0).await;
}
