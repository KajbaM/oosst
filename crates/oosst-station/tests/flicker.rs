//! FR-PAR-011 (docs/06 §5.3): the station measures the light modulation of
//! the camera frames and warns about flickering light in the camera
//! performance and in the readiness check.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const BASE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../testdata/scenarios/basic_ap10.json"
);

/// The base scenario (100 fps) with a light modulation.
fn scenario(folder: &std::path::Path, hz: f64, amplitude: f64) -> String {
    let mut value: Value =
        serde_json::from_str(&std::fs::read_to_string(BASE).expect("scenario")).expect("json");
    value["lighting"]["flicker_hz"] = json!(hz);
    value["lighting"]["flicker_amplitude"] = json!(amplitude);
    let path = folder.join("flicker.json");
    std::fs::write(&path, value.to_string()).expect("write scenario");
    path.to_string_lossy().into_owned()
}

/// The flicker report of a camera session, once it has one, the camera
/// readiness item, and the camera and simulator diagnostics for failure
/// messages.
async fn flicker_of(folder_name: &str, hz: f64, amplitude: f64) -> (Value, Value, Value) {
    let folder = std::env::temp_dir().join(format!(
        "oosst-flicker-{folder_name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let station = start(&folder, &["--simulate", &scenario(&folder, hz, amplitude)]).await;
    let port = station.port;
    let body =
        json!({"title": "Flicker", "target_id": "issf_10m_air_pistol", "input_mode": "camera"});
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 200, "{session}");
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let (_, doc) = json_request(port, "GET", "/api/v1/diagnostics", None).await;
        let report = doc["camera"]["performance"]["flicker"].clone();
        if !report.is_null() {
            let (_, ready) = json_request(
                port,
                "GET",
                "/api/v1/readiness?target_id=issf_10m_air_pistol",
                None,
            )
            .await;
            let context = json!({
                "performance": doc["camera"]["performance"],
                "simulator": doc["simulator"],
            });
            return (report, ready["camera"].clone(), context);
        }
        assert!(Instant::now() < deadline, "no flicker report: {doc}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test]
async fn fr_par_011_flickering_light_warns_and_steady_light_does_not() {
    // 120 Hz light at 100 fps oscillates at 20 Hz in the frame means.
    let (report, camera, context) = flicker_of("120", 120.0, 0.05).await;
    assert_eq!(report["light_hz"], 120.0, "{report}");
    assert!(
        (report["alias_hz"].as_f64().unwrap_or(0.0) - 20.0).abs() < 0.5,
        "{report}"
    );
    let amplitude = report["amplitude_pct"].as_f64().unwrap_or(0.0);
    assert!((3.0..=6.0).contains(&amplitude), "{report}");
    assert_eq!(report["warn"], true);
    assert_eq!(camera["status"], "warn", "{camera} {context}");
    assert_eq!(camera["flicker"]["warn"], true);

    let (steady, camera, context) = flicker_of("steady", 0.0, 0.0).await;
    assert_eq!(steady["warn"], false, "{steady}");
    assert!(
        steady["amplitude_pct"].as_f64().unwrap_or(9.0) < 2.0,
        "{steady}"
    );
    assert_ne!(camera["status"], "warn", "{camera} {context}");
}
