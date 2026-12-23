//! Custom targets over REST (FR-SCO-008, FR-SCO-001; docs/07 §3,
//! docs/17 §4.3). The tests start the station binary with a temporary
//! library.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};

fn folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    folder
}

/// A club target: the built-in air pistol target with another name.
async fn club_target(port: u16) -> Value {
    let (status, mut document) =
        json_request(port, "GET", "/api/v1/targets/issf_10m_air_pistol", None).await;
    assert_eq!(status, 200, "{document}");
    document["name"] = json!("Club pistol");
    document
}

async fn action(port: u16, name: &str) {
    let body = Some(json!({"name": name}));
    let (status, answer) = json_request(port, "POST", "/api/v1/session/action", body).await;
    assert_eq!(status, 200, "{name}: {answer}");
}

#[tokio::test]
async fn fr_sco_008_custom_target_create_patch_export_and_delete() {
    let folder = folder("custom-targets");
    let station = start(&folder, &[]).await;
    let port = station.port;
    let document = club_target(port).await;

    let (status, row) = json_request(port, "POST", "/api/v1/targets", Some(document.clone())).await;
    assert_eq!(status, 201, "{row}");
    let id = row["id"].as_str().expect("id").to_owned();
    assert!(id.starts_with("custom_"));
    assert_eq!(row["version"], 1);
    assert_eq!(row["target"]["id"], id);

    let (_, list) = json_request(port, "GET", "/api/v1/targets", None).await;
    let items = list.as_array().expect("list");
    assert_eq!(
        items
            .iter()
            .filter(|item| item["source"] == "builtin")
            .count(),
        5
    );
    assert!(items.iter().any(|item| item["id"] == id
        && item["source"] == "custom"
        && item["name"] == "Club pistol"));

    // A merge patch changes the name and adds 1 to the version.
    let (status, row) = json_request(
        port,
        "PATCH",
        &format!("/api/v1/targets/{id}"),
        Some(json!({"name": "Club pistol 2"})),
    )
    .await;
    assert_eq!(status, 200, "{row}");
    assert_eq!(row["version"], 2);
    let (status, exported) =
        json_request(port, "GET", &format!("/api/v1/targets/{id}/export"), None).await;
    assert_eq!(status, 200);
    assert_eq!(exported["name"], "Club pistol 2");

    // Import gives a new id.
    let (status, imported) =
        json_request(port, "POST", "/api/v1/targets/import", Some(exported)).await;
    assert_eq!(status, 201, "{imported}");
    assert_ne!(imported["id"], json!(id));

    let (status, _) = json_request(port, "DELETE", &format!("/api/v1/targets/{id}"), None).await;
    assert_eq!(status, 204);
    let (status, _) = json_request(port, "GET", &format!("/api/v1/targets/{id}"), None).await;
    assert_eq!(status, 404);
}

#[tokio::test]
async fn fr_sco_008_refused_documents_and_read_only_builtins() {
    let folder = folder("custom-targets-refused");
    let station = start(&folder, &[]).await;
    let port = station.port;
    let mut document = club_target(port).await;
    document["black"]["diameter_mm"] = json!(-1.0);
    let (status, error) = json_request(port, "POST", "/api/v1/targets", Some(document)).await;
    assert_eq!(status, 400, "{error}");
    assert_eq!(error["error"]["code"], "invalid_args");
    assert!(error["error"]["details"]["problems"]
        .as_array()
        .is_some_and(|p| !p.is_empty()));
    let (_, list) = json_request(port, "GET", "/api/v1/targets", None).await;
    assert_eq!(list.as_array().map(Vec::len), Some(5));

    for (method, body) in [("PATCH", Some(json!({"name": "x"}))), ("DELETE", None)] {
        let (status, error) =
            json_request(port, method, "/api/v1/targets/issf_10m_air_pistol", body).await;
        assert_eq!(status, 409, "{method}: {error}");
    }
}

