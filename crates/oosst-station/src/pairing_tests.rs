//! Pairing over real sockets (FR-NET-003, docs/17 §2 and §4.8,
//! ADR-012). One station state is served on four listeners: one for the
//! owner (loopback peer), two for remote peers and one for a coach. The
//! tests inject the clock and the random source, so no test waits.

use super::*;
use crate::{
    access::{Role, TestRole},
    history::{utc_from_unix_ms, HistoryStore},
    network::{self, LanHosts},
    pairing::{Pairing, TestClock, TestRandom, MAX_TRACKED_IPS},
    security::Policy,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};
use std::{net::IpAddr, path::PathBuf};

/// Unix time of the test clock at its start (2026-09-09T…Z).
const T0_MS: i64 = 1_789_000_000_000;
const START: &str = "/api/v1/pairing/start";
const COMPLETE: &str = "/api/v1/pairing/complete";

struct Rig {
    owner: SocketAddr,
    remote: SocketAddr,
    neighbour: SocketAddr,
    coach: SocketAddr,
    clock: Arc<TestClock>,
    /// The pairing state of the station (the owner claim tests open it).
    pairing: Arc<Pairing>,
    path: PathBuf,
    /// The producer side of the hub.
    events: broadcast::Sender<crate::ServerEvent>,
    _store: Arc<HistoryStore>,
}

impl Drop for Rig {
    fn drop(&mut self) {
        if let Some(folder) = self.path.parent() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

/// Serves `state` on a new loopback listener. With `peer`, each request
/// has this peer address. The policy has the LAN host names of
/// `192.168.1.10` and `range-pc`.
async fn serve(state: AppState, peer: Option<&str>, role: Option<Role>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("address");
    let port = addr.port();
    let policy = security::shared(Policy::new(port, &[]));
    let hosts = network::lan_hosts(
        &["192.168.1.10".parse().expect("ip")],
        Some("range-pc"),
        port,
    );
    drop(LanHosts::new(
        Policy::new(port, &[]),
        Arc::clone(&policy),
        hosts,
    ));
    let mut app = crate::router(state, policy);
    if let Some(role) = role {
        app = app.layer(axum::Extension(TestRole(role)));
    }
    if let Some(peer) = peer {
        let peer: SocketAddr = peer.parse().expect("peer");
        app = app.layer(axum::middleware::map_request(
            move |mut request: axum::extract::Request| async move {
                request
                    .extensions_mut()
                    .insert(axum::extract::ConnectInfo(peer));
                request
            },
        ));
    }
    let app = app.into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, app).await });
    addr
}

async fn rig() -> Rig {
    rig_with(crate::network_api::NetworkState::local()).await
}

