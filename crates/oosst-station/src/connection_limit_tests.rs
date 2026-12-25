//! The limits of the previews and of the WebSocket messages
//! (NFR-REL-016, docs/14 §9). `connections.rs` has the tests of the
//! connection limits.

use super::*;
use tower::ServiceExt as _;

/// The status and the body of `GET /api/v1/devices/cameras/x/preview`
/// for the owner. The body of a preview that starts is not read.
async fn preview(station: &Station) -> (u16, axum::body::Body) {
    let app = crate::router(station.state.clone(), Arc::clone(&station.policy)).layer(
        axum::Extension(crate::access::TestRole(crate::access::Role::Owner)),
    );
    let request = axum::http::Request::get("/api/v1/devices/cameras/x/preview")
        .header("host", station.addr.to_string())
        .body(axum::body::Body::empty())
        .expect("request");
    let answer = app.oneshot(request).await.expect("answer");
    (answer.status().as_u16(), answer.into_body())
}

/// NFR-REL-016: the previews cannot take all threads of the station. The
/// answer says what the user can do.
#[tokio::test]
async fn nfr_rel_016_a_preview_above_the_limit_is_refused() {
    let station = station(HubConfig::default(), false).await;
    let slots = station.state.camera_settings.preview_slots.clone();
    let limit = slots.free();
    assert_eq!(limit, 32);
    // One tablet gets 8 previews, and all tablets together get 24.
    let lan = |host: u8| slots.take(Some(std::net::IpAddr::from([192, 168, 1, host])));
    let mut others: Vec<_> = (0..8).map(|_| lan(20).expect("a place")).collect();
    assert!(lan(20).is_none(), "the limit of one address");
    others.extend((0..16).map(|n| lan(21 + n / 8).expect("a place")));
    assert!(lan(30).is_none(), "the limit of the LAN");
    others.extend((0..8).map(|_| slots.take(None).expect("a place at the station")));
    let (status, body) = preview(&station).await;
    let bytes = axum::body::to_bytes(body, 4096).await.expect("body");
    let body: Value = serde_json::from_slice(&bytes).expect("JSON");
    assert_eq!(status, 503, "{body}");
    assert_eq!(body["error"]["code"], "unavailable");
    let message = body["error"]["message"].as_str().expect("message");
    assert!(message.contains("close a preview"), "{message}");

    drop(others);
    // With a free place, the answer is about the camera, which is absent.
    let (_, body) = preview(&station).await;
    let bytes = axum::body::to_bytes(body, 4096).await.expect("body");
    let body: Value = serde_json::from_slice(&bytes).expect("JSON");
    let message = body["error"]["message"].as_str().expect("message");
    assert!(!message.contains("close a preview"), "{message}");
    // The end of a preview gives its place back.
    for _ in 0..500 {
        if slots.free() == limit {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{} of {limit} places are free", slots.free());
}

/// NFR-REL-016: a message above the limit ends only its own connection.
#[tokio::test]
async fn nfr_rel_016_a_long_websocket_message_ends_the_connection() {
    let station = station(HubConfig::default(), false).await;
    let mut other = Client::connect(&station, None).await;
    let mut client = Client::connect(&station, None).await;
    let ping = |pad: usize| {
        let mut text = json!({"type": "ping", "id": "p", "data": {"t0": 1}}).to_string();
        text.push_str(&" ".repeat(pad - text.len()));
        Message::text(text)
    };
    client.socket.send(ping(256 * 1024)).await.expect("send");
    while client.next_json().await.expect("connected")["type"] != "pong" {}
    // The station can close the connection before the client sent all.
    let _ = client.socket.send(ping(256 * 1024 + 1)).await;
    let ended = tokio::time::timeout(Duration::from_secs(5), async {
        while client.next_json().await.is_some() {}
    });
    ended.await.expect("the connection ends");
    other.socket.send(ping(64)).await.expect("send");
    while other.next_json().await.expect("connected")["type"] != "pong" {}
}
