//! A change request finishes also when its client leaves before the answer
//! (NFR-REL-015, docs/14 §9). The tests drop the request future of the
//! router, as the HTTP server does when the connection closes.

use super::*;
use std::future::Future as _;
use tower::ServiceExt as _;

fn change(
    port: u16,
    method: &str,
    path: &str,
    body: &Value,
) -> axum::http::Request<axum::body::Body> {
    axum::http::Request::builder()
        .method(method)
        .uri(path)
        .header("host", format!("127.0.0.1:{port}"))
        .header("content-type", "application/json")
        .body(axum::body::Body::from(body.to_string()))
        .expect("request")
}

/// Starts `request`. The client leaves as soon as `started` is true, or at
/// the first wait of the request.
async fn leave(
    app: axum::Router,
    request: axum::http::Request<axum::body::Body>,
    started: impl Fn() -> bool,
) {
    let mut answer = Box::pin(app.oneshot(request));
    loop {
        let ended =
            std::future::poll_fn(|cx| std::task::Poll::Ready(answer.as_mut().poll(cx).is_ready()))
                .await;
        assert!(!ended, "the answer came before the client left");
        if started() {
            return;
        }
        tokio::task::yield_now().await;
    }
}

async fn wait_for(what: &str, done: impl Fn() -> bool) {
    for _ in 0..500 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{what}: not in 5 s");
}

/// NFR-REL-015: the file and the running parts of the station get the new
/// settings together.
#[tokio::test]
async fn nfr_rel_015_a_settings_change_reaches_the_station_when_the_client_leaves() {
    let rig = rig().await;
    let app = rig
        .app
        .clone()
        .layer(axum::Extension(crate::access::TestRole(
            crate::access::Role::Owner,
        )));
    let patch = json!({"ui": {"footer": {"fps_warn_pct": 81}}});
    leave(
        app,
        change(rig.addr.port(), "PATCH", "/api/v1/settings/app", &patch),
        || true,
    )
    .await;
    let tracking = Arc::clone(&rig.state.camera_settings);
    let value = |settings: &oosst_core::settings::Settings| {
        serde_json::to_value(settings).expect("settings")["ui"]["footer"]["fps_warn_pct"].clone()
    };
    wait_for("the new settings in the camera path", || {
        value(&tracking.tracking.app.load()) == json!(81)
    })
    .await;
    assert_eq!(value(&rig.state.app_settings.current()), json!(81));
}

/// NFR-REL-015, FR-NET-003: a claim whose client leaves does not block the
/// owner claim until the next start.
#[tokio::test]
async fn nfr_rel_015_an_owner_claim_ends_when_the_client_leaves() {
    let rig = rig().await;
    let pairing = Arc::clone(&rig.state.pairing);
    pairing.open_claim(Duration::from_secs(600));
    let body = json!({"client_id": "phone-1", "client_name": "Phone"});
    leave(
        rig.app.clone(),
        change(rig.addr.port(), "POST", "/api/v1/pairing/claim", &body),
        || pairing.claim_open().is_none(),
    )
    .await;
    wait_for("the stored owner", || pairing.clients().has_owner()).await;
    // The owner can be removed, and the claim is open again.
    pairing.clients().remove("phone-1").expect("the owner");
    assert!(pairing.claim_open().is_some(), "the claim stays reserved");
}

/// NFR-REL-015: a handler that panics gives the JSON error body, and the
/// station continues.
#[tokio::test]
async fn nfr_rel_015_a_panic_of_a_change_gives_an_error_answer() {
    let app = axum::Router::new()
        .route(
            "/x",
            axum::routing::post(|| async {
                assert!(std::env::args().count() == 0, "a defect of the handler");
            }),
        )
        .route_layer(axum::middleware::from_fn(crate::router::change_task));
    let answer = app
        .oneshot(change(80, "POST", "/x", &json!({})))
        .await
        .expect("answer");
    assert_eq!(answer.status(), 500);
    let bytes = axum::body::to_bytes(answer.into_body(), 4096)
        .await
        .expect("body");
    let body: Value = serde_json::from_slice(&bytes).expect("JSON");
    assert_eq!(body["error"]["code"], "internal", "{body}");
}
