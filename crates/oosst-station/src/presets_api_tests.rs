//! The preset library over real sockets (FR-MOD-002, FR-MOD-005,
//! docs/17 §4.3). The station has a library, so it stores custom presets.

use super::*;
use crate::history::HistoryStore;
use oosst_core::session::{Preset, PresetError};
use std::path::PathBuf;

const PRESETS: &str = "/api/v1/presets";

struct Rig {
    addr: SocketAddr,
    /// The router of `addr`, for requests without a socket.
    app: axum::Router,
    state: AppState,
    path: PathBuf,
    _store: Arc<HistoryStore>,
}

impl Drop for Rig {
    fn drop(&mut self) {
        if let Some(folder) = self.path.parent() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

/// A station with a library and no session, served to a loopback owner.
async fn rig() -> Rig {
    let camera = camera::CameraSettingsStore::with_audio_test_history(Instant::now());
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let station = station_on(
        HubConfig::default(),
        None,
        Arc::new(camera),
        None,
        listener,
        None,
    )
    .await;
    let folder = std::env::temp_dir().join(format!("oosst-presets-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("folder");
    let path = folder.join("oosst.db");
    let (store, _writer) = HistoryStore::open(path.clone()).expect("library");
    let mut state = station.state.clone();
    state.history = Some(Arc::clone(&store));
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("address");
    let policy = security::shared(security::Policy::new(addr.port(), &[]));
    let router = crate::router(state.clone(), policy);
    let app = router
        .clone()
        .into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, app).await });
    Rig {
        addr,
        app: router,
        state,
        path,
        _store: store,
    }
}

/// Sends one JSON request. Returns the status, the body and the header
/// block (lower case).
async fn send(to: SocketAddr, method: &str, path: &str, body: &str) -> (u16, Value, String) {
    let port = to.port();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\n\
         Connection: close\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect(to).await.expect("tcp");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut response = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut response)).await;
    let response = String::from_utf8_lossy(&response).into_owned();
    let (head, body) = response.split_once("\r\n\r\n").unwrap_or((&response, ""));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    let body = serde_json::from_str(body).unwrap_or(Value::Null);
    (status, body, head.to_ascii_lowercase())
}

async fn get(rig: &Rig, path: &str) -> (u16, Value) {
    let (status, body, _) = send(rig.addr, "GET", path, "").await;
    (status, body)
}

async fn write(rig: &Rig, method: &str, path: &str, body: &Value) -> (u16, Value) {
    let (status, body, _) = send(rig.addr, method, path, &body.to_string()).await;
    (status, body)
}

fn code(body: &Value) -> &str {
    body["error"]["code"].as_str().unwrap_or_default()
}

fn message(body: &Value) -> &str {
    body["error"]["message"].as_str().unwrap_or_default()
}

async fn document(rig: &Rig, id: &str) -> Value {
    let (status, body) = get(rig, &format!("{PRESETS}/{id}")).await;
    assert_eq!(status, 200, "{id}: {body}");
    body
}

async fn list(rig: &Rig) -> Vec<Value> {
    let (status, body) = get(rig, PRESETS).await;
    assert_eq!(status, 200, "{body}");
    body.as_array().expect("preset list").clone()
}

/// The document without its `id`.
fn content(document: &Value) -> Value {
    let mut content = document.clone();
    content.as_object_mut().expect("object").remove("id");
    content
}

