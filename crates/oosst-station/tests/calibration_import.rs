//! The camera calibrations of the station settings file become `import`
//! versions of the current equipment profile at startup (FR-CAL-015,
//! docs/16 §4.7a). A second start with the same values adds no version.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};

const TARGET: &str = "issf_10m_air_pistol";

async fn get(port: u16, path: &str) -> Value {
    let (status, body) = json_request(port, "GET", path, None).await;
    assert_eq!(status, 200, "GET {path}: {body}");
    body
}

#[tokio::test]
async fn fr_cal_015_startup_imports_the_settings_file_calibrations() {
    let folder = std::env::temp_dir().join(format!("oosst-calib-import-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let settings = json!({
        "selected_device_id": "oosst-test-camera",
        "calibrations": {
            format!("oosst-test-camera|{TARGET}"): {
                "target_id": TARGET, "px_per_nominal_mm": 2.5,
                "image_width": 640, "image_height": 480,
                "zero_x_mm": 1.0, "zero_y_mm": -0.5
            },
            format!("other-camera|{TARGET}"): {
                "target_id": TARGET, "px_per_nominal_mm": 9.0,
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

    let current_path = format!("/api/v1/calibration-profiles/current?target_id={TARGET}");
    let profile_id = {
        let station = start(&folder, &[]).await;
        let current = get(station.port, &current_path).await;
        let version = &current["version"];
        assert_eq!(version["reason"], "import", "{current}");
        assert_eq!(version["parent_id"], Value::Null);
        assert_eq!(version["params"]["scale"]["mode"], "locked");
        assert_eq!(version["params"]["scale"]["s_locked"], 2.5);
        assert_eq!(version["params"]["zero_mm"], json!([1.0, -0.5]));
        current["profile"]["id"]
            .as_str()
            .expect("profile")
            .to_owned()
    };

    // The same values at the next start: no new version.
    let station = start(&folder, &[]).await;
    let versions = get(
        station.port,
        &format!("/api/v1/calibration-profiles/{profile_id}/versions"),
    )
    .await;
    assert_eq!(
        versions["versions"].as_array().map(Vec::len),
        Some(1),
        "{versions}"
    );
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
