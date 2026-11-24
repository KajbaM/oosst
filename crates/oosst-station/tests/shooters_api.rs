//! Shooter profile REST API (FR-PRO-001; docs/17 §4.3). The test starts the
//! station binary with a temporary library and creates, edits, archives and
//! unarchives a shooter over HTTP.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};

fn folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    folder
}

fn names(list: &Value) -> Vec<&str> {
    list["shooters"]
        .as_array()
        .expect("shooters")
        .iter()
        .filter_map(|shooter| shooter["name"].as_str())
        .collect()
}

#[tokio::test]
async fn fr_pro_001_shooters_are_created_edited_and_archived_over_rest() {
    let folder = folder("shooters-api");
    let station = start(&folder, &[]).await;
    let port = station.port;

    let (status, ana) = json_request(
        port,
        "POST",
        "/api/v1/shooters",
        Some(json!({"name": " Ana ", "handedness": "left", "birth_year": 2004})),
    )
    .await;
    assert_eq!(status, 201, "{ana}");
    assert_eq!(ana["name"], "Ana");
    assert_eq!(ana["handedness"], "left");
    assert_eq!(ana["dominant_eye"], "right");
    assert_eq!(ana["archived"], false);
    let id = ana["id"].as_str().expect("id").to_owned();
    let (status, _) = json_request(
        port,
        "POST",
        "/api/v1/shooters",
        Some(json!({"name": "Bor"})),
    )
    .await;
    assert_eq!(status, 201);

    let (status, list) = json_request(port, "GET", "/api/v1/shooters", None).await;
    assert_eq!(status, 200);
    assert_eq!(names(&list), ["Ana", "Bor"]);

    let path = format!("/api/v1/shooters/{id}");
    let (status, edited) = json_request(
        port,
        "PATCH",
        &path,
        Some(json!({"name": "Ana K.", "notes": "Left eye closed"})),
    )
    .await;
    assert_eq!(status, 200, "{edited}");
    assert_eq!(edited["name"], "Ana K.");
    assert_eq!(edited["notes"], "Left eye closed");
    assert_eq!(edited["handedness"], "left");

    let (status, archived) =
        json_request(port, "PATCH", &path, Some(json!({"archived": true}))).await;
    assert_eq!(status, 200);
    assert_eq!(archived["archived"], true);
    let (_, list) = json_request(port, "GET", "/api/v1/shooters", None).await;
    assert_eq!(names(&list), ["Bor"]);
    let (_, all) = json_request(port, "GET", "/api/v1/shooters?include_archived=true", None).await;
    assert_eq!(names(&all), ["Ana K.", "Bor"]);
    let (status, one) = json_request(port, "GET", &path, None).await;
    assert_eq!(status, 200);
    assert_eq!(one["archived"], true);

    let (status, restored) =
        json_request(port, "PATCH", &path, Some(json!({"archived": false}))).await;
    assert_eq!(status, 200);
    assert_eq!(restored["archived"], false);
    let (_, list) = json_request(port, "GET", "/api/v1/shooters", None).await;
    assert_eq!(names(&list), ["Ana K.", "Bor"]);
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

#[tokio::test]
async fn fr_pro_001_fr_net_008_invalid_shooter_input_is_refused_with_error_codes() {
    let folder = folder("shooters-invalid");
    let station = start(&folder, &[]).await;
    let port = station.port;
    for (body, field) in [
        (json!({"name": "   "}), Some("name")),
        (json!({"handedness": "right"}), Some("name")),
        (
            json!({"name": "Ana", "handedness": "both"}),
            Some("handedness"),
        ),
        (json!({"name": "Ana", "dominant_eye": 1}), None),
        (json!({"name": "Ana", "colour": "red"}), None),
        (
            json!({"name": "Ana", "birth_year": 1850}),
            Some("birth_year"),
        ),
    ] {
        let (status, error) =
            json_request(port, "POST", "/api/v1/shooters", Some(body.clone())).await;
        assert_eq!(status, 400, "{body}");
        assert_eq!(error["error"]["code"], "invalid_args", "{body}");
        assert!(error["error"]["message"].is_string(), "{body}");
        if let Some(field) = field {
            assert_eq!(error["error"]["details"]["field"], field, "{body}");
        }
    }
    let (status, error) = json_request(
        port,
        "PATCH",
        "/api/v1/shooters/missing",
        Some(json!({"name": "X"})),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(error["error"]["code"], "not_found");
    let (status, error) = json_request(port, "GET", "/api/v1/shooters/missing", None).await;
    assert_eq!(status, 404);
    assert_eq!(error["error"]["code"], "not_found");
    let (_, list) = json_request(port, "GET", "/api/v1/shooters", None).await;
    assert_eq!(list["shooters"], json!([]));
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}
