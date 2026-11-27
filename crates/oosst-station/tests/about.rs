//! FR-SET-010 and FR-DATA-008: the about data with the licence and the
//! source (AGPL-3.0-or-later §13), the licence texts, and the diagnostics
//! bundle download.

mod common;

use common::{http, json_request, start};

#[tokio::test]
async fn fr_set_010_fr_data_008_about_licence_and_diagnostics_bundle() {
    let folder = std::env::temp_dir().join(format!("oosst-about-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let station = start(&folder, &[]).await;
    let port = station.port;

    let (status, about) = json_request(port, "GET", "/api/v1/about", None).await;
    assert_eq!(status, 200, "{about}");
    assert_eq!(about["license"], "AGPL-3.0-or-later");
    assert_eq!(about["version"], env!("CARGO_PKG_VERSION"));
    // AGPL-3.0-or-later §13 source link (docs/21 A-REL-1).
    assert_eq!(about["repository"], "https://github.com/KajbaM/oosst");
    assert!(
        about["core_version"].is_string() && about["library_schema"].is_number(),
        "{about}"
    );

    let (status, license) = http(port, "GET", "/api/v1/about/license", None)
        .await
        .expect("licence");
    assert_eq!(status, 200);
    assert!(String::from_utf8_lossy(&license).contains("GNU AFFERO GENERAL PUBLIC LICENSE"));

    // The third-party file is there only when it is installed.
    let (status, third) = http(port, "GET", "/api/v1/about/third-party", None)
        .await
        .expect("third party");
    if about["third_party_available"] == true {
        assert_eq!(status, 200);
        assert!(String::from_utf8_lossy(&third).contains("third-party"));
    } else {
        assert_eq!(status, 404);
    }

    // The loopback client is the owner and gets the bundle.
    let (status, bundle) = json_request(port, "GET", "/api/v1/diagnostics/bundle", None).await;
    assert_eq!(status, 200);
    assert_eq!(bundle["schema"], "oosst.diagnostics_bundle.v1");
    assert_eq!(bundle["about"]["license"], "AGPL-3.0-or-later");
    assert!(
        bundle["diagnostics"]["station"]["version"].is_string(),
        "{bundle}"
    );
    assert!(bundle["settings"]["app"]["storage"].is_object(), "{bundle}");
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}

/// FR-SET-010: `station.log_level` applies at once (apply `live`).
#[tokio::test]
async fn fr_set_010_log_level_applies_live() {
    let folder = std::env::temp_dir().join(format!("oosst-log-level-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");
    let station = start(&folder, &[]).await;
    let port = station.port;
    let level = |doc: &serde_json::Value| doc["station"]["log_level"].clone();
    let (_, doc) = json_request(port, "GET", "/api/v1/diagnostics", None).await;
    assert_eq!(level(&doc), "info", "{}", doc["station"]);
    let (status, body) = json_request(
        port,
        "PATCH",
        "/api/v1/settings/app",
        Some(serde_json::json!({"station": {"log_level": "debug"}})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let (_, doc) = json_request(port, "GET", "/api/v1/diagnostics", None).await;
    assert_eq!(level(&doc), "debug", "{}", doc["station"]);
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
