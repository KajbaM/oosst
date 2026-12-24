//! FR-CAL-003 (docs/10 §6.2): the camera performance reports the
//! sharpness, the contrast and the blur estimate of the tracked circle.

mod common;

use common::{json_request, start, Station};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const BASE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);

/// A simulated camera session with an optical blur and a settings patch.
async fn camera(name: &str, blur_sigma: f64, settings: Value) -> Station {
    let folder = std::env::temp_dir().join(format!("oosst-quality-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let mut scenario: Value =
        serde_json::from_str(&std::fs::read_to_string(BASE).expect("scenario")).expect("json");
    scenario["lighting"]["blur_sigma"] = json!(blur_sigma);
    let path = folder.join("quality.json");
    std::fs::write(&path, scenario.to_string()).expect("write scenario");
    let station = start(&folder, &["--simulate", &path.to_string_lossy()]).await;
    let (status, answer) = json_request(
        station.port,
        "PATCH",
        "/api/v1/settings/app",
        Some(settings),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let body =
        json!({"title": "Quality", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(station.port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    station
}

/// Reads the image quality until `accept` takes it.
async fn wait_for(station: &Station, what: &str, accept: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let (_, doc) = json_request(station.port, "GET", "/api/v1/diagnostics", None).await;
        let quality = doc["camera"]["performance"]["image_quality"].clone();
        if accept(&quality) {
            return quality;
        }
        assert!(Instant::now() < deadline, "no {what}: {doc}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn quality(name: &str, blur_sigma: f64, settings: Value) -> Value {
    let station = camera(name, blur_sigma, settings).await;
    wait_for(&station, "image quality", |quality| !quality.is_null()).await
}

#[tokio::test]
async fn fr_cal_003_camera_reports_sharpness_contrast_and_blur() {
    // Optical blur σ = 1 px: the edge is about 2.85 px wide, not sharp.
    let soft = quality("soft", 1.0, json!({})).await;
    let width = soft["edge_width_px"].as_f64().expect("edge width");
    assert!((2.3..=3.4).contains(&width), "{soft}");
    assert_eq!(soft["sharp"], false, "{soft}");
    // Paper 200 and black 25 grey levels: contrast about 175 / 255.
    let contrast = soft["contrast"].as_f64().expect("contrast");
    assert!((0.6..=0.75).contains(&contrast), "{soft}");
    assert_eq!(soft["contrast_ok"], true);

    // σ = 0.3 px: sharp.
    let sharp = quality("sharp", 0.3, json!({})).await;
    let width = sharp["edge_width_px"].as_f64().expect("edge width");
    assert!(width < 2.0, "{sharp}");
    assert_eq!(sharp["sharp"], true, "{sharp}");
}

#[tokio::test]
async fn fr_cal_003_focus_value_works_far_out_of_focus_and_without_the_spike_filter() {
    let settings = json!({"gate": {"spike_filter": false}});
    let far = quality("far", 5.0, settings.clone()).await;
    let width = far["edge_width_px"].as_f64().expect("edge width");
    assert!((10.0..=16.0).contains(&width), "{far}");
    let focus = far["focus_pct"].as_f64().expect("focus");
    assert!((7.0..=14.0).contains(&focus), "{far}");

    let near = quality("near", 0.3, settings).await;
    let focus = near["focus_pct"].as_f64().expect("focus");
    assert!(focus > 64.0, "{near}");
}

#[tokio::test]
async fn fr_cal_003_a_lost_target_gives_no_old_image_quality() {
    // The simulated shooter lowers the pistol between two shots.
    let station = camera("lost", 0.3, json!({})).await;
    wait_for(&station, "image quality", |quality| !quality.is_null()).await;
    wait_for(&station, "end of the value", Value::is_null).await;
    wait_for(&station, "new value", |quality| !quality.is_null()).await;
    // A capture that ended gives no value of its last frame.
    let end = json!({"name": "session.end"});
    let (status, answer) =
        json_request(station.port, "POST", "/api/v1/session/action", Some(end)).await;
    assert_eq!(status, 200, "{answer}");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let (_, doc) = json_request(station.port, "GET", "/api/v1/diagnostics", None).await;
        let performance = &doc["camera"]["performance"];
        if performance["running"] == false {
            assert!(performance["image_quality"].is_null(), "{performance}");
            break;
        }
        assert!(Instant::now() < deadline, "the capture runs: {doc}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