/// FR-MOD-005: copy a built-in preset, store it, list it, edit it, start
/// a session with it and delete it. The stored session keeps its copy.
#[tokio::test]
async fn fr_mod_005_custom_preset_round_trip() {
    let rig = rig().await;
    let built_in = document(&rig, "issf_10m_ap_qualification").await;
    let mut copy = built_in.clone();
    copy["name"] = json!("My AP qualification");
    let (status, record) = write(&rig, "POST", PRESETS, &copy).await;
    assert_eq!(status, 201, "{record}");
    let id = record["id"].as_str().expect("id").to_owned();
    assert!(id.starts_with("custom_"), "{id}");
    assert_ne!(id, "issf_10m_ap_qualification");
    assert_eq!(record["source"], "custom");
    assert_eq!(record["name"], "My AP qualification");
    assert!(record["created_utc"].is_string(), "{record}");
    assert_eq!(record["preset"]["id"], id.as_str());
    assert_eq!(content(&record["preset"]), content(&copy));
    // The stored id is a valid core preset id.
    Preset::from_json(&record["preset"].to_string()).expect("valid stored preset");

    let items = list(&rig).await;
    assert_eq!(items.len(), 15, "{items:?}");
    assert_eq!(items[0]["id"], "free_training");
    assert_eq!(items[0]["source"], "builtin");
    let custom = items
        .iter()
        .find(|item| item["id"] == id.as_str())
        .expect("listed");
    assert_eq!(custom["source"], "custom");
    assert_eq!(custom["name"], "My AP qualification");
    assert_eq!(custom["start"], "manual");
    assert_eq!(document(&rig, &id).await, record["preset"]);

    // PATCH merges the fields into the stored document.
    let (status, edited) = write(
        &rig,
        "PATCH",
        &format!("{PRESETS}/{id}"),
        &json!({"name": "AP 60", "id": "something_else"}),
    )
    .await;
    assert_eq!(status, 200, "{edited}");
    assert_eq!(edited["id"], id.as_str());
    assert_eq!(edited["name"], "AP 60");
    assert_eq!(edited["preset"]["id"], id.as_str());
    assert_eq!(edited["preset"]["phases"], built_in["phases"]);
    assert_eq!(edited["created_utc"], record["created_utc"]);
    assert!(edited["updated_utc"].as_str() >= record["updated_utc"].as_str());
    assert_eq!(document(&rig, &id).await["name"], "AP 60");

    // `session.new` takes the custom id.
    let (status, snapshot) = write(
        &rig,
        "POST",
        "/api/v1/session",
        &json!({"title": "Custom", "preset": id}),
    )
    .await;
    assert_eq!(status, 200, "{snapshot}");
    assert_eq!(snapshot["preset_id"], id.as_str());
    assert_eq!(snapshot["preset_name"], "AP 60");
    assert_eq!(snapshot["status"], "created");

    let (status, body, _) = send(rig.addr, "DELETE", &format!("{PRESETS}/{id}"), "").await;
    assert_eq!(status, 204, "{body}");
    let (status, body) = get(&rig, &format!("{PRESETS}/{id}")).await;
    assert_eq!((status, code(&body)), (404, "not_found"), "{body}");
    assert_eq!(list(&rig).await.len(), 14);
    let (status, body, _) = send(rig.addr, "DELETE", &format!("{PRESETS}/{id}"), "").await;
    assert_eq!((status, code(&body)), (404, "not_found"), "{body}");
    let (status, body) = write(
        &rig,
        "POST",
        "/api/v1/session",
        &json!({"title": "Deleted", "preset": id}),
    )
    .await;
    assert_eq!(status, 400, "{body}");
}

/// FR-MOD-005: the station validates each write with the core parser and
/// validator. A refused write gives 400 `invalid_args` with the core
/// problem text and changes nothing.
#[tokio::test]
async fn fr_mod_005_invalid_preset_is_refused_with_the_core_problem() {
    let rig = rig().await;
    let mut bad = document(&rig, "issf_25m_pistol_rapid_stage").await;
    bad["phases"][1]["windows"]["visible_s"] = json!(0.5);
    let error = serde_json::from_value::<Preset>(bad.clone())
        .expect("parses")
        .validate()
        .expect_err("window shorter than 1 s");
    let problem = error.to_string();
    assert!(problem.contains("visible_s"), "{problem}");
    let PresetError::Invalid(problems) = error else {
        panic!("{problem}")
    };
    let problems: Vec<String> = problems.iter().map(ToString::to_string).collect();
    let (status, body) = write(&rig, "POST", PRESETS, &bad).await;
    assert_eq!((status, code(&body)), (400, "invalid_args"), "{body}");
    assert_eq!(message(&body), problem, "{body}");
    assert_eq!(
        body["error"]["details"]["problems"],
        json!(problems),
        "{body}"
    );
    assert_eq!(list(&rig).await.len(), 14);

    // A timed phase without a shot limit.
    let mut no_limit = document(&rig, "issf_10m_ap_qualification").await;
    let phases = no_limit["phases"].as_array_mut().expect("phases");
    let phase = phases
        .iter_mut()
        .find(|phase| {
            phase["end_when"]
                .as_array()
                .is_some_and(|e| e.contains(&json!("shots")))
        })
        .expect("a phase that ends on shots");
    phase["max_shots"] = Value::Null;
    phase["series_size"] = Value::Null;
    let (status, body) = write(&rig, "POST", PRESETS, &no_limit).await;
    assert_eq!((status, code(&body)), (400, "invalid_args"), "{body}");
    assert!(message(&body).contains("shot limit"), "{body}");

    // A body that is not a preset document.
    let (status, body) = write(&rig, "POST", PRESETS, &json!({"name": "x"})).await;
    assert_eq!((status, code(&body)), (400, "invalid_args"), "{body}");
    let (status, body, _) = send(rig.addr, "POST", PRESETS, "{not json").await;
    assert_eq!((status, code(&body)), (400, "invalid_args"), "{body}");

    // A PATCH that breaks a stored preset leaves it unchanged.
    let good = document(&rig, "issf_25m_pistol_rapid_stage").await;
    let (status, record) = write(&rig, "POST", PRESETS, &good).await;
    assert_eq!(status, 201, "{record}");
    let id = record["id"].as_str().expect("id");
    let (status, body) = write(
        &rig,
        "PATCH",
        &format!("{PRESETS}/{id}"),
        &json!({"phases": bad["phases"]}),
    )
    .await;
    assert_eq!((status, code(&body)), (400, "invalid_args"), "{body}");
    assert_eq!(message(&body), problem, "{body}");
    assert_eq!(document(&rig, id).await, record["preset"]);
}

