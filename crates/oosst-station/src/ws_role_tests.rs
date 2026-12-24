//! Roles and the permission table over real sockets (FR-NET-003,
//! docs/17 §2, §3.2, §3.7). The roles `coach` and `viewer` come from the
//! test-only seam `access::TestRole`, until pairing gives client tokens.

use super::*;
use crate::access::{self, Role};

async fn station_role(role: Option<Role>) -> Station {
    let camera = camera::CameraSettingsStore::with_audio_test_history(Instant::now());
    station_as(
        HubConfig::default(),
        Some("simulator"),
        Arc::new(camera),
        role,
    )
    .await
}

async fn session_status(station: &Station) -> String {
    let (reply, result) = oneshot::channel();
    station
        .commands
        .send(Command::Snapshot(reply))
        .await
        .expect("snapshot");
    result.await.expect("reply").status
}

/// A settings change waits for the disk (NFR-REL-009), and a busy disk can
/// need some seconds. The limit only ends a test whose answer never comes.
pub(super) const ANSWER_WAIT: Duration = Duration::from_secs(20);

/// Sends one HTTP request from a browser on the station origin and
/// returns the status code and the body.
pub(super) async fn http(
    station: &Station,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> (u16, String) {
    http_wait(station, method, path, body, ANSWER_WAIT).await
}

/// [`http`] that waits up to `wait` for the whole answer.
pub(super) async fn http_wait(
    station: &Station,
    method: &str,
    path: &str,
    body: Option<Value>,
    wait: Duration,
) -> (u16, String) {
    let port = station.addr.port();
    let body = body.map(|body| body.to_string()).unwrap_or_default();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\n\
         X-Forwarded-For: 10.1.2.3\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect(station.addr).await.expect("tcp");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut response = Vec::new();
    let _ = tokio::time::timeout(wait, stream.read_to_end(&mut response)).await;
    let response = String::from_utf8_lossy(&response).into_owned();
    let status = response
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    let body = response
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.to_owned())
        .unwrap_or_default();
    (status, body)
}

fn cmd(id: &str, name: &str, args: Value) -> Value {
    json!({"type": "cmd", "id": id, "data": {"name": name, "args": args}})
}