#[tokio::test]
async fn fr_sco_008_session_on_a_custom_target_and_in_use_refusal() {
    let folder = folder("custom-targets-session");
    let station = start(&folder, &[]).await;
    let port = station.port;
    let document = club_target(port).await;
    let (_, row) = json_request(port, "POST", "/api/v1/targets", Some(document)).await;
    let id = row["id"].as_str().expect("id").to_owned();
    let (status, session) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(json!({"title": "Club", "target_id": id})),
    )
    .await;
    assert_eq!(status, 200, "{session}");
    assert_eq!(session["target_id"], json!(id));
    // The open session uses the target: no change and no delete.
    let (status, _) = json_request(port, "DELETE", &format!("/api/v1/targets/{id}"), None).await;
    assert_eq!(status, 409);
    let (status, _) = json_request(
        port,
        "PATCH",
        &format!("/api/v1/targets/{id}"),
        Some(json!({"name": "Other"})),
    )
    .await;
    assert_eq!(status, 409);
    drop(station);

    // After a restart, the registry loads the target from the library.
    let station = start(&folder, &[]).await;
    let (status, document) =
        json_request(station.port, "GET", &format!("/api/v1/targets/{id}"), None).await;
    assert_eq!(status, 200, "{document}");
    assert_eq!(document["name"], "Club pistol");
}

/// The delete of the target of the last session does not stop the next
/// session: its stored row has a copy of the target.
#[tokio::test]
async fn fr_sco_008_delete_after_the_session_keeps_the_station_usable() {
    let folder = folder("custom-targets-deleted");
    let station = start(&folder, &[]).await;
    let port = station.port;
    let document = club_target(port).await;
    let (_, row) = json_request(port, "POST", "/api/v1/targets", Some(document)).await;
    let id = row["id"].as_str().expect("id").to_owned();
    let session = |target: &str| Some(json!({"title": "Club", "target_id": target}));
    let (status, first) = json_request(port, "POST", "/api/v1/session", session(&id)).await;
    assert_eq!(status, 200, "{first}");
    action(port, "session.end").await;
    let (status, _) = json_request(port, "DELETE", &format!("/api/v1/targets/{id}"), None).await;
    assert_eq!(status, 204);
    let (status, next) = json_request(
        port,
        "POST",
        "/api/v1/session",
        session("issf_10m_air_pistol"),
    )
    .await;
    assert_eq!(status, 200, "{next}");
    let old = first["session_id"].as_str().expect("session id");
    let (status, stored) =
        json_request(port, "GET", &format!("/api/v1/sessions/{old}"), None).await;
    assert_eq!(status, 200, "{stored}");
}

/// FR-MOD-008: the target of a later phase is in use from the start of the
/// session, and a preset with a missing target does not start.
#[tokio::test]
async fn fr_mod_008_targets_of_later_phases_are_checked_and_in_use() {
    let folder = folder("custom-targets-phases");
    let station = start(&folder, &[]).await;
    let port = station.port;
    let document = club_target(port).await;
    let (_, row) = json_request(port, "POST", "/api/v1/targets", Some(document)).await;
    let id = row["id"].as_str().expect("id").to_owned();
    let (_, mut preset) =
        json_request(port, "GET", "/api/v1/presets/issf_25m_pistol_full", None).await;
    let last = preset["phases"].as_array().expect("phases").len() - 1;
    preset["phases"][last]["target_id"] = json!(id);
    preset["name"] = json!("Club finish");
    let (status, row) = json_request(port, "POST", "/api/v1/presets", Some(preset)).await;
    assert_eq!(status, 201, "{row}");
    let body = json!({"title": "Phases", "target_id": "issf_25m_precision_pistol",
        "preset": row["id"]});
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(body.clone())).await;
    assert_eq!(status, 200, "{session}");
    assert_ne!(session["target_id"], json!(id));
    let target = format!("/api/v1/targets/{id}");
    let (status, _) = json_request(port, "DELETE", &target, None).await;
    assert_eq!(status, 409, "a later phase uses the target");
    action(port, "session.cancel").await;
    let (status, _) = json_request(port, "DELETE", &target, None).await;
    assert_eq!(status, 204);
    let (status, error) = json_request(port, "POST", "/api/v1/session", Some(body)).await;
    assert_eq!(status, 409, "{error}");
    assert!(error.to_string().contains(&id), "{error}");
}
