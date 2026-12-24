//! LAN access over real sockets (FR-NET-001, FR-NET-003, docs/14 §9,
//! docs/17 §2). Most tests replace the socket peer address of each
//! request, so they do not depend on the interfaces of this computer.
//! One test uses a real LAN address, because only a real socket proves
//! the bind and the peer address.

use super::*;
use crate::{
    network::{self, LanHosts},
    security::Policy,
};
use std::net::{IpAddr, Ipv4Addr};

const WS_UPGRADE: &str = "Upgrade: websocket\r\nConnection: Upgrade\r\n\
     Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n";

/// A station on loopback whose requests all come from `peer`. Its policy
/// has the LAN host names of `192.168.1.10` and `range-pc`.
async fn remote_station(peer: &str) -> Station {
    let camera = camera::CameraSettingsStore::with_audio_test_history(Instant::now());
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let peer = peer.parse().expect("peer");
    let station = station_on(
        HubConfig::default(),
        Some("simulator"),
        Arc::new(camera),
        None,
        listener,
        Some(peer),
    )
    .await;
    let port = station.addr.port();
    let hosts = network::lan_hosts(
        &["192.168.1.10".parse().expect("ip")],
        Some("range-pc"),
        port,
    );
    // The station keeps the policy; the refresh task is not necessary.
    drop(LanHosts::new(
        Policy::new(port, &[]),
        Arc::clone(&station.policy),
        hosts,
    ));
    station
}

/// Sends one request to `to` with `host` as `Host` and `Origin`, plus
/// `extra` header lines. Returns the status code and the body.
async fn send(
    to: SocketAddr,
    host: &str,
    method: &str,
    path: &str,
    extra: &str,
    body: &str,
) -> (u16, String) {
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\n{extra}\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect(to).await.expect("tcp");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut response = Vec::new();
    let read = async {
        let mut chunk = [0u8; 4096];
        loop {
            let count = stream.read(&mut chunk).await.unwrap_or(0);
            response.extend_from_slice(&chunk[..count]);
            let text = String::from_utf8_lossy(&response);
            let complete = text.split_once("\r\n\r\n").is_some_and(|(head, body)| {
                let length = head
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                    })
                    .unwrap_or(0);
                body.len() >= length
            });
            if count == 0 || complete {
                break;
            }
        }
    };
    // The limit only ends a test whose answer never comes.
    let _ = tokio::time::timeout(Duration::from_secs(20), read).await;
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

async fn session_status(station: &Station) -> String {
    let (reply, result) = oneshot::channel();
    station
        .commands
        .send(Command::Snapshot(reply))
        .await
        .expect("snapshot");
    result.await.expect("reply").status
}

#[tokio::test]
async fn fr_net_001_fr_net_008_remote_without_token_gets_401() {
    let station = remote_station("192.168.1.20:50000").await;
    let to = station.addr;
    let port = to.port();
    for host in [
        format!("192.168.1.10:{port}"),
        format!("range-pc.local:{port}"),
    ] {
        // The UI files and `GET /api/v1/info` are public.
        let (status, body) = send(to, &host, "GET", "/api/v1/info", "", "").await;
        assert_eq!(status, 200, "{host}: {body}");
        for path in ["/", "/live"] {
            let (status, body) = send(to, &host, "GET", path, "", "").await;
            assert!(
                ![401, 403].contains(&status),
                "{host}{path}: {status} {body}"
            );
        }
        // Each other route needs a client token.
        for (method, path, body) in [
            ("GET", "/api/v1/session", ""),
            ("GET", "/api/v1/settings/app", ""),
            ("GET", "/api/v1/history/sessions", ""),
            (
                "POST",
                "/api/v1/session/action",
                r#"{"name":"session.pause"}"#,
            ),
            (
                "PATCH",
                "/api/v1/settings/app",
                r#"{"network":{"lan_enabled":false}}"#,
            ),
        ] {
            let (status, text) = send(to, &host, method, path, "", body).await;
            assert_eq!(status, 401, "{host} {method} {path}: {text}");
            let error: Value = serde_json::from_str(&text).expect("json");
            assert_eq!(error["error"]["code"], "unauthorized", "{text}");
        }
        let (status, text) = send(to, &host, "GET", "/api/v1/ws", WS_UPGRADE, "").await;
        assert_eq!(status, 401, "{host} upgrade: {text}");
    }
    assert_eq!(session_status(&station).await, "running");
    // DNS rebinding stays blocked for a remote peer too.
    let (status, text) = send(
        to,
        &format!("attacker.example:{port}"),
        "GET",
        "/api/v1/info",
        "",
        "",
    )
    .await;
    assert_eq!(status, 403, "{text}");
    assert!(text.contains("forbidden_host"), "{text}");
}

