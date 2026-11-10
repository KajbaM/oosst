//! Debug outputs on demand (FR-DET-012, docs/08 §8.2, docs/17 §3.5).
//!
//! The test starts the station binary with the simulated camera and opens
//! the camera preview. Then it checks the debug channel:
//!
//! - Without a `preview.config` debug mode, the vision thread collects no
//!   debug data: the debug frame counter stays at 0.
//! - With `debug: "all"`, `preview.debug` messages on the `preview`
//!   channel carry the debug vectors (ROI, candidates, fused circle) and
//!   the calibrated centre crosshair.
//! - The threshold-mask PNG comes at no more than 5 fps.
//! - When the client sets `debug: "raw"`, the debug collection stops.

mod common;

use common::{json_request, start};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_tungstenite::tungstenite::Message;

const SCENARIO: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);
const CAMERA: &str = "oosst-sim-camera";

async fn performance(port: u16) -> Value {
    let path = format!("/api/v1/devices/cameras/{CAMERA}/performance");
    let (status, body) = json_request(port, "GET", &path, None).await;
    assert_eq!(status, 200, "GET {path}: {body}");
    body
}

async fn debug_frames(port: u16) -> u64 {
    performance(port).await["debug"]["frames"]
        .as_u64()
        .expect("debug frame counter")
}

#[tokio::test]
async fn fr_det_012_debug_data_follows_preview_config_only() {
    let folder = std::env::temp_dir().join(format!("oosst-debug-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let station = start(&folder, &["--simulate", SCENARIO]).await;
    let port = station.port;

    // Open the preview stream and read it in the background.
    let mut preview = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("preview connection");
    let request = format!(
        "GET /api/v1/devices/cameras/{CAMERA}/preview HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"
    );
    preview
        .write_all(request.as_bytes())
        .await
        .expect("preview request");
    let reader = tokio::spawn(async move {
        let mut buffer = vec![0u8; 1 << 16];
        while matches!(preview.read(&mut buffer).await, Ok(n) if n > 0) {}
    });

    let url = format!("ws://127.0.0.1:{port}/api/v1/ws");
    let (mut socket, _) = tokio_tungstenite::connect_async(url)
        .await
        .expect("websocket");
    let hello = json!({"type": "hello", "data": {"protocol": "oosst.v1", "client_id": "debug-test",
        "client_name": "Debug test", "want": ["preview"]}});
    socket
        .send(Message::text(hello.to_string()))
        .await
        .expect("hello");

    // No debug request: the vision thread does no debug collection.
    let deadline = Instant::now() + Duration::from_secs(10);
    while performance(port).await["processed"].as_u64().unwrap_or(0) < 100 {
        assert!(
            Instant::now() < deadline,
            "the pipeline processes no frames"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(
        debug_frames(port).await,
        0,
        "no debug work without a request"
    );

    let config = json!({"type": "preview.config", "id": 1, "data": {"debug": "all"}});
    socket
        .send(Message::text(config.to_string()))
        .await
        .expect("preview.config");
    let started = Instant::now();
    let window = Duration::from_secs(2);
    let (mut acked, mut messages, mut masks) = (false, 0u32, Vec::new());
    while let Ok(Some(Ok(message))) =
        tokio::time::timeout_at((started + window).into(), socket.next()).await
    {
        let Message::Text(text) = message else {
            continue;
        };
        let message: Value = serde_json::from_str(text.as_str()).expect("JSON");
        match message["type"].as_str() {
            Some("ack") if message["id"] == 1 => {
                assert_eq!(message["data"]["ok"], true, "{message}");
                acked = true;
            }
            Some("preview.debug") => {
                messages += 1;
                let data = &message["data"];
                assert_eq!(
                    (data["w"].as_u64(), data["h"].as_u64()),
                    (Some(640), Some(480))
                );
                // The calibrated centre crosshair: p0 adjusted for Z in
                // raw pixels (docs/08 §8.2); the scenario has zero 0.
                assert_eq!(
                    data["centres"],
                    json!([{"target_id": "issf_10m_air_pistol", "u": 319.5, "v": 239.5}])
                );
                let call = &data["calls"][0];
                assert!(
                    call["roi"]["x1"].as_u64() > call["roi"]["x0"].as_u64(),
                    "{call}"
                );
                assert!(call["per_method"].as_array().is_some_and(|m| !m.is_empty()));
                for method in call["per_method"].as_array().into_iter().flatten() {
                    assert!(method["mask"].get("data").is_none(), "raw mask bytes");
                    if let Some(png) = method["mask"]["png"].as_str() {
                        assert!(png.starts_with("iVBORw0KGgo"), "PNG signature");
                        masks.push(started.elapsed());
                    }
                }
                // The all mode asks for the D2 edge points (an empty
                // list when D2 found no fit).
                assert_eq!(data["request"]["edges"], true);
                assert!(call["per_method"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .all(|m| m["edges"].is_array()));
            }
            _ => {}
        }
    }
    assert!(acked, "preview.config is acknowledged");
    assert!(
        messages >= 10,
        "debug vectors follow the preview: {messages}"
    );
    assert!(!masks.is_empty(), "the mask mode sends PNG thumbnails");
    assert!(masks.len() <= 11, "mask PNG at most 5 fps: {}", masks.len());
    assert!(debug_frames(port).await > 0);

    let config = json!({"type": "preview.config", "id": 2, "data": {"debug": "raw"}});
    socket
        .send(Message::text(config.to_string()))
        .await
        .expect("preview.config");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let stopped = debug_frames(port).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(
        debug_frames(port).await,
        stopped,
        "raw stops the debug work"
    );
    reader.abort();
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