/// FR-MOD-005: PATCH or DELETE of a built-in preset gives 409 `conflict`.
#[tokio::test]
async fn fr_mod_005_built_in_preset_is_read_only() {
    let rig = rig().await;
    let before = document(&rig, "free_training").await;
    let (status, body) = write(
        &rig,
        "PATCH",
        &format!("{PRESETS}/free_training"),
        &json!({"name": "Changed"}),
    )
    .await;
    assert_eq!((status, code(&body)), (409, "conflict"), "{body}");
    let (status, body, _) = send(rig.addr, "DELETE", &format!("{PRESETS}/free_training"), "").await;
    assert_eq!((status, code(&body)), (409, "conflict"), "{body}");
    assert_eq!(document(&rig, "free_training").await, before);
    assert_eq!(list(&rig).await.len(), 14);
    // An unknown id is not found.
    let (status, body) = write(
        &rig,
        "PATCH",
        &format!("{PRESETS}/custom_0123"),
        &json!({"name": "Changed"}),
    )
    .await;
    assert_eq!((status, code(&body)), (404, "not_found"), "{body}");
}

/// FR-MOD-005: export and import give the same JSON content with a new
/// id. An import with an unknown field is refused.
#[tokio::test]
async fn fr_mod_005_import_refuses_an_unknown_field() {
    let rig = rig().await;
    let (status, exported, head) = send(
        rig.addr,
        "GET",
        &format!("{PRESETS}/drill_duel_cycles/export"),
        "",
    )
    .await;
    assert_eq!(status, 200, "{exported}");
    assert!(
        head.contains("content-disposition: attachment; filename=\"drill_duel_cycles.json\""),
        "{head}"
    );
    assert_eq!(exported, document(&rig, "drill_duel_cycles").await);
    let (status, imported) = write(&rig, "POST", &format!("{PRESETS}/import"), &exported).await;
    assert_eq!(status, 201, "{imported}");
    let id = imported["id"].as_str().expect("id").to_owned();
    assert!(id.starts_with("custom_"), "{id}");
    assert_eq!(imported["source"], "imported");
    assert_eq!(content(&imported["preset"]), content(&exported));

    // Export of the imported preset, and a second import.
    let (status, again, head) = send(rig.addr, "GET", &format!("{PRESETS}/{id}/export"), "").await;
    assert_eq!(status, 200, "{again}");
    assert!(head.contains(&format!("filename=\"{id}.json\"")), "{head}");
    let (status, second) = write(&rig, "POST", &format!("{PRESETS}/import"), &again).await;
    assert_eq!(status, 201, "{second}");
    assert_ne!(second["id"], imported["id"]);
    assert_eq!(content(&second["preset"]), content(&exported));
    assert_eq!(list(&rig).await.len(), 16);

    let mut typo = exported.clone();
    typo["phases"][0]["series_sise"] = json!(10);
    let (status, body) = write(&rig, "POST", &format!("{PRESETS}/import"), &typo).await;
    assert_eq!((status, code(&body)), (400, "invalid_args"), "{body}");
    assert!(message(&body).contains("series_sise"), "{body}");
    let mut extra = exported.clone();
    extra["colour"] = json!("red");
    let (status, body) = write(&rig, "POST", &format!("{PRESETS}/import"), &extra).await;
    assert_eq!((status, code(&body)), (400, "invalid_args"), "{body}");
    assert!(message(&body).contains("colour"), "{body}");
    assert_eq!(list(&rig).await.len(), 16);
    let (status, body) = get(&rig, &format!("{PRESETS}/nope/export")).await;
    assert_eq!((status, code(&body)), (404, "not_found"), "{body}");
}

