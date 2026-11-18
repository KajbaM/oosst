//! FR-COACH-005: annotations of a stored session over
//! `/api/v1/sessions/{id}/annotations` (docs/17 §4.4), and the quick tags
//! of the settings schema (appendix A `coach.quick_tags`). The session
//! actor changes the session that it holds (A5). The history writer
//! changes the other stored sessions.

mod common;

use common::{json_request, start};
use serde_json::{json, Value};

async fn action(port: u16, name: &str) {
    let (status, body) = json_request(
        port,
        "POST",
        "/api/v1/session/action",
        Some(json!({ "name": name })),
    )
    .await;
    assert_eq!(status, 200, "{name}: {body}");
}

async fn create(port: u16, title: &str) -> String {
    let (status, body) = json_request(
        port,
        "POST",
        "/api/v1/session",
        Some(json!({"title": title, "input_mode": "simulator"})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    body["session_id"].as_str().expect("id").to_owned()
}

async fn notes(port: u16, id: &str) -> Vec<Value> {
    let path = format!("/api/v1/sessions/{id}/annotations");
    let (status, body) = json_request(port, "GET", &path, None).await;
    assert_eq!(status, 200, "{body}");
    body.as_array().expect("list").clone()
}

#[tokio::test]
async fn fr_coach_005_stored_session_annotations_rest() {
    let folder = std::env::temp_dir().join(format!("oosst-notes-{}", uuid::Uuid::now_v7()));
    let station = start(&folder, &[]).await;
    let port = station.port;
    let first = create(port, "Morning").await;
    action(port, "sim.shot").await;
    action(port, "session.end").await;
    let (status, shots) = json_request(
        port,
        "GET",
        &format!("/api/v1/sessions/{first}/shots"),
        None,
    )
    .await;
    assert_eq!(status, 200, "{shots}");
    let shot_id = shots[0]["id"].as_str().expect("shot id").to_owned();
    let base = format!("/api/v1/sessions/{first}/annotations");

    // The actor holds the ended session: it stores the row.
    let (status, tag) = json_request(
        port,
        "POST",
        &base,
        Some(json!({"shot_id": shot_id, "text": "flinch"})),
    )
    .await;
    assert_eq!(status, 201, "{tag}");
    assert_eq!(tag["session_id"], first.as_str(), "{tag}");
    assert_eq!(tag["shot_id"], shot_id.as_str(), "{tag}");
    assert_eq!(tag["shot_number"], 1, "{tag}");
    assert_eq!(tag["text"], "flinch", "{tag}");
    // A loopback client is the owner: the stored author role is `shooter`.
    assert_eq!(tag["author_role"], "shooter", "{tag}");
    assert!(tag["client_name"].is_string(), "{tag}");
    assert!(tag["created_utc"].is_string(), "{tag}");
    let tag_id = tag["id"].as_str().expect("id").to_owned();

    // A second session: the history writer changes the first one.
    create(port, "Evening").await;
    let (status, note) = json_request(
        port,
        "POST",
        &base,
        Some(json!({"t_us": 2_500_000, "text": "Breathing too long"})),
    )
    .await;
    assert_eq!(status, 201, "{note}");
    assert_eq!(note["t_us"], 2_500_000, "{note}");
    assert!(note["shot_id"].is_null(), "{note}");
    let (status, edited) = json_request(
        port,
        "PATCH",
        &format!("{base}/{tag_id}"),
        Some(json!({"text": "late"})),
    )
    .await;
    assert_eq!(status, 200, "{edited}");
    assert_eq!(edited["text"], "late", "{edited}");
    assert_eq!(edited["shot_number"], 1, "{edited}");
    let listed = notes(port, &first).await;
    assert_eq!(listed.len(), 2, "{listed:?}");
    assert_eq!(listed[0]["text"], "late");
    assert_eq!(listed[1]["text"], "Breathing too long");
    let (status, deleted) = json_request(port, "DELETE", &format!("{base}/{tag_id}"), None).await;
    assert_eq!(status, 200, "{deleted}");
    assert_eq!(deleted["id"], tag_id.as_str(), "{deleted}");
    let listed = notes(port, &first).await;
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0]["text"], "Breathing too long");

    // Validation: 400 `invalid_args` with `details.field`, 404 `not_found`.
    for body in [
        json!({"text": ""}),
        json!({"text": "   "}),
        json!({"text": "n".repeat(2001)}),
    ] {
        let (status, refused) = json_request(port, "POST", &base, Some(body)).await;
        assert_eq!(status, 400, "{refused}");
        assert_eq!(refused["error"]["code"], "invalid_args", "{refused}");
        assert_eq!(refused["error"]["details"]["field"], "text", "{refused}");
    }
    let (status, refused) =
        json_request(port, "POST", &base, Some(json!({"text": "x", "mood": 1}))).await;
    assert_eq!(status, 400, "{refused}");
    let (status, refused) = json_request(
        port,
        "POST",
        &base,
        Some(json!({"shot_id": "no-such-shot", "text": "x"})),
    )
    .await;
    assert_eq!(status, 404, "{refused}");
    assert_eq!(refused["error"]["code"], "not_found", "{refused}");
    let (status, missing) = json_request(
        port,
        "PATCH",
        &format!("{base}/no-such-note"),
        Some(json!({"text": "x"})),
    )
    .await;
    assert_eq!(status, 404, "{missing}");
    let (status, missing) = json_request(
        port,
        "POST",
        "/api/v1/sessions/no-such-session/annotations",
        Some(json!({"text": "x"})),
    )
    .await;
    assert_eq!(status, 404, "{missing}");
    assert_eq!(missing["error"]["code"], "not_found", "{missing}");
    assert_eq!(notes(port, &first).await.len(), 1);
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}