/// A rig with the network values `network` of the start.
async fn rig_with(network: Arc<crate::network_api::NetworkState>) -> Rig {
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
    let folder = std::env::temp_dir().join(format!("oosst-pairing-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("folder");
    let path = folder.join("oosst.db");
    let (store, _writer) = HistoryStore::open(path.clone()).expect("library");
    let clock = Arc::new(TestClock::new(T0_MS));
    let mut state = station.state.clone();
    state.history = Some(Arc::clone(&store));
    state.network = network;
    state.pairing = Arc::new(Pairing::new(
        Arc::clone(&clock) as _,
        Arc::new(TestRandom::new(7)),
    ));
    Rig {
        pairing: Arc::clone(&state.pairing),
        events: state.events.clone(),
        owner: serve(state.clone(), None, None).await,
        remote: serve(state.clone(), Some("192.168.1.20:50000"), None).await,
        neighbour: serve(state.clone(), Some("192.168.1.21:50000"), None).await,
        coach: serve(state, Some("192.168.1.22:50000"), Some(Role::Coach)).await,
        clock,
        path,
        _store: store,
    }
}

/// Sends one JSON request. Returns the status, the body and the header
/// block (lower case).
async fn request(to: SocketAddr, method: &str, path: &str, body: &str) -> (u16, Value, String) {
    let origin = format!("Origin: http://192.168.1.10:{}\r\n", to.port());
    request_with(to, method, path, &origin, body).await
}

/// Sends one JSON request with the header lines `headers` and without
/// another `Origin`.
async fn request_with(
    to: SocketAddr,
    method: &str,
    path: &str,
    headers: &str,
    body: &str,
) -> (u16, Value, String) {
    let host = format!("192.168.1.10:{}", to.port());
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\n{headers}\
         Connection: close\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect(to).await.expect("tcp");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut response = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(2), stream.read_to_end(&mut response)).await;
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

async fn post(to: SocketAddr, path: &str, body: &Value) -> (u16, Value, String) {
    request(to, "POST", path, &body.to_string()).await
}

/// The owner starts a pairing for `role`.
async fn start(rig: &Rig, role: &str) -> Value {
    let (status, body, head) = post(rig.owner, START, &json!({ "role": role })).await;
    assert_eq!(status, 200, "{body}");
    assert!(head.contains("cache-control: no-store"), "{head}");
    body
}

fn pin_of(started: &Value) -> String {
    started["pin"].as_str().expect("pin").to_owned()
}

fn wrong(pin: &str) -> String {
    format!(
        "{:06}",
        (pin.parse::<u32>().expect("digits") + 1) % 1_000_000
    )
}

fn client(credential: (&str, &str), id: &str) -> Value {
    json!({ credential.0: credential.1, "client_id": id, "client_name": "Coach iPad" })
}

fn error_code(body: &Value) -> &str {
    body["error"]["code"].as_str().unwrap_or_default()
}

fn token_bytes(token: &str) -> Vec<u8> {
    URL_SAFE_NO_PAD.decode(token).expect("base64url token")
}

fn library(rig: &Rig) -> Connection {
    Connection::open_with_flags(&rig.path, OpenFlags::SQLITE_OPEN_READ_ONLY).expect("library")
}

#[tokio::test]
async fn fr_net_003_pin_pairing_returns_a_token_bound_to_the_role() {
    let rig = rig().await;
    // Only the owner starts a pairing.
    let body = json!({"role": "coach"});
    let (status, text, _) = post(rig.remote, START, &body).await;
    assert_eq!((status, error_code(&text)), (401, "unauthorized"), "{text}");
    let (status, text, _) = post(rig.coach, START, &body).await;
    assert_eq!((status, error_code(&text)), (403, "not_allowed"), "{text}");

    let started = start(&rig, "coach").await;
    assert_eq!(started["role"], "coach");
    let pin = pin_of(&started);
    assert!(
        pin.len() == 6 && pin.bytes().all(|b| b.is_ascii_digit()),
        "{pin}"
    );
    let (status, paired, head) = post(rig.remote, COMPLETE, &client(("pin", &pin), "c-1")).await;
    assert_eq!(status, 200, "{paired}");
    assert_eq!(paired["role"], "coach");
    assert_eq!(paired["client_id"], "c-1");
    let token = paired["client_token"].as_str().expect("token");
    assert_eq!(token_bytes(token).len(), 16, "128-bit token");
    assert!(
        head.contains(&format!(
            "set-cookie: oosst_token={}; httponly; samesite=strict; path=/api/v1",
            token.to_ascii_lowercase()
        )),
        "{head}"
    );
    assert!(head.contains("cache-control: no-store"), "{head}");
    let (name, role): (String, String) = library(&rig)
        .query_row(
            "SELECT client_name, role FROM paired_client WHERE client_id='c-1'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("row");
    assert_eq!((name.as_str(), role.as_str()), ("Coach iPad", "coach"));

    // The pairing is used: the same PIN gets no second token.
    rig.clock.advance(Duration::from_secs(1));
    let (status, text, _) = post(rig.remote, COMPLETE, &client(("pin", &pin), "c-2")).await;
    assert_eq!((status, error_code(&text)), (404, "not_found"), "{text}");
}

/// Sets `network.qr_host` as the owner.
async fn select_qr_host(rig: &Rig, host: Value) {
    let patch = json!({"network": {"qr_host": host}}).to_string();
    let (status, body, _) = request(rig.owner, "PATCH", "/api/v1/settings/app", &patch).await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test]
async fn fr_net_003_pairing_qr_uses_selected_host() {
    let rig = rig().await;
    let port = rig.owner.port();
    // Automatic: the first address of the rank order.
    let started = start(&rig, "viewer").await;
    let payload = started["qr_payload"].as_str().expect("payload");
    assert!(
        payload.starts_with(&format!("http://192.168.1.10:{port}/pair#t=")),
        "{payload}"
    );
    // The owner selects the mDNS name; the next pairing uses it at once.
    select_qr_host(&rig, json!("Range-PC.local")).await;
    let started = start(&rig, "coach").await;
    let payload = started["qr_payload"].as_str().expect("payload");
    assert!(
        payload.starts_with(&format!("http://range-pc.local:{port}/pair#t=")),
        "{payload}"
    );
    let expected = crate::pairing_api::qr_svg(payload).expect("svg");
    assert_eq!(started["qr_svg"], expected);
}

#[tokio::test]
async fn fr_net_003_pairing_qr_ignores_missing_selected_host() {
    let rig = rig().await;
    select_qr_host(&rig, json!("10.0.0.5")).await;
    let started = start(&rig, "viewer").await;
    let payload = started["qr_payload"].as_str().expect("payload");
    let prefix = format!("http://192.168.1.10:{}/pair#t=", rig.owner.port());
    assert!(payload.starts_with(&prefix), "{payload}");
    // The pairing works with this QR code.
    let once = payload.strip_prefix(&prefix).expect(payload);
    let (status, paired, _) = post(
        rig.remote,
        COMPLETE,
        &json!({"one_time_token": once, "client_id": "c-qr", "client_name": "Phone"}),
    )
    .await;
    assert_eq!(status, 200, "{paired}");
}

#[tokio::test]
async fn fr_net_003_one_time_token_pairing() {
    let rig = rig().await;
    let started = start(&rig, "viewer").await;
    let payload = started["qr_payload"].as_str().expect("payload");
    let prefix = format!("http://192.168.1.10:{}/pair#t=", rig.owner.port());
    let once = payload.strip_prefix(&prefix).expect(payload);
    assert_eq!(token_bytes(once).len(), 16, "{payload}");
    let svg = started["qr_svg"].as_str().expect("svg");
    assert!(
        svg.contains("<svg") && svg.trim_end().ends_with("</svg>"),
        "{svg}"
    );
    assert!(!svg.contains(once), "the SVG has no token text");
    assert_eq!(
        started["expires_at"],
        utc_from_unix_ms(T0_MS as u128 + 300_000)
    );

    let (status, paired, _) = post(
        rig.remote,
        COMPLETE,
        &client(("one_time_token", once), "v-1"),
    )
    .await;
    assert_eq!(status, 200, "{paired}");
    assert_eq!(paired["role"], "viewer");
    assert_eq!(
        token_bytes(paired["client_token"].as_str().expect("token")).len(),
        16
    );
    // The token is for one use only.
    rig.clock.advance(Duration::from_secs(1));
    let (status, text, _) = post(
        rig.remote,
        COMPLETE,
        &client(("one_time_token", once), "v-2"),
    )
    .await;
    assert_eq!((status, error_code(&text)), (404, "not_found"), "{text}");
}

#[tokio::test]
async fn fr_net_003_request_with_a_role_is_refused() {
    let rig = rig().await;
    // The owner role is never granted, and only the two roles exist.
    for role in ["owner", "admin", ""] {
        let (status, text, _) = post(rig.owner, START, &json!({ "role": role })).await;
        assert_eq!(
            (status, error_code(&text)),
            (400, "invalid_args"),
            "{role}: {text}"
        );
        assert_eq!(text["error"]["details"]["field"], "role", "{text}");
    }
    let pin = pin_of(&start(&rig, "viewer").await);
    // The remote client cannot name a role, also not the role of the pairing.
    for role in ["owner", "coach", "viewer"] {
        let mut body = client(("pin", &pin), "r-1");
        body["role"] = json!(role);
        let (status, text, _) = post(rig.remote, COMPLETE, &body).await;
        assert_eq!(
            (status, error_code(&text)),
            (400, "invalid_args"),
            "{role}: {text}"
        );
        assert_eq!(text["error"]["details"]["field"], "role", "{text}");
        rig.clock.advance(Duration::from_secs(1));
    }
    // Other malformed requests are refused too.
    for body in [
        json!({"pin": pin, "client_id": "r-1", "client_name": "x", "extra": 1}),
        json!({"pin": pin, "one_time_token": "abc", "client_id": "r-1", "client_name": "x"}),
        json!({"client_id": "r-1", "client_name": "x"}),
        json!({"pin": pin, "client_id": "", "client_name": "x"}),
        json!({"pin": pin, "client_id": "r-1", "client_name": " "}),
    ] {
        let (status, text, _) = post(rig.remote, COMPLETE, &body).await;
        assert_eq!(
            (status, error_code(&text)),
            (400, "invalid_args"),
            "{body}: {text}"
        );
        rig.clock.advance(Duration::from_secs(1));
    }
    // The refused requests did not use the pairing.
    let (status, paired, _) = post(rig.remote, COMPLETE, &client(("pin", &pin), "r-1")).await;
    assert_eq!(status, 200, "{paired}");
    assert_eq!(paired["role"], "viewer");
}

#[tokio::test]
async fn fr_net_003_five_wrong_pins_end_the_pairing() {
    let rig = rig().await;
    let pin = pin_of(&start(&rig, "coach").await);
    for remaining in (0..5).rev() {
        let (status, text, _) =
            post(rig.remote, COMPLETE, &client(("pin", &wrong(&pin)), "w")).await;
        assert_eq!((status, error_code(&text)), (401, "unauthorized"), "{text}");
        assert_eq!(text["error"]["details"]["remaining"], remaining, "{text}");
        rig.clock.advance(Duration::from_secs(1));
    }
    // The 5th failure ended the pairing: the right PIN is refused now.
    let (status, text, _) = post(rig.remote, COMPLETE, &client(("pin", &pin), "w")).await;
    assert_eq!((status, error_code(&text)), (404, "not_found"), "{text}");
    assert_eq!(
        library(&rig)
            .query_row("SELECT count(*) FROM paired_client", [], |row| row
                .get::<_, i64>(0))
            .expect("count"),
        0
    );
    // The owner can start a new pairing.
    rig.clock.advance(Duration::from_secs(1));
    let pin = pin_of(&start(&rig, "coach").await);
    let (status, text, _) = post(rig.remote, COMPLETE, &client(("pin", &pin), "w")).await;
    assert_eq!(status, 200, "{text}");
}

#[tokio::test]
async fn fr_net_003_one_attempt_per_second_per_ip() {
    let rig = rig().await;
    let pin = pin_of(&start(&rig, "coach").await);
    let (status, text, _) = post(rig.remote, COMPLETE, &client(("pin", &wrong(&pin)), "a")).await;
    assert_eq!(status, 401, "{text}");
    rig.clock.advance(Duration::from_millis(999));
    // Within 1 s: 429 without a PIN check, also for the right PIN.
    let (status, text, head) = post(rig.remote, COMPLETE, &client(("pin", &pin), "a")).await;
    assert_eq!((status, error_code(&text)), (429, "rate_limited"), "{text}");
    assert!(head.contains("retry-after: 1"), "{head}");
    // Another address is not limited. Only two failures count: the 429
    // was not a PIN check.
    let (status, text, _) =
        post(rig.neighbour, COMPLETE, &client(("pin", &wrong(&pin)), "b")).await;
    assert_eq!(status, 401, "{text}");
    assert_eq!(text["error"]["details"]["remaining"], 3, "{text}");
    rig.clock.advance(Duration::from_millis(1));
    let (status, text, _) = post(rig.remote, COMPLETE, &client(("pin", &pin), "a")).await;
    assert_eq!(status, 200, "{text}");

    // The attempt table is bounded: many addresses do not grow it.
    let clock = Arc::new(TestClock::new(T0_MS));
    let pairing = Pairing::new(Arc::clone(&clock) as _, Arc::new(TestRandom::new(1)));
    let address = |n: usize| IpAddr::from([10, 1, (n / 256) as u8, (n % 256) as u8]);
    for n in 0..MAX_TRACKED_IPS {
        assert!(pairing.attempt(address(n)).is_ok(), "{n}");
    }
    assert!(pairing.attempt(address(MAX_TRACKED_IPS)).is_err());
    assert_eq!(pairing.tracked(), MAX_TRACKED_IPS);
    clock.advance(Duration::from_secs(1));
    for n in MAX_TRACKED_IPS..3 * MAX_TRACKED_IPS {
        assert!(pairing.attempt(address(n)).is_ok(), "{n}");
        clock.advance(Duration::from_millis(10));
    }
    assert!(pairing.tracked() <= MAX_TRACKED_IPS);
    // An IPv4-mapped IPv6 address is the same address.
    let mapped: IpAddr = "::ffff:10.1.2.250".parse().expect("ip");
    assert!(pairing.attempt(mapped).is_err());
}

#[tokio::test]
async fn fr_net_003_pairing_expires_after_the_ttl() {
    let rig = rig().await;
    // Default TTL: 300 s (`network.pairing_ttl_s`).
    let started = start(&rig, "coach").await;
    assert_eq!(
        started["expires_at"],
        utc_from_unix_ms(T0_MS as u128 + 300_000)
    );
    rig.clock.advance(Duration::from_secs(300));
    let (status, text, _) = post(
        rig.remote,
        COMPLETE,
        &client(("pin", &pin_of(&started)), "t"),
    )
    .await;
    assert_eq!((status, error_code(&text)), (404, "not_found"), "{text}");

    let pin = pin_of(&start(&rig, "coach").await);
    rig.clock.advance(Duration::from_millis(299_999));
    let (status, text, _) = post(rig.remote, COMPLETE, &client(("pin", &pin), "t")).await;
    assert_eq!(status, 200, "{text}");

    // The owner changes the TTL; it applies to the next pairing.
    let (status, text, _) = request(
        rig.owner,
        "PATCH",
        "/api/v1/settings/app",
        &json!({"network": {"pairing_ttl_s": 60}}).to_string(),
    )
    .await;
    assert_eq!(status, 200, "{text}");
    let now = T0_MS as u128 + 599_999;
    let started = start(&rig, "viewer").await;
    assert_eq!(started["expires_at"], utc_from_unix_ms(now + 60_000));
    rig.clock.advance(Duration::from_secs(60));
    let (status, text, _) = post(
        rig.remote,
        COMPLETE,
        &client(("pin", &pin_of(&started)), "u"),
    )
    .await;
    assert_eq!((status, error_code(&text)), (404, "not_found"), "{text}");
}

#[tokio::test]
async fn fr_net_003_nfr_sec_004_token_is_stored_as_a_hash() {
    let rig = rig().await;
    let pin = pin_of(&start(&rig, "coach").await);
    rig.clock.advance(Duration::from_millis(1_234));
    let (status, paired, _) = post(rig.remote, COMPLETE, &client(("pin", &pin), "h-1")).await;
    assert_eq!(status, 200, "{paired}");
    let token = paired["client_token"].as_str().expect("token").to_owned();
    let row: (Vec<u8>, String, String, String) = library(&rig)
        .query_row(
            "SELECT token_hash, created_utc, last_seen_utc,
                client_id||client_name||role||created_utc||last_seen_utc
            FROM paired_client WHERE client_id='h-1'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .expect("row");
    let expected: [u8; 32] = Sha256::digest(token.as_bytes()).into();
    assert_eq!(row.0, expected.to_vec(), "SHA-256 of the token");
    let utc = utc_from_unix_ms(T0_MS as u128 + 1_234);
    assert_eq!(
        (row.1.as_str(), row.2.as_str()),
        (utc.as_str(), utc.as_str())
    );
    assert!(!row.3.contains(&token));
    // The token text is in no file of the library.
    let mut files = 0;
    for entry in std::fs::read_dir(rig.path.parent().expect("folder")).expect("folder") {
        let path = entry.expect("entry").path();
        if path.is_file() {
            let bytes = std::fs::read(&path).expect("file");
            assert!(
                !bytes
                    .windows(token.len())
                    .any(|window| window == token.as_bytes()),
                "{}",
                path.display()
            );
            files += 1;
        }
    }
    assert!(files >= 1);
}

#[path = "pairing_token_tests.rs"]
mod tokens;

#[path = "pairing_revoke_tests.rs"]
mod revoke;

#[path = "network_api_tests.rs"]
mod network_info;

#[path = "pairing_claim_tests.rs"]
mod claim;
