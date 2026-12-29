//! The New session request with shooter, equipment and discipline
//! (FR-SES-001, FR-SCO-006, FR-SHOT-015; docs/17 §3.7, §4.4), and the
//! removed field `fire_mode`. The test starts the station binary with a
//! temporary library.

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
async fn fr_ses_001_fr_hub_006_new_session_takes_all_overrides() {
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
    // FR-SES-001 "Refused setup creates no session": the removed field
    // `fire_mode` gives 400 `invalid_args` with the field, also for
    // `null` (FR-SHOT-015: the station labels each shot).
    for body in [
        json!({"fire_mode": "air"}),
        json!({"fire_mode": null}),
        json!({"title": "Setup", "fire_mode": "dry"}),
    ] {
        let (status, refused) =
            json_request(port, "POST", "/api/v1/session", Some(body.clone())).await;
        assert_eq!(status, 400, "{body}: {refused}");
        assert_eq!(refused["error"]["code"], "invalid_args", "{refused}");
        assert_eq!(
            refused["error"]["details"]["field"], "fire_mode",
            "{refused}"
        );
        assert!(
            refused["error"]["message"]
                .as_str()
                .is_some_and(|message| message.contains("labels each shot")),
            "{refused}"
        );
    }
    // The same field in `POST /api/v1/audio/start` gives 400 too.
    let (status, refused) = json_request(
        port,
        "POST",
        "/api/v1/audio/start",
        Some(json!({"device_id": "default", "fire_mode": "air"})),
    )
    .await;
    assert_eq!(status, 400, "{refused}");
    assert_eq!(
        refused["error"]["details"]["field"], "fire_mode",
        "{refused}"
    );
    let (_, idle) = json_request(port, "GET", "/api/v1/session", None).await;
    assert_eq!(idle["status"], "idle");

    let (status, session) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(
            json!({"title": "Setup", "shooter_id": shooter, "equipment_id": equipment,
            "discipline_id": "25m_center_fire_pistol",
            "overrides": {"projectile_mm": 9.0}}),
        ),
    )
    .await;
    assert_eq!(status, 200, "{session}");
    // The discipline gives the target; the session override wins.
    assert_eq!(session["target_id"], "issf_25m_precision_pistol");
    assert_eq!(session["projectile_mm"], 9.0);
    // The hub results board shows the shooter name (FR-HUB-006).
    assert_eq!(session["shooter_name"], "Ana", "{session}");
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

    // FR-PAR-014 "Refused requests": another fire kind and a delay out of
    // range give 400 and change nothing.
    let path = format!("/api/v1/sessions/{id}/shot-delay");
    for body in [
        json!({"delay_us": 1000, "fire_kind": "air"}),
        json!({"delay_us": 20_001, "fire_kind": "live"}),
    ] {
        let (status, refused) = json_request(port, "POST", &path, Some(body.clone())).await;
        assert_eq!(status, 400, "{body}: {refused}");
    }
    let (_, stored) =
        json_request(port, "GET", &format!("/api/v1/history/sessions/{id}"), None).await;
    assert!(
        stored["snapshot"].get("shot_delays_us").is_none(),
        "{stored}"
    );
    let (status, result) = json_request(
        port,
        "POST",
        &path,
        Some(json!({"delay_us": 1000, "fire_kind": "live"})),
    )
    .await;
    assert_eq!(status, 200, "{result}");
    assert_eq!(result["fire_kind"], "live");
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-SES-001: a session without a preset uses `session.default_preset`,
/// also when it is a custom preset (FR-MOD-005). After the delete of this
/// preset, the station refuses the session and names the reason.
#[tokio::test]
async fn fr_ses_001_the_default_preset_can_be_a_custom_preset() {
    let folder = folder("default-preset");
    let station = start(&folder, &[]).await;
    let port = station.port;
    let (_, mut preset) = json_request(port, "GET", "/api/v1/presets/free_training", None).await;
    preset["name"] = json!("Club training");
    let custom = create(port, "/api/v1/presets", preset).await;
    let patch = json!({"session": {"default_preset": custom}});
    let (status, body) = json_request(port, "PATCH", "/api/v1/settings/app", Some(patch)).await;
    assert_eq!(status, 200, "{body}");
    let request = || Some(json!({"title": "Default", "input_mode": "simulator"}));
    let (status, session) = json_request(port, "POST", "/api/v1/session", request()).await;
    assert_eq!(status, 200, "{session}");
    assert_eq!(session["preset_id"], json!(custom));
    assert_eq!(session["preset_name"], "Club training");
    end(port).await;
    let path = format!("/api/v1/presets/{custom}");
    let (status, _) = json_request(port, "DELETE", &path, None).await;
    assert_eq!(status, 204);
    let (status, answer) = json_request(port, "POST", "/api/v1/session", request()).await;
    assert_eq!(status, 400, "{answer}");
}

