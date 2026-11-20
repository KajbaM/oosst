//! Source layer of each setting over REST (FR-SET-012, docs/14 §6).

mod common;

use common::{json_request, start};
use serde_json::json;

#[tokio::test]
async fn fr_set_012_settings_answer_names_the_source_layer() {
    let folder = std::env::temp_dir().join(format!("oosst-sources-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    let station = start(&folder, &[]).await;
    let port = station.port;
    let (status, app) = json_request(port, "GET", "/api/v1/settings/app", None).await;
    assert_eq!(status, 200, "{app}");
    assert!(
        app["sources"].get("metrics.followthrough_ms").is_none(),
        "{}",
        app["sources"]
    );

    let (status, app) = json_request(
        port,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"metrics": {"followthrough_ms": 700}})),
    )
    .await;
    assert_eq!(status, 200, "{app}");
    assert_eq!(app["sources"]["metrics.followthrough_ms"], "app");

    let (status, row) = json_request(
        port,
        "POST",
        "/api/v1/equipment",
        Some(json!({"name": "Club pistol", "detection": {"d1": {"threshold": 70}}})),
    )
    .await;
    assert_eq!(status, 201, "{row}");
    let (status, body) = json_request(
        port,
        "PUT",
        "/api/v1/equipment/current",
        Some(json!({"id": row["id"]})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let (_, app) = json_request(port, "GET", "/api/v1/settings/app", None).await;
    assert_eq!(app["sources"]["d1.threshold"], "equipment");
    assert_eq!(app["settings"]["d1"]["threshold"], 70);

    // A reset removes the app entry.
    let (_, app) = json_request(
        port,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"metrics": {"followthrough_ms": null}})),
    )
    .await;
    assert!(app["sources"].get("metrics.followthrough_ms").is_none());
}
