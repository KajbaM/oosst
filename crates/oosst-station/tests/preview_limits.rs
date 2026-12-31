//! Per-client preview limits (FR-SET-001, docs/08 §8.2): the MJPEG preview
//! stream takes `max_fps` and `max_width` (scope client) as query
//! parameters. The station sends no more frames than `max_fps` and no frame
//! wider than `max_width`, and refuses a value outside the schema range.

mod common;

use common::{http, json_request, start};
use serde_json::json;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);
const CAMERA: &str = "oosst-sim-camera";

/// The response bytes of an HTTP/1.0 request during `window` (HTTP/1.0
/// has no chunked transfer coding, so the body is the multipart stream).
async fn read_for(port: u16, path: &str, window: Duration) -> Vec<u8> {
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connection");
    let request = format!("GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n\r\n");
    stream.write_all(request.as_bytes()).await.expect("request");
    let mut out = Vec::new();
    let mut buffer = vec![0u8; 1 << 16];
    let deadline = tokio::time::Instant::now() + window;
    while let Ok(Ok(n)) = tokio::time::timeout_at(deadline, stream.read(&mut buffer)).await {
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buffer[..n]);
    }
    out
}

fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| at + from)
}

/// The complete JPEG parts of a multipart body.
fn jpeg_parts(body: &[u8]) -> Vec<&[u8]> {
    let mut parts = Vec::new();
    let mut at = 0;
    while let Some(header) = find(body, b"Content-Length: ", at) {
        let start = header + b"Content-Length: ".len();
        let Some(end) = find(body, b"\r\n\r\n", start) else {
            break;
        };
        let length: usize = std::str::from_utf8(&body[start..end])
            .ok()
            .and_then(|text| text.trim().parse().ok())
            .expect("content length");
        let data = end + 4;
        let Some(part) = body.get(data..data + length) else {
            break;
        };
        parts.push(part);
        at = data + length;
    }
    parts
}

/// The complete pictures of a `framing=length` answer, and its header.
fn length_frames(answer: &[u8]) -> (String, Vec<&[u8]>) {
    let body = find(answer, b"\r\n\r\n", 0).expect("header") + 4;
    let head = String::from_utf8_lossy(&answer[..body]).into_owned();
    let mut frames = Vec::new();
    let mut rest = &answer[body..];
    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        let length = u32::from_le_bytes(*length) as usize;
        let Some((frame, next)) = after.split_at_checked(length) else {
            break;
        };
        frames.push(frame);
        rest = next;
    }
    (head, frames)
}

