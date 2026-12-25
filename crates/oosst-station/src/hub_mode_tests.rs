//! Hub mode over real sockets (FR-HUB-001, docs/design/14 §7, docs/17
//! §3.9, §4.1): `GET /api/v1/info` gives the mode, and the hub refuses the
//! session and device commands and routes with `not_supported_in_hub_mode`.

use super::roles::http;
use super::*;
use crate::hub_mode::{StationMode, CODE};

/// A station in `mode` without a session, served on its own port.
async fn station_in(mode: StationMode) -> Station {
    let camera = camera::CameraSettingsStore::with_audio_test_history(Instant::now());
    let base = station_with(HubConfig::default(), None, Arc::new(camera)).await;
    let state = AppState {
        sensors: Arc::default(),
        mode,
        ..base.state.clone()
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("address");
    let policy = security::shared(security::Policy::new(addr.port(), &[]));
    let app = crate::router(state.clone(), Arc::clone(&policy))
        .into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, app).await });
    Station {
        addr,
        state,
        policy,
        ..base
    }
}

fn hub_refusals(station: &Station) -> Value {
    crate::diagnostics::build_security(&station.stats)["rejected_hub_mode"].clone()
}

#[tokio::test]
async fn fr_hub_001_info_gives_the_mode() {
    for (mode, name) in [(StationMode::Hub, "hub"), (StationMode::Station, "station")] {
        let station = station_in(mode).await;
        let (status, body) = http(&station, "GET", "/api/v1/info", None).await;
        assert_eq!(status, 200, "{body}");
        let info: Value = serde_json::from_str(&body).expect("json");
        assert_eq!(info["mode"], name, "{info}");
    }
}

#[tokio::test]
async fn fr_hub_001_hub_refuses_session_and_device_commands() {
    let station = station_in(StationMode::Hub).await;
    let mut client = Client::connect(&station, None).await;
    for (id, name, args) in [
        ("r-1", "session.start", json!({})),
        (
            "r-2",
            "camera.set_control",
            json!({"control_id": "exposure", "value": 10}),
        ),
    ] {
        let message = json!({"type": "cmd", "id": id, "data": {"name": name, "args": args}});
        let ack = client.request(message).await;
        assert_eq!(ack["type"], "ack", "{ack}");
        assert_eq!(ack["id"], id, "{ack}");
        assert_eq!(ack["data"]["ok"], false, "{ack}");
        assert_eq!(ack["data"]["error"]["code"], CODE, "{name}: {ack}");
    }
    // The socket stays open, and each refusal is counted (A10).
    let pong = client
        .request(json!({"type": "ping", "id": "p", "data": {"t0": 1}}))
        .await;
    assert_eq!(pong["type"], "pong", "the socket must stay open");
    assert_eq!(hub_refusals(&station), 2);
    let (reply, result) = oneshot::channel();
    station
        .commands
        .send(Command::Snapshot(reply))
        .await
        .expect("snapshot");
    assert!(result.await.expect("reply").session_id.is_none());
}

#[tokio::test]
async fn fr_hub_001_hub_refuses_session_and_device_routes_with_409() {
    let station = station_in(StationMode::Hub).await;
    for (method, path, body) in [
        ("POST", "/api/v1/session", Some(json!({}))),
        (
            "POST",
            "/api/v1/session/action",
            Some(json!({"name": "session.start"})),
        ),
        ("GET", "/api/v1/devices/cameras", None),
        ("POST", "/api/v1/audio/start", Some(json!({}))),
    ] {
        let (status, body) = http(&station, method, path, body).await;
        assert_eq!(status, 409, "{method} {path}: {body}");
        let error: Value = serde_json::from_str(&body).expect("json");
        assert_eq!(error["error"]["code"], CODE, "{method} {path}: {error}");
    }
    assert_eq!(hub_refusals(&station), 4);
    // The hub still serves the snapshot and the settings.
    let (status, body) = http(&station, "GET", "/api/v1/session", None).await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = http(&station, "GET", "/api/v1/settings/app", None).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(hub_refusals(&station), 4);
}

#[tokio::test]
async fn fr_hub_001_station_mode_runs_the_session_commands() {
    let station = station_in(StationMode::Station).await;
    let mut client = Client::connect(&station, None).await;
    let message =
        json!({"type": "cmd", "id": "s-1", "data": {"name": "session.start", "args": {}}});
    let ack = client.request(message).await;
    // The session actor answers: no session runs.
    assert_eq!(ack["data"]["error"]["code"], "invalid_state", "{ack}");
    assert_eq!(hub_refusals(&station), 0);
}
