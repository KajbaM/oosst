//! FR-CAL-003 (docs/10 §6.2): the camera performance reports the
//! sharpness, the contrast and the blur estimate of the tracked circle.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const BASE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);

async fn quality(name: &str, blur_sigma: f64) -> Value {
    let folder = std::env::temp_dir().join(format!("oosst-quality-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let mut scenario: Value =
        serde_json::from_str(&std::fs::read_to_string(BASE).expect("scenario")).expect("json");
    scenario["lighting"]["blur_sigma"] = json!(blur_sigma);
    let path = folder.join("quality.json");
    std::fs::write(&path, scenario.to_string()).expect("write scenario");
    let station = start(&folder, &["--simulate", &path.to_string_lossy()]).await;
    let body =
        json!({"title": "Quality", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(station.port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let (_, doc) = json_request(station.port, "GET", "/api/v1/diagnostics", None).await;
        let quality = doc["camera"]["performance"]["image_quality"].clone();
        if !quality.is_null() {
            return quality;
        }
        assert!(Instant::now() < deadline, "no image quality: {doc}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test]
async fn fr_cal_003_camera_reports_sharpness_contrast_and_blur() {
    // Optical blur σ = 1 px: the edge is about 2.85 px wide, not sharp.
    let soft = quality("soft", 1.0).await;
    let width = soft["edge_width_px"].as_f64().expect("edge width");
    assert!((2.3..=3.4).contains(&width), "{soft}");
    assert_eq!(soft["sharp"], false, "{soft}");
    // Paper 200 and black 25 grey levels: contrast about 175 / 255.
    let contrast = soft["contrast"].as_f64().expect("contrast");
    assert!((0.6..=0.75).contains(&contrast), "{soft}");
    assert_eq!(soft["contrast_ok"], true);

    // σ = 0.3 px: sharp.
    let sharp = quality("sharp", 0.3).await;
    let width = sharp["edge_width_px"].as_f64().expect("edge width");
    assert!(width < 2.0, "{sharp}");
    assert_eq!(sharp["sharp"], true, "{sharp}");
}