/// FR-HUB-008: `session.new` takes the id and the name of a shooter of a
/// hub. The station makes this shooter one time, and a refused setup makes
/// no shooter.
#[tokio::test]
async fn fr_hub_008_new_session_takes_the_shooter_of_a_hub() {
    let folder = folder("hub-shooter");
    let station = start(&folder, &[]).await;
    let port = station.port;
    let new =
        |shooter: Value| json!({"title": "Lane", "input_mode": "simulator", "shooter": shooter});
    let count = || async move {
        let path = "/api/v1/shooters?include_archived=true";
        let (_, list) = json_request(port, "GET", path, None).await;
        list["shooters"].as_array().map_or(0, Vec::len)
    };
    let mut both = new(json!({"id": "hub-1", "name": "Ana"}));
    both["shooter_id"] = json!("hub-1");
    for (body, message) in [
        (both, "not both"),
        (new(json!({"id": "a b", "name": "Ana"})), "shooter id"),
        (
            new(json!({"id": "hub-1", "name": " "})),
            "must not be empty",
        ),
    ] {
        let (status, text) = http(port, "POST", "/api/v1/session", Some(&body))
            .await
            .expect("request");
        let text = String::from_utf8_lossy(&text);
        assert_eq!(status, 400, "{body}: {text}");
        assert!(text.contains(message), "{body}: {text}");
    }
    assert_eq!(count().await, 0);

    let ana = new(json!({"id": "hub-1", "name": " Ana "}));
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(ana)).await;
    assert_eq!(status, 200, "{session}");
    assert_eq!(session["shooter_id"], "hub-1");
    assert_eq!(session["shooter_name"], "Ana");
    assert_eq!(count().await, 1);

    // The session runs: the station refuses the next one and its shooter.
    let bor = new(json!({"id": "hub-2", "name": "Bor"}));
    let (status, _) = json_request(port, "POST", "/api/v1/session", Some(bor)).await;
    assert_eq!(status, 409);
    assert_eq!(count().await, 1);
    end(port).await;

    // The shooter of the station keeps its fields. The session has the name
    // of the hub.
    let path = "/api/v1/shooters/hub-1";
    let patch = |body: Value| json_request(port, "PATCH", path, Some(body));
    assert_eq!(patch(json!({"name": "Ana K."})).await.0, 200);
    let ana = new(json!({"id": "hub-1", "name": "Ana"}));
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(ana.clone())).await;
    assert_eq!(status, 200, "{session}");
    assert_eq!(session["shooter_name"], "Ana");
    let (_, row) = json_request(port, "GET", path, None).await;
    assert_eq!(row["name"], "Ana K.");
    assert_eq!(count().await, 1);
    end(port).await;

    assert_eq!(patch(json!({"archived": true})).await.0, 200);
    let (status, text) = http(port, "POST", "/api/v1/session", Some(&ana))
        .await
        .expect("request");
    assert_eq!(status, 400);
    assert!(String::from_utf8_lossy(&text).contains("archived"));
}