#[tokio::test]
async fn fr_net_003_loopback_client_is_owner() {
    // No test seam: the loopback peer address decides the role. The
    // X-Forwarded-For header of `http` does not change it.
    let station = station_role(None).await;
    let client = Client::connect(&station, None).await;
    let data = &client.welcome["data"];
    assert_eq!(data["role"], "owner", "{data}");
    let expected = json!(access::permissions(Role::Owner));
    assert_eq!(data["permissions"], expected, "{data}");
    for name in [
        "session.discard",
        "session.pause",
        "sim.*",
        "calib.wizard.start",
    ] {
        assert!(
            data["permissions"]
                .as_array()
                .expect("list")
                .contains(&json!(name)),
            "{name}"
        );
    }
    let (status, _) = http(&station, "GET", "/api/v1/session", None).await;
    assert_eq!(status, 200);
    let (status, body) = http(
        &station,
        "POST",
        "/api/v1/session/action",
        Some(json!({"name": "session.pause"})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(session_status(&station).await, "paused");
    let (status, body) = http(
        &station,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"station": {"lane_number": 2}})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test]
async fn fr_net_003_viewer_cmd_is_not_allowed() {
    let station = station_role(Some(Role::Viewer)).await;
    let mut client = Client::connect(&station, None).await;
    assert_eq!(client.welcome["data"]["role"], "viewer");
    assert_eq!(client.welcome["data"]["permissions"], json!([]));
    for (id, name) in [
        ("r-1", "session.pause"),
        ("r-2", "sim.shot"),
        ("r-3", "session.teleport"),
    ] {
        let ack = client.request(cmd(id, name, json!({}))).await;
        assert_eq!(ack["type"], "ack", "{ack}");
        assert_eq!(ack["id"], id, "{ack}");
        assert_eq!(ack["data"]["ok"], false, "{ack}");
        assert_eq!(ack["data"]["error"]["code"], "not_allowed", "{name}: {ack}");
    }
    assert_eq!(session_status(&station).await, "running");
    let (reply, result) = oneshot::channel();
    station
        .commands
        .send(Command::Snapshot(reply))
        .await
        .expect("snapshot");
    assert!(result.await.expect("reply").shots.is_empty());
    let pong = client
        .request(json!({"type": "ping", "id": "p", "data": {"t0": 1}}))
        .await;
    assert_eq!(pong["type"], "pong", "the socket must stay open");
    let security = crate::diagnostics::build_security(&station.stats);
    assert_eq!(security["rejected_role"], 3, "{security}");
}

#[tokio::test]
async fn fr_net_003_viewer_session_action_is_403() {
    let station = station_role(Some(Role::Viewer)).await;
    let (status, body) = http(
        &station,
        "POST",
        "/api/v1/session/action",
        Some(json!({"name": "session.pause"})),
    )
    .await;
    assert_eq!(status, 403, "{body}");
    let body: Value = serde_json::from_str(&body).expect("JSON error");
    assert_eq!(body["error"]["code"], "not_allowed", "{body}");
    assert_eq!(session_status(&station).await, "running");
    // A viewer can read.
    let (status, _) = http(&station, "GET", "/api/v1/session", None).await;
    assert_eq!(status, 200);
    for (method, path) in [
        ("POST", "/api/v1/session"),
        ("PATCH", "/api/v1/settings/app"),
        ("POST", "/api/v1/simulator/events"),
    ] {
        let (status, body) = http(&station, method, path, Some(json!({}))).await;
        assert_eq!(status, 403, "{method} {path}: {body}");
    }
}

#[tokio::test]
async fn fr_net_003_coach_cannot_discard() {
    let station = station_role(Some(Role::Coach)).await;
    let mut client = Client::connect(&station, None).await;
    let data = &client.welcome["data"];
    assert_eq!(data["role"], "coach", "{data}");
    assert_eq!(data["permissions"], json!(access::permissions(Role::Coach)));
    let names = data["permissions"].as_array().expect("list").clone();
    for name in [
        "session.pause",
        "calib.nudge",
        "annotation.add",
        "shot.undo",
    ] {
        assert!(names.contains(&json!(name)), "{name}");
    }
    for name in ["session.discard", "session.discard.undo", "sim.*"] {
        assert!(!names.contains(&json!(name)), "{name}");
    }
    // The coach can still run session control.
    let ack = client.request(cmd("p", "session.pause", json!({}))).await;
    assert_eq!(ack["data"]["ok"], true, "{ack}");
    let ack = client
        .request(cmd("d", "session.discard", json!({"confirm": true})))
        .await;
    assert_eq!(ack["data"]["error"]["code"], "not_allowed", "{ack}");
    let (status, body) = http(
        &station,
        "POST",
        "/api/v1/session/action",
        Some(json!({"name": "session.discard", "args": {"confirm": true}})),
    )
    .await;
    assert_eq!(status, 403, "{body}");
    assert!(body.contains("not_allowed"), "{body}");
    assert_eq!(session_status(&station).await, "paused");
    let (status, body) = http(
        &station,
        "POST",
        "/api/v1/session/action",
        Some(json!({"name": "session.resume"})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(session_status(&station).await, "running");
}

#[tokio::test]
async fn fr_net_003_coach_cannot_change_network_or_station_settings() {
    let station = station_role(Some(Role::Coach)).await;
    for patch in [
        json!({"network": {"lan_enabled": true}}),
        json!({"station": {"lane_number": 2}}),
        json!({"metrics": {"control_time_ms": 1500}, "network": {"mdns": false}}),
        json!({"network.lan_enabled": true}),
    ] {
        let (status, body) = http(
            &station,
            "PATCH",
            "/api/v1/settings/app",
            Some(patch.clone()),
        )
        .await;
        assert_eq!(status, 403, "{patch}: {body}");
        assert!(body.contains("not_allowed"), "{body}");
    }
    let (_, body) = http(&station, "GET", "/api/v1/settings/app", None).await;
    let settings: Value = serde_json::from_str(&body).expect("settings");
    assert_eq!(settings["settings"]["network"]["lan_enabled"], false);
    assert_eq!(settings["settings"]["station"]["lane_number"], 1);
    assert_eq!(settings["settings"]["metrics"]["control_time_ms"], 1000);
    // Other settings stay open to the coach.
    let (status, body) = http(
        &station,
        "PATCH",
        "/api/v1/settings/app",
        Some(json!({"metrics": {"control_time_ms": 1500}})),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    // Camera selection is owner only.
    let (status, _) = http(
        &station,
        "PUT",
        "/api/v1/settings/camera",
        Some(json!({"device_id": "x"})),
    )
    .await;
    assert_eq!(status, 403);
}

#[tokio::test]
async fn fr_net_003_diagnostics_hides_client_identity_from_other_roles() {
    // docs/17 §2: a coach or a viewer must not learn the `client_id` and
    // the `client_name` of the other clients. The counters stay visible.
    for role in [None, Some(Role::Coach), Some(Role::Viewer)] {
        let station = station_role(role).await;
        let _client = Client::connect(&station, None).await;
        let (status, body) = http(&station, "GET", "/api/v1/diagnostics", None).await;
        assert_eq!(status, 200, "{role:?}: {body}");
        let doc: Value = serde_json::from_str(&body).expect("diagnostics");
        let clients = doc["stream"]["hub"]["clients"].as_array().expect("clients");
        assert_eq!(clients.len(), 1, "{role:?}: {doc}");
        let client = &clients[0];
        assert!(client["sent"].is_u64(), "{role:?}: {client}");
        if role.is_none() {
            assert_eq!(client["client_id"], "test", "{client}");
            assert_eq!(client["client_name"], "Protocol test", "{client}");
        } else {
            assert!(client["client_id"].is_null(), "{role:?}: {client}");
            assert!(client["client_name"].is_null(), "{role:?}: {client}");
            assert!(!body.contains("Protocol test"), "{role:?}: {body}");
        }
    }
}
