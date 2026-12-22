//! The input checks of each write route of the station (NFR-SEC-003,
//! docs/17 §4). The routes come from the source of the router, so a new
//! route is in these tests without a change here.

use super::*;
use std::collections::BTreeSet;

/// The write routes without a request body. The station does not read the
/// body, so an unknown field has no effect there.
const NO_BODY: &[&str] = &[
    "POST /api/v1/audio/stop",
    "POST /api/v1/audio/peak/reset",
    "POST /api/v1/audio/fingerprint/teach/finish",
    "POST /api/v1/history/sessions/{id}/restore",
    "POST /api/v1/data/backup",
    "POST /api/v1/calibration/wizard/accept",
    "POST /api/v1/calibration/wizard/retry",
    "POST /api/v1/calibration/wizard/skip",
    "POST /api/v1/session/camera-shot",
    "POST /api/v1/pairing/start",
];

/// The write routes that look for the stored item before they read the
/// fields of the body. The item of these tests does not exist.
const ITEM_FIRST: &[&str] = &["PATCH /api/v1/targets/{id}", "PATCH /api/v1/presets/{id}"];

/// The routes that answer with the settings error `{"errors": […]}`
/// (docs/17 §4.7).
const SETTINGS_ERRORS: &[&str] = &["PATCH /api/v1/settings/app", "POST /api/v1/audio/what-if"];

/// The documents that a refused request must not change.
const STORED: &[&str] = &[
    "/api/v1/settings/app",
    "/api/v1/settings/trace",
    "/api/v1/session",
    "/api/v1/sessions",
    "/api/v1/presets",
    "/api/v1/targets",
    "/api/v1/shooters",
    "/api/v1/equipment",
];

/// The `POST`, `PUT` and `PATCH` routes of the router, as (method, path).
fn write_routes() -> Vec<(&'static str, String)> {
    let source = include_str!("main.rs");
    let table = source
        .split_once("fn router(state: AppState")
        .and_then(|(_, rest)| rest.split_once(".with_state(state)"))
        .expect("the router")
        .0;
    let mut routes = Vec::new();
    for entry in table.split(".route(").skip(1) {
        let path = entry.split('"').nth(1).expect("path");
        let calls: BTreeSet<&str> = entry
            .split('(')
            .filter_map(|text| text.rsplit([' ', '.', ':', '\n']).next())
            .collect();
        for (call, method) in [("post", "POST"), ("put", "PUT"), ("patch", "PATCH")] {
            if calls.contains(call) {
                routes.push((method, path.to_owned()));
            }
        }
    }
    routes
}

/// Sends `body` to the router of `rig` as the owner.
async fn send(rig: &Rig, method: &str, path: &str, body: &'static str) -> (u16, Value) {
    use tower::ServiceExt as _;
    let port = rig.addr.port();
    let request = axum::http::Request::builder()
        .method(method)
        .uri(path)
        .header("host", format!("127.0.0.1:{port}"))
        .header("origin", format!("http://127.0.0.1:{port}"))
        .header("content-type", "application/json")
        .body(axum::body::Body::from(body))
        .expect("request");
    let owner = crate::access::TestRole(crate::access::Role::Owner);
    let app = rig.app.clone().layer(axum::Extension(owner));
    let answer = app.oneshot(request).await.expect("answer");
    let status = answer.status().as_u16();
    let bytes = axum::body::to_bytes(answer.into_body(), 4 * 1024 * 1024)
        .await
        .expect("answer body");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn stored(rig: &Rig) -> Vec<Value> {
    let mut documents = Vec::new();
    for path in STORED {
        let (status, document) = send(rig, "GET", path, "").await;
        assert_eq!(status, 200, "{path}: {document}");
        documents.push(document);
    }
    documents
}

/// NFR-SEC-003, A10: each write route refuses a body that is not a JSON
/// object, and each route with a body refuses an unknown field. The answer
/// is the JSON error body of docs/17 §4, and nothing changes.
#[tokio::test]
async fn nfr_sec_003_each_write_route_refuses_an_invalid_body() {
    let routes = write_routes();
    assert!(routes.len() > 50, "{} routes", routes.len());
    let names: BTreeSet<String> = routes
        .iter()
        .map(|(method, path)| format!("{method} {path}"))
        .collect();
    for name in NO_BODY.iter().chain(ITEM_FIRST).chain(SETTINGS_ERRORS) {
        assert!(names.contains(*name), "{name} is not a write route");
    }

    let main = rig().await;
    let before = stored(&main).await;
    let mut problems = Vec::new();
    for (method, pattern) in routes {
        let name = format!("{method} {pattern}");
        if pattern == crate::FILE_ROUTE {
            continue;
        }
        let path = pattern.replace(['{', '}'], "");
        for body in ["[]", "7", "null", "not json", r#"{"unknown_field":1}"#] {
            let unknown_field = body.starts_with('{');
            if unknown_field && NO_BODY.contains(&name.as_str()) {
                continue;
            }
            // The pairing routes accept one attempt per second (FR-NET-003).
            let own;
            let station = if pattern.starts_with("/api/v1/pairing/") {
                own = rig().await;
                &own
            } else {
                &main
            };
            let (status, answer) = send(station, method, &path, body).await;
            let refused = if unknown_field && ITEM_FIRST.contains(&name.as_str()) {
                (status, code(&answer)) == (404, "not_found")
            } else if unknown_field && SETTINGS_ERRORS.contains(&name.as_str()) {
                status == 400 && answer["errors"][0].is_string()
            } else {
                (status, code(&answer)) == (400, "invalid_args")
            };
            if !refused {
                problems.push(format!("{name} {body}: {status} {answer}"));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert_eq!(
        stored(&main).await,
        before,
        "a refused request changed data"
    );
}

/// NFR-SEC-003: a wrong value in the path or in the query gets the same
/// JSON error body as a wrong request body.
#[tokio::test]
async fn nfr_sec_003_wrong_path_and_query_values_get_invalid_args() {
    let rig = rig().await;
    for path in [
        "/api/v1/history/sessions/s1/shots/x",
        "/api/v1/history/sessions/s1/episodes/x",
        "/api/v1/history/sessions/s1/metrics?control_ms=x",
        "/api/v1/history/sessions/s1/traces?shots=x",
        "/api/v1/sessions?limit=x",
        "/api/v1/audio/envelope?since_us=x",
    ] {
        let (status, answer) = send(&rig, "GET", path, "").await;
        assert_eq!(
            (status, code(&answer)),
            (400, "invalid_args"),
            "{path}: {answer}"
        );
    }
}