#[tokio::test]
async fn fr_coach_005_quick_tags_default_from_the_schema() {
    let folder = std::env::temp_dir().join(format!("oosst-tags-{}", uuid::Uuid::now_v7()));
    let station = start(&folder, &[]).await;
    let port = station.port;
    let defaults = json!([
        "flinch",
        "good follow-through",
        "late",
        "breathing",
        "trigger"
    ]);
    let (status, schema) = json_request(port, "GET", "/api/v1/settings/schema", None).await;
    assert_eq!(status, 200, "{schema}");
    let coach = schema["properties"]["coach"]["$ref"]
        .as_str()
        .and_then(|reference| reference.rsplit('/').next())
        .map(|name| &schema["$defs"][name])
        .expect("coach group");
    assert_eq!(
        coach["properties"]["quick_tags"]["default"], defaults,
        "{coach}"
    );
    let (status, app) = json_request(port, "GET", "/api/v1/settings/app", None).await;
    assert_eq!(status, 200, "{app}");
    assert_eq!(app["settings"]["coach"]["quick_tags"], defaults, "{app}");

    // A change applies, a refused value changes nothing, `null` resets.
    let patch = |value: Value| {
        json_request(
            port,
            "PATCH",
            "/api/v1/settings/app",
            Some(json!({"coach": {"quick_tags": value}})),
        )
    };
    let (status, body) = patch(json!(["cant", "wobble"])).await;
    assert_eq!(status, 200, "{body}");
    let (_, app) = json_request(port, "GET", "/api/v1/settings/app", None).await;
    assert_eq!(
        app["settings"]["coach"]["quick_tags"],
        json!(["cant", "wobble"])
    );
    for refused in [json!([""]), json!(["x".repeat(41)]), json!(vec!["t"; 21])] {
        let (status, body) = patch(refused).await;
        assert_eq!(status, 400, "{body}");
    }
    let (status, body) = patch(Value::Null).await;
    assert_eq!(status, 200, "{body}");
    let (_, app) = json_request(port, "GET", "/api/v1/settings/app", None).await;
    assert_eq!(app["settings"]["coach"]["quick_tags"], defaults, "{app}");
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}
