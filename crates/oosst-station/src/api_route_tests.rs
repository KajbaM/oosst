//! The route table of docs/17 §4.10 (FR-NET-008), and the input checks of
//! each write route of the station (NFR-SEC-003, docs/17 §4). The routes
//! come from the source of the router, so a new route is in these tests
//! without a change here.

use super::*;
use crate::access::{Class, ROUTES};
use std::collections::{BTreeMap, BTreeSet};

const API_DOCUMENT: &str = include_str!("../../../docs/design/17-api-and-protocol.md");

/// The write routes without a request body. The station does not read the
/// body, so an unknown field has no effect there.
const NO_BODY: &[&str] = &[
    "POST /api/v1/audio/stop",
    "POST /api/v1/audio/peak/reset",
    "POST /api/v1/audio/fingerprint/teach/finish",
    "POST /api/v1/history/sessions/{id}/restore",
    "POST /api/v1/data/backup",
    "POST /api/v1/diagnostics/camera-images",
    "POST /api/v1/calibration/wizard/accept",
    "POST /api/v1/calibration/wizard/retry",
    "POST /api/v1/calibration/wizard/skip",
    "POST /api/v1/session/camera-shot",
    "PUT /api/v1/devices/sensors/{id}",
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

/// Each route of the router, as (method, path).
fn router_routes() -> Vec<(&'static str, String)> {
    let source = include_str!("router.rs");
    let table = source
        .split_once("fn router(state: AppState")
        .and_then(|(_, rest)| rest.split_once(".route_layer("))
        .expect("the router")
        .0;
    let mut routes = Vec::new();
    for entry in table.split(".route(").skip(1) {
        let path = entry.split('"').nth(1).expect("path");
        let calls: BTreeSet<&str> = entry
            .split('(')
            .filter_map(|text| text.rsplit([' ', '.', ':', '\n']).next())
            .collect();
        for (call, method) in [
            ("get", "GET"),
            ("post", "POST"),
            ("put", "PUT"),
            ("patch", "PATCH"),
            ("delete", "DELETE"),
        ] {
            if calls.contains(call) {
                routes.push((method, path.to_owned()));
            }
        }
    }
    routes
}

/// The `POST`, `PUT` and `PATCH` routes of the router, as (method, path).
fn write_routes() -> Vec<(&'static str, String)> {
    let mut routes = router_routes();
    routes.retain(|(method, _)| ["POST", "PUT", "PATCH"].contains(method));
    routes
}

/// The rows of one table of docs/17 §4.10: `METHOD /path`, with the text
/// after the method (the class, or nothing).
fn documented_routes(table: &str) -> BTreeMap<String, String> {
    let mut routes = BTreeMap::new();
    for line in table.lines().filter(|line| line.starts_with("| `")) {
        let (path, methods) = line
            .trim_matches(['|', ' '])
            .split_once(" | ")
            .expect("two cells");
        let path = path.trim_matches('`');
        for method in methods.split(", ") {
            let (method, class) = method
                .trim_start_matches('`')
                .split_once('`')
                .expect("a method in backticks");
            let route = format!("{method} {path}");
            let double = routes.insert(route.clone(), class.trim().to_owned());
            assert_eq!(double, None, "{route} is two times in docs/17 §4.10");
        }
    }
    routes
}

/// `path` with `{}` for each parameter, without the query.
fn without_names(path: &str) -> String {
    let path = path.split(['?', '[']).next().unwrap_or(path);
    path.split('/')
        .map(|part| if part.starts_with('{') { "{}" } else { part })
        .collect::<Vec<_>>()
        .join("/")
}

/// FR-NET-008: docs/17 §4.10, the permission table and the router have the
/// same routes. Each route that docs/17 names exists or is planned.
#[test]
fn fr_net_008_the_route_table_of_docs_17_matches_the_station() {
    let section = API_DOCUMENT
        .split_once("### 4.10 Route table")
        .and_then(|(_, rest)| rest.split_once("\n## "))
        .expect("§4.10")
        .0;
    let (present, planned) = section.split_once("Planned routes.").expect("planned");
    let present = documented_routes(present);
    let planned = documented_routes(planned);

    let station: BTreeMap<String, String> = ROUTES
        .iter()
        .map(|(method, path, class)| {
            let class = match class {
                Class::Public => "public",
                Class::Read => "read",
                Class::Coach => "coach",
                Class::Owner => "owner",
            };
            (format!("{method} {path}"), class.to_owned())
        })
        .collect();
    assert_eq!(present, station, "docs/17 §4.10 and access::ROUTES differ");

    let router: BTreeSet<String> = router_routes()
        .iter()
        .map(|(method, path)| format!("{method} {path}"))
        .collect();
    let table: BTreeSet<String> = station.keys().cloned().collect();
    assert_eq!(router, table, "the router and access::ROUTES differ");

    for route in planned.keys() {
        assert!(!present.contains_key(route), "{route} exists: not planned");
    }
    let known: BTreeSet<String> = present
        .keys()
        .chain(planned.keys())
        .map(|route| without_names(route))
        .collect();
    let mut named = 0;
    for name in API_DOCUMENT.split('`') {
        let Some((method, path)) = name.split_once(' ') else {
            continue;
        };
        if !["GET", "POST", "PUT", "PATCH", "DELETE"].contains(&method)
            || !path.starts_with("/api/v1/")
        {
            continue;
        }
        let route = format!("{method} {}", without_names(path));
        assert!(
            known.contains(&route),
            "docs/17 names {name}: no such route"
        );
        named += 1;
    }
    assert!(named > 100, "{named} routes in the text");
}

/// Sends the JSON text `body` to the router of `rig` as the owner.
async fn send(rig: &Rig, method: &str, path: &str, body: &'static str) -> (u16, Value) {
    send_as(rig, method, path, "application/json", body).await
}

/// Sends `body` with the content type `kind` as the owner.
async fn send_as(
    rig: &Rig,
    method: &str,
    path: &str,
    kind: &str,
    body: &'static str,
) -> (u16, Value) {
    use tower::ServiceExt as _;
    let port = rig.addr.port();
    let request = axum::http::Request::builder()
        .method(method)
        .uri(path)
        .header("host", format!("127.0.0.1:{port}"))
        .header("origin", format!("http://127.0.0.1:{port}"))
        .header("content-type", kind)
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
        if pattern == crate::router::FILE_ROUTE {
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

/// The pairing routes for a client without a token. They count the attempt
/// before they read the body (FR-NET-003).
const ATTEMPT_FIRST: &[&str] = &[
    "POST /api/v1/pairing/complete",
    "POST /api/v1/pairing/claim",
];

/// NFR-SEC-003 "Body without the JSON content type": each route with a body
/// refuses the body before it reads a field, and nothing changes.
#[tokio::test]
async fn nfr_sec_003_each_write_route_refuses_a_body_without_the_json_type() {
    let rig = rig().await;
    let before = stored(&rig).await;
    let mut problems = Vec::new();
    let mut checked = 0;
    for (method, pattern) in write_routes() {
        let name = format!("{method} {pattern}");
        if pattern == crate::router::FILE_ROUTE
            || NO_BODY.contains(&name.as_str())
            || ATTEMPT_FIRST.contains(&name.as_str())
        {
            continue;
        }
        checked += 1;
        let path = pattern.replace(['{', '}'], "");
        let (status, answer) = send_as(&rig, method, &path, "text/plain", "{}").await;
        let message = answer["error"]["message"].as_str().unwrap_or_default();
        if (status, code(&answer)) != (400, "invalid_args") || !message.contains("Content-Type") {
            problems.push(format!("{name}: {status} {answer}"));
        }
    }
    assert!(checked > 30, "{checked} routes");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert_eq!(stored(&rig).await, before);
}

/// NFR-SEC-003: a request without a body is valid for the two routes whose
/// fields are all optional, also with the JSON content type. The unknown
/// session of the first route shows that the station read the request.
#[tokio::test]
async fn nfr_sec_003_a_route_with_optional_fields_accepts_no_body() {
    let rig = rig().await;
    for kind in ["application/json", "text/plain"] {
        let path = "/api/v1/sessions/unknown/recompute";
        let (status, answer) = send_as(&rig, "POST", path, kind, "").await;
        assert_eq!((status, code(&answer)), (404, "not_found"), "{answer}");
        let path = "/api/v1/calibration/wizard";
        let (status, answer) = send_as(&rig, "POST", path, kind, "").await;
        assert_ne!((status, code(&answer)), (400, "invalid_args"), "{answer}");
    }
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
        "/api/v1/sessions?cursor=x",
        "/api/v1/audio/envelope?since_us=x",
        "/api/v1/live/aim",
        "/api/v1/live/aim?epoch=e&from_seq=x&to_seq=1",
        "/api/v1/live/aim?epoch=e&from_seq=2&to_seq=1",
        "/api/v1/sessions/s1/aim?t_from_us=x",
        "/api/v1/sessions/s1/aim?t_from_us=2&t_to_us=1",
        "/api/v1/sessions/s1/stats?scope=series:0",
        "/api/v1/sessions/s1/stats?scope=shot:1",
        "/api/v1/sessions/s1/stats?kinds=calibration",
        "/api/v1/sessions/s1/stats?control_ms=1",
        "/api/v1/sessions/s1/stats?part=1",
    ] {
        let (status, answer) = send(&rig, "GET", path, "").await;
        assert_eq!(
            (status, code(&answer)),
            (400, "invalid_args"),
            "{path}: {answer}"
        );
    }
}

/// FR-NET-008: each error answer has the JSON error body of docs/17 §4,
/// also the answer of a handler that gives only a text, and the answer of
/// the router. The item of each request does not exist.
#[tokio::test]
async fn fr_net_008_each_error_has_the_json_error_body() {
    let rig = rig().await;
    let mut codes: BTreeMap<String, usize> = BTreeMap::new();
    let mut problems = Vec::new();
    let mut routes: Vec<(&str, String)> = router_routes();
    routes.retain(|(method, path)| {
        // The preview is a stream without an end.
        path.contains("/{") && !path.ends_with("/preview") && ["GET", "DELETE"].contains(method)
    });
    routes.retain(|(_, path)| path.starts_with("/api/"));
    assert!(routes.len() > 25, "{} routes", routes.len());
    for (method, pattern) in routes {
        let path = pattern.replace(['{', '}'], "");
        let (status, answer) = send(&rig, method, &path, "").await;
        if status < 400 {
            continue;
        }
        if code(&answer).is_empty() || !answer["error"]["message"].is_string() {
            problems.push(format!("{method} {path}: {status} {answer}"));
        }
        *codes
            .entry(format!("{status} {}", code(&answer)))
            .or_default() += 1;
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert!(codes.get("404 not_found") > Some(&10), "{codes:?}");

    for (method, path, expected) in [
        ("GET", "/api/v1/unknown", (404, "not_found")),
        ("GET", "/api/v2/session", (404, "not_found")),
        ("DELETE", "/api/v1/session", (405, "method_not_allowed")),
        ("POST", "/api/v1/unknown", (405, "method_not_allowed")),
    ] {
        let (status, answer) = send(&rig, method, path, "").await;
        assert_eq!((status, code(&answer)), expected, "{method} {path}");
        let message = answer["error"]["message"].as_str().unwrap_or_default();
        assert!(!message.is_empty(), "{method} {path}: {answer}");
    }
    // A refused session command: the older handlers give the text only.
    let action = r#"{"name":"session.end"}"#;
    let (status, answer) = send(&rig, "POST", "/api/v1/session/action", action).await;
    assert_eq!((status, code(&answer)), (409, "invalid_state"), "{answer}");
}
