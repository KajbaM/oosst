//! The New session request with shooter, equipment, discipline and fire
//! mode (FR-SES-001, FR-SCO-006, FR-SHOT-004; docs/17 §3.7, §4.4). The test
//! starts the station binary with a temporary library.

mod common;

use common::{http, json_request, start};
use serde_json::{json, Value};

fn folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    folder
}

async fn create(port: u16, path: &str, body: Value) -> String {
    let (status, row) = json_request(port, "POST", path, Some(body)).await;
    assert_eq!(status, 201, "{row}");
    row["id"].as_str().expect("id").to_owned()
}

async fn end(port: u16) {
    let (status, body) = json_request(
        port,
        "POST",
        "/api/v1/session/action",
        Some(json!({"name": "session.end"})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test]
async fn fr_ses_001_new_session_takes_all_overrides() {
    let folder = folder("session-setup");
    let station = start(&folder, &[]).await;
    let port = station.port;
    let shooter = create(port, "/api/v1/shooters", json!({"name": "Ana"})).await;
    let archived = create(port, "/api/v1/shooters", json!({"name": "Bor"})).await;
    let (status, _) = json_request(
        port,
        "PATCH",
        &format!("/api/v1/shooters/{archived}"),
        Some(json!({"archived": true})),
    )
    .await;
    assert_eq!(status, 200);
    let equipment = create(
        port,
        "/api/v1/equipment",
        json!({"name": "Centre fire", "gun_type": "pistol_cf", "projectile_mm": 7.62}),
    )
    .await;
    let (_, list) = json_request(port, "GET", "/api/v1/equipment", None).await;
    let default_id = list["current_id"].as_str().expect("current").to_owned();
    assert_ne!(default_id, equipment);

    // Invalid ids are refused, and no session is created (FR-SES-001).
    for (body, message) in [
        (json!({"shooter_id": "nobody"}), "Unknown shooter id"),
        (json!({"shooter_id": archived}), "archived"),
        (json!({"equipment_id": "none"}), "Unknown equipment id"),
        (
            json!({"discipline_id": "1m_darts"}),
            "Unknown discipline id",
        ),
        (json!({"fire_mode": "laser"}), "fire_mode"),
    ] {
        let (status, text) = http(port, "POST", "/api/v1/session", Some(&body))
            .await
            .expect("request");
        let text = String::from_utf8_lossy(&text);
        assert_eq!(status, 400, "{body}: {text}");
        assert!(text.contains(message), "{body}: {text}");
    }
    let (_, idle) = json_request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(idle["status"], "idle");

    let (status, session) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(
            json!({"title": "Setup", "shooter_id": shooter, "equipment_id": equipment,
            "discipline_id": "25m_center_fire_pistol", "fire_mode": "cartridge",
            "overrides": {"projectile_mm": 9.0}}),
        ),
    )
    .await;
    assert_eq!(status, 200, "{session}");
    // The discipline gives the target; the session override wins.
    assert_eq!(session["target_id"], "issf_25m_precision_pistol");
    assert_eq!(session["projectile_mm"], 9.0);
    // The session fire mode comes from its shots (FR-SHOT-015): none yet.
    assert_eq!(session["fire_mode"], Value::Null);
    let (_, list) = json_request(port, "GET", "/api/v1/equipment", None).await;
    assert_eq!(
        list["current_id"],
        equipment.as_str(),
        "selected as current"
    );
    let id = session["session_id"]
        .as_str()
        .expect("session id")
        .to_owned();
    let (status, row) = json_request(port, "GET", &format!("/api/v1/sessions/{id}"), None).await;
    assert_eq!(status, 200, "{row}");
    assert_eq!(row["shooter_id"], shooter.as_str());
    assert_eq!(row["equipment_id"], equipment.as_str());
    assert_eq!(row["discipline_id"], "25m_center_fire_pistol");
    assert_eq!(row["fire_mode"], Value::Null);
    assert_eq!(row["projectile_mm"], 9.0);
    // The equipment is fixed while the session runs.
    let (status, _) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(json!({"equipment_id": default_id})),
    )
    .await;
    assert_eq!(status, 409);
    let (_, list) = json_request(port, "GET", "/api/v1/equipment", None).await;
    assert_eq!(list["current_id"], equipment.as_str());
    end(port).await;

    // FR-SCO-006: without a session override the equipment override wins
    // over the discipline. Without both, the discipline value applies.
    let (status, session) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(json!({"discipline_id": "25m_center_fire_pistol"})),
    )
    .await;
    assert_eq!(status, 200, "{session}");
    assert_eq!(session["equipment_id"], equipment.as_str());
    assert_eq!(session["projectile_mm"], 7.62);
    // The microphone gives no session fire mode (FR-SHOT-015).
    assert_eq!(session["fire_mode"], Value::Null, "no shot yet");
    end(port).await;
    let (status, session) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(json!({"equipment_id": default_id, "discipline_id": "25m_center_fire_pistol"})),
    )
    .await;
    assert_eq!(status, 200, "{session}");
    assert_eq!(session["projectile_mm"], 9.65);
    assert_eq!(session["shooter_id"], Value::Null);
    end(port).await;
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}