#[tokio::test]
async fn fr_net_003_remote_client_is_never_owner() {
    // A header never makes a remote peer the owner, also not a Host or an
    // Origin that names this computer.
    let spoof =
        "X-Forwarded-For: 127.0.0.1\r\nForwarded: for=127.0.0.1\r\nX-Real-IP: 127.0.0.1\r\n";
    for peer in [
        "192.168.1.20:50000",
        "[::ffff:192.168.1.20]:50000",
        "10.0.0.7:4000",
        "[fe80::2]:4000",
    ] {
        let station = remote_station(peer).await;
        let port = station.addr.port();
        for host in [format!("localhost:{port}"), format!("127.0.0.1:{port}")] {
            let (status, text) =
                send(station.addr, &host, "GET", "/api/v1/session", spoof, "").await;
            assert_eq!(status, 401, "{peer} {host}: {text}");
            let upgrade = format!("{spoof}{WS_UPGRADE}");
            let (status, text) = send(station.addr, &host, "GET", "/api/v1/ws", &upgrade, "").await;
            assert_eq!(status, 401, "{peer} {host} upgrade: {text}");
            let (status, text) = send(
                station.addr,
                &host,
                "POST",
                "/api/v1/session/action",
                spoof,
                r#"{"name":"session.discard"}"#,
            )
            .await;
            assert_eq!(status, 401, "{peer} {host}: {text}");
        }
        assert_eq!(session_status(&station).await, "running", "{peer}");
    }

    // A real LAN socket: the station binds all interfaces, and a client
    // connects from the LAN address of this computer.
    let Some(ip) = network::lan_ipv4() else {
        eprintln!("SKIP real-socket part: this computer has no LAN IPv4 address");
        return;
    };
    let listener = network::bind(true, [0]).await.expect("bind");
    let camera = camera::CameraSettingsStore::with_audio_test_history(Instant::now());
    let station = station_on(
        HubConfig::default(),
        Some("simulator"),
        Arc::new(camera),
        None,
        listener,
        None,
    )
    .await;
    let port = station.addr.port();
    drop(LanHosts::new(
        Policy::new(port, &[]),
        Arc::clone(&station.policy),
        network::current_hosts(port),
    ));
    let lan = SocketAddr::new(IpAddr::V4(ip), port);
    let local = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
    for host in [format!("{ip}:{port}"), format!("localhost:{port}")] {
        let (status, text) = send(lan, &host, "GET", "/api/v1/session", spoof, "").await;
        assert_eq!(status, 401, "{ip} {host}: {text}");
        let (status, text) = send(lan, &host, "GET", "/api/v1/info", "", "").await;
        assert_eq!(status, 200, "{ip} {host}: {text}");
    }
    match open(lan, Some(&format!("http://{ip}:{port}"))).await {
        Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
            assert_eq!(response.status(), 401);
        }
        other => panic!(
            "a LAN upgrade without a token must get 401, got {:?}",
            other.map(|_| ())
        ),
    }
    // The same station still gives `owner` to a loopback client.
    let (status, text) = send(
        local,
        &format!("127.0.0.1:{port}"),
        "GET",
        "/api/v1/session",
        "",
        "",
    )
    .await;
    assert_eq!(status, 200, "{text}");
    let mut socket = open(local, Some(&format!("http://127.0.0.1:{port}")))
        .await
        .expect("loopback upgrade");
    socket
        .send(Message::text(
            json!({"type": "hello", "data": {"protocol": PROTOCOL, "client_id": "lan-test"}})
                .to_string(),
        ))
        .await
        .expect("hello");
    let welcome = loop {
        let Some(Ok(Message::Text(text))) = socket.next().await else {
            panic!("no welcome");
        };
        let message: Value = serde_json::from_str(text.as_str()).expect("json");
        if message["type"] == "welcome" {
            break message;
        }
    };
    assert_eq!(welcome["data"]["role"], "owner", "{welcome}");
}