/// FR-MOD-002: each bundled preset starts a simulator session. A preset
/// with `start: auto` is RUNNING; a preset with `start: manual` waits in
/// CREATED.
#[tokio::test]
async fn fr_mod_002_every_bundled_preset_starts_a_session() {
    let rig = rig().await;
    let items = list(&rig).await;
    let built_in: Vec<&Value> = items
        .iter()
        .filter(|item| {
            !item["id"]
                .as_str()
                .is_some_and(|id| id.starts_with("custom_"))
        })
        .collect();
    assert_eq!(built_in.len(), 14);
    for item in built_in {
        let id = item["id"].as_str().expect("id");
        let (status, snapshot) = write(
            &rig,
            "POST",
            "/api/v1/session",
            &json!({"title": id, "preset": id, "input_mode": "simulator"}),
        )
        .await;
        assert_eq!(status, 200, "{id}: {snapshot}");
        assert_eq!(snapshot["preset_id"], id);
        let expected = match item["start"].as_str() {
            Some("auto") => "running",
            Some("manual") => "created",
            other => panic!("{id}: start {other:?}"),
        };
        assert_eq!(snapshot["status"], expected, "{id}");
        if expected == "running" {
            let (status, ended) = write(
                &rig,
                "POST",
                "/api/v1/session/action",
                &json!({"name": "session.end"}),
            )
            .await;
            assert_eq!(status, 200, "{id}: {ended}");
        }
    }
}

/// Sends a POST with a JSON body of `size` bytes to the router of `rig`
/// as the owner, without a socket. Returns the status and the error code.
async fn post_size(rig: &Rig, path: &str, size: usize) -> (u16, String) {
    let head = r#"{"name":"Large","pad":""#;
    let mut body = String::with_capacity(size);
    body.push_str(head);
    body.push_str(&"a".repeat(size.saturating_sub(head.len() + 2)));
    body.push_str("\"}");
    assert_eq!(body.len(), size);
    let (status, body) = post_raw(rig, path, body).await;
    (status, code(&body).to_owned())
}

