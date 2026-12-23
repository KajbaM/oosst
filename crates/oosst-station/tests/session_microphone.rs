//! FR-CAP-009: a camera session opens the selected microphone without a
//! command of the user. The station runs with real devices (no
//! `--simulate`), because the simulator starts its microphone itself. The
//! test hides the inputs of a Linux computer, so it records no sound there.
//! It accepts a failed open: the CI computers have no microphone.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const TARGET: &str = "issf_10m_air_pistol";

async fn audio(port: u16) -> Value {
    let (status, body) = json_request(port, "GET", "/api/v1/audio", None).await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn camera_session(port: u16) {
    let body = json!({"title": "Sound", "target_id": TARGET, "input_mode": "camera"});
    let (status, body) = json_request(port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test]
async fn fr_cap_009_a_camera_session_opens_the_microphone() {
    if cfg!(target_os = "linux") {
        std::env::set_var("PULSE_SERVER", "unix:/nonexistent");
        std::env::set_var("ALSA_CONFIG_PATH", "/dev/null");
    }
    let folder = std::env::temp_dir().join(format!("oosst-session-mic-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    // A camera session needs a selected camera with a scale. This camera is
    // not connected.
    let settings = json!({
        "selected_device_id": "oosst-test-camera",
        "calibrations": {
            format!("oosst-test-camera|{TARGET}"): {
                "target_id": TARGET, "px_per_nominal_mm": 2.5,
                "image_width": 640, "image_height": 480,
                "zero_x_mm": 0.0, "zero_y_mm": 0.0
            }
        }
    });
    std::fs::write(
        folder.join("station-settings.json"),
        serde_json::to_vec(&settings).expect("settings"),
    )
    .expect("settings file");
    let station = start(&folder, &[]).await;
    let port = station.port;

    // No capture before a session.
    let idle = audio(port).await;
    assert_eq!(idle["link"]["status"], "idle", "{idle}");
    assert_eq!(idle["stopped_by_user"], false, "{idle}");

    // The session opens the input. Without an input, the link is lost and
    // the station tries again.
    camera_session(port).await;
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let status = audio(port).await;
        let connected = status["link"]["status"] == "connected";
        if connected || status["link"]["retries"].as_u64() >= Some(1) {
            break;
        }
        assert!(Instant::now() < deadline, "no open of the input: {status}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // The user stops the capture: the running session and the next session
    // do not open the input again.
    let (code, body) = json_request(port, "POST", "/api/v1/audio/stop", None).await;
    assert_eq!(code, 200, "{body}");
    for next in [false, true] {
        if next {
            let end = Some(json!({"name": "session.end"}));
            let (code, body) = json_request(port, "POST", "/api/v1/session/action", end).await;
            assert_eq!(code, 200, "{body}");
            camera_session(port).await;
        }
        tokio::time::sleep(Duration::from_millis(1500)).await;
        let status = audio(port).await;
        assert_eq!(status["link"]["status"], "idle", "{status}");
        assert_eq!(status["stopped_by_user"], true, "{status}");
    }
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