#[tokio::test]
async fn fr_set_001_preview_stream_follows_the_client_limits() {
    let folder = std::env::temp_dir().join(format!("oosst-preview-limits-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;
    let base = format!("/api/v1/devices/cameras/{CAMERA}/preview");

    // A value outside the schema range is refused (A10).
    let refused = read_for(
        port,
        &format!("{base}?max_width=5000"),
        Duration::from_secs(3),
    )
    .await;
    let head = String::from_utf8_lossy(&refused);
    assert!(head.starts_with("HTTP/1.0 400"), "{head}");
    assert!(head.contains("preview.max_width"), "{head}");

    // The defaults: the 640 px MJPEG frames as the camera sent them.
    let body = read_for(port, &base, Duration::from_secs(3)).await;
    let parts = jpeg_parts(&body);
    assert!(parts.len() >= 10, "{} default frames", parts.len());
    let first = image::load_from_memory(parts[0]).expect("jpeg");
    assert_eq!((first.width(), first.height()), (640, 480));

    // 5 fps and 320 px: at most 5 frames each second, each 320 px wide.
    let window = Duration::from_secs(4);
    let body = read_for(port, &format!("{base}?max_fps=5&max_width=320"), window).await;
    let parts = jpeg_parts(&body);
    assert!(
        (10..=22).contains(&parts.len()),
        "{} frames in 4 s at 5 fps",
        parts.len()
    );
    for part in &parts {
        let frame = image::load_from_memory(part).expect("jpeg");
        assert_eq!((frame.width(), frame.height()), (320, 240));
    }

    // FR-COACH-002: the stream of the UI has the length before each picture.
    let answer = read_for(
        port,
        &format!("{base}?max_fps=5&max_width=320&framing=length"),
        window,
    )
    .await;
    let (head, frames) = length_frames(&answer);
    assert!(
        head.contains("content-type: application/octet-stream"),
        "{head}"
    );
    assert!(
        (10..=22).contains(&frames.len()),
        "{} frames in 4 s at 5 fps",
        frames.len()
    );
    for frame in &frames {
        let frame = image::load_from_memory(frame).expect("jpeg");
        assert_eq!((frame.width(), frame.height()), (320, 240));
    }
    let refused = read_for(
        port,
        &format!("{base}?framing=other"),
        Duration::from_secs(3),
    )
    .await;
    assert!(refused.starts_with(b"HTTP/1.0 400"));
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A client that shares the capture of another preview client keeps its
/// stream when that client leaves: it starts the capture again.
#[tokio::test]
async fn fr_set_001_shared_preview_continues_after_the_first_client_leaves() {
    let folder = std::env::temp_dir().join(format!("oosst-preview-share-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;
    let base = format!("/api/v1/devices/cameras/{CAMERA}/preview");
    let first = tokio::spawn({
        let base = base.clone();
        async move { read_for(port, &base, Duration::from_secs(2)).await }
    });
    tokio::time::sleep(Duration::from_millis(800)).await;
    // The second client reads for 4 s. The first client leaves after
    // 1.2 s of that time.
    let second = read_for(port, &format!("{base}?max_fps=10"), Duration::from_secs(4)).await;
    let first = first.await.expect("first client");
    assert!(jpeg_parts(&first).len() >= 10, "first client");
    let parts = jpeg_parts(&second);
    assert!(
        parts.len() >= 35,
        "{} frames in 4 s at 10 fps; the stream stopped with the first client",
        parts.len()
    );
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// NFR-USA-005 "The reason of a preview without a picture": the answer has
/// the reason of the station, for example that the camera is in use or that
/// the user has no access rights.
#[tokio::test]
async fn nfr_usa_005_a_preview_without_a_picture_gives_the_reason() {
    let folder = std::env::temp_dir().join(format!("oosst-preview-reason-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;
    let (status, body) = json_request(
        port,
        "POST",
        "/api/v1/simulator/events",
        Some(json!({"type": "camera_disconnect", "t_s": 0.0, "duration_s": 20.0})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let path = format!("/api/v1/devices/cameras/{CAMERA}/preview");
    let (status, body) = http(port, "GET", &path, None).await.expect("answer");
    let reason = String::from_utf8_lossy(&body);
    assert_eq!(status, 503, "{reason}");
    assert!(reason.contains("disconnected"), "{reason}");
}

/// NFR-LAT-002 "Preview on a slow network": a client that does not read its
/// preview for 3 s holds only the pictures that are on their way. The
/// station leaves out the others, so the client does not get old pictures.
/// Windows has no limit for the data that the system takes.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn nfr_lat_002_a_slow_client_does_not_get_old_preview_pictures() {
    let folder = std::env::temp_dir().join(format!("oosst-preview-slow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;
    let socket = tokio::net::TcpSocket::new_v4().expect("socket");
    socket
        .set_recv_buffer_size(16 * 1024)
        .expect("small buffer");
    let mut stream = socket
        .connect(([127, 0, 0, 1], port).into())
        .await
        .expect("connection");
    let camera = format!("/api/v1/devices/cameras/{CAMERA}");
    let request = format!("GET {camera}/preview HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n");
    stream.write_all(request.as_bytes()).await.expect("request");
    stream.read_exact(&mut [0; 16]).await.expect("first bytes");
    tokio::time::sleep(Duration::from_secs(3)).await;
    let (status, performance) =
        json_request(port, "GET", &format!("{camera}/performance"), None).await;
    assert_eq!(status, 200, "{performance}");
    // At 25 pictures/s, the preview made about 75 pictures in this time.
    let sent = performance["preview_sent"].as_u64().expect("sent");
    let dropped = performance["backpressure_drops"].as_u64().expect("dropped");
    assert!((1..=8).contains(&sent), "{sent} pictures wait");
    assert!(dropped >= 20, "{dropped} pictures left out");
}