/// Posts `body` through the in-process router as the owner and returns the
/// status and the JSON answer (`Value::Null` when it is not JSON).
async fn post_raw(rig: &Rig, path: &str, body: String) -> (u16, Value) {
    use tower::ServiceExt as _;
    let port = rig.addr.port();
    let request = axum::http::Request::builder()
        .method("POST")
        .uri(path)
        .header("host", format!("127.0.0.1:{port}"))
        .header("origin", format!("http://127.0.0.1:{port}"))
        .header("content-type", "application/json")
        .body(axum::body::Body::from(body))
        .expect("request");
    let app = rig
        .app
        .clone()
        .layer(axum::Extension(crate::access::TestRole(
            crate::access::Role::Owner,
        )));
    let answer = app.oneshot(request).await.expect("answer");
    let status = answer.status().as_u16();
    let bytes = axum::body::to_bytes(answer.into_body(), 64 * 1024)
        .await
        .expect("answer body");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// NFR-SEC-003: a request body above `API_BODY_LIMIT` gets 413 before a
/// handler reads it, and nothing changes. The session file import keeps
/// its own larger limit.
#[tokio::test]
async fn nfr_sec_003_a_body_above_the_limit_is_refused_without_a_change() {
    let rig = rig().await;
    let before = list(&rig).await;
    let too_large = (413, "too_large".to_owned());
    let size = crate::router::API_BODY_LIMIT + 1;
    assert_eq!(post_size(&rig, PRESETS, size).await, too_large);
    assert_eq!(
        post_size(&rig, "/api/v1/presets/import", size).await,
        too_large
    );
    // A client without a token can send a pairing request.
    for path in ["complete", "claim"] {
        let path = format!("/api/v1/pairing/{path}");
        let size = crate::pairing_api::MAX_BODY + 1;
        assert_eq!(post_size(&rig, &path, size).await, too_large, "{path}");
    }
    assert_eq!(list(&rig).await, before);
    // Below the limit the handler reads the body and refuses the document.
    assert_eq!(post_size(&rig, PRESETS, 1024).await.0, 400);
    // The import of a session file reads a body above the API limit and
    // refuses it because it is not an archive.
    assert_eq!(post_size(&rig, "/api/v1/history/import", size).await.0, 400);
}

/// NFR-SEC-003, A10: a body that does not match the type of the route (an
/// unknown field, a wrong type) gets 400 `invalid_args` with the JSON error
/// body of docs/17 §4, not the plain-text 422 of the JSON extractor.
#[tokio::test]
async fn nfr_sec_003_a_body_of_the_wrong_shape_gets_invalid_args() {
    let rig = rig().await;
    let action = "/api/v1/session/action";
    let (status, body) = post_raw(&rig, action, r#"{"name":"session.end","bogus":1}"#.into()).await;
    assert_eq!((status, code(&body)), (400, "invalid_args"), "{body}");
    let message = body["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("bogus"), "{body}");
    let (status, body) = post_raw(&rig, action, r#"{"name":7}"#.into()).await;
    assert_eq!((status, code(&body)), (400, "invalid_args"), "{body}");
    // The start of the microphone and the restore of a calibration version.
    let start = "/api/v1/audio/start";
    for (field, value) in [
        ("bogus", "1"),
        ("device_id", "7"),
        ("threshold_dbfs", "null"),
    ] {
        let request = format!("{{\"{field}\":{value}}}");
        let (status, body) = post_raw(&rig, start, request).await;
        assert_eq!((status, code(&body)), (400, "invalid_args"), "{body}");
        let message = body["error"]["message"].as_str().unwrap_or_default();
        assert!(message.contains(field), "{body}");
    }
    let restore = "/api/v1/calibration-profiles/unknown";
    for request in [json!({}), json!({"restore_version_id": 7}), json!([])] {
        let (status, body) = write(&rig, "PATCH", restore, &request).await;
        assert_eq!((status, code(&body)), (400, "invalid_args"), "{body}");
    }
}

/// FR-SHOT-015, A10: a start of the microphone with the removed field
/// `fire_mode`, also with `null`, gets 400 that names the field, and the
/// microphone does not start.
#[tokio::test]
async fn fr_shot_015_a_microphone_start_with_a_fire_mode_is_refused() {
    let rig = rig().await;
    for value in ["\"dry\"", "null"] {
        let request = format!("{{\"fire_mode\":{value}}}");
        let (status, body) = post_raw(&rig, "/api/v1/audio/start", request).await;
        assert_eq!((status, code(&body)), (400, "invalid_args"), "{body}");
        assert_eq!(body["error"]["details"]["field"], "fire_mode", "{body}");
    }
    let (_, status) = get(&rig, "/api/v1/audio").await;
    assert_eq!(status["running"], false, "{status}");
}

#[path = "api_route_tests.rs"]
mod api_routes;
#[path = "change_task_tests.rs"]
mod change_task;

/// FR-MOD-005, FR-SCO-008: two devices change different fields of one
/// document at the same time. No change gets lost.
#[tokio::test]
async fn fr_mod_005_fr_sco_008_changes_at_the_same_time_are_all_stored() {
    let rig = rig().await;
    let target = document_of(&rig, "/api/v1/targets/issf_10m_air_pistol").await;
    let preset = document(&rig, "issf_10m_ap_qualification").await;
    for (list, document, key) in [
        ("/api/v1/targets", target, "default_projectile_diameter_mm"),
        (PRESETS, preset, "auto_end"),
    ] {
        let (status, row) = write(&rig, "POST", list, &document).await;
        assert_eq!(status, 201, "{row}");
        let path = format!("{list}/{}", row["id"].as_str().expect("id"));
        for round in 0..10 {
            let name = json!({"name": format!("Name {round}")});
            let value = if key == "auto_end" {
                json!(round % 2 == 0)
            } else {
                json!(4.0 + f64::from(round) / 10.0)
            };
            let other = json!({key: value});
            let ((first, a), (second, b)) = tokio::join!(
                write(&rig, "PATCH", &path, &name),
                write(&rig, "PATCH", &path, &other)
            );
            assert_eq!((first, second), (200, 200), "{a} {b}");
            let stored = document_of(&rig, &path).await;
            assert_eq!(stored["name"], name["name"], "{path} round {round}");
            assert_eq!(stored[key], value, "{path} round {round}");
        }
    }
}

async fn document_of(rig: &Rig, path: &str) -> Value {
    let (status, body) = get(rig, path).await;
    assert_eq!(status, 200, "{path}: {body}");
    body
}
