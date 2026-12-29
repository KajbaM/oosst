//! Client tokens over real sockets (FR-NET-003, docs/17 §2 and §3.2,
//! ADR-012): the `Authorization: Bearer` header, the WebSocket
//! `hello.data.token` and the media cookie `oosst_token`.

use super::*;
use crate::{access, protocol::PROTOCOL};

/// Pairs a client with `role` from the remote peer. Returns its token.
pub(super) async fn pair(rig: &Rig, role: &str, id: &str) -> String {
    let pin = pin_of(&start(rig, role).await);
    let (status, paired, _) = post(rig.remote, COMPLETE, &client(("pin", &pin), id)).await;
    assert_eq!(status, 200, "{paired}");
    // The next pairing attempt of this address is 1 s later.
    rig.clock.advance(Duration::from_secs(1));
    paired["client_token"].as_str().expect("token").to_owned()
}

pub(super) fn bearer(token: &str) -> String {
    format!("Authorization: Bearer {token}\r\n")
}

pub(super) fn cookie(token: &str) -> String {
    format!("Cookie: theme=dark; oosst_token={token}\r\n")
}

/// Sends one request from the station origin with the header lines
/// `extra`. Returns the status and the body.
pub(super) async fn call(
    to: SocketAddr,
    method: &str,
    path: &str,
    extra: &str,
    body: &str,
) -> (u16, Value) {
    let headers = format!("Origin: http://192.168.1.10:{}\r\n{extra}", to.port());
    let (status, body, _) = request_with(to, method, path, &headers, body).await;
    (status, body)
}

/// Opens a WebSocket from the station origin with the headers `extra`.
pub(super) async fn socket(
    to: SocketAddr,
    extra: &[(&'static str, String)],
) -> Result<Socket, tokio_tungstenite::tungstenite::Error> {
    socket_at(to, "/api/v1/ws", extra).await
}

/// Opens the WebSocket `path` as [`socket`] does.
pub(super) async fn socket_at(
    to: SocketAddr,
    path: &str,
    extra: &[(&'static str, String)],
) -> Result<Socket, tokio_tungstenite::tungstenite::Error> {
    let mut request = format!("ws://{to}{path}")
        .into_client_request()
        .expect("request");
    let origin = format!("http://127.0.0.1:{}", to.port());
    let headers = request.headers_mut();
    headers.insert("origin", HeaderValue::from_str(&origin).expect("origin"));
    for (name, value) in extra {
        headers.insert(*name, HeaderValue::from_str(value).expect("header"));
    }
    tokio_tungstenite::connect_async(request)
        .await
        .map(|(socket, _)| socket)
}

/// The next JSON message, or `None` when the socket closes.
pub(super) async fn next(socket: &mut Socket) -> Option<Value> {
    loop {
        let message = tokio::time::timeout(Duration::from_secs(5), socket.next())
            .await
            .expect("message in time");
        match message {
            Some(Ok(Message::Text(text))) => return serde_json::from_str(text.as_str()).ok(),
            Some(Ok(Message::Close(_)) | Err(_)) | None => return None,
            Some(Ok(_)) => {}
        }
    }
}

/// Sends `hello` with `token` and returns the first answer.
pub(super) async fn hello(
    socket: &mut Socket,
    token: Option<&str>,
    want: &[&str],
) -> Option<Value> {
    let mut data = json!({"protocol": PROTOCOL, "client_id": "remote-ws",
        "client_name": "Remote", "want": want});
    if let Some(token) = token {
        data["token"] = json!(token);
    }
    let hello = json!({"type": "hello", "data": data}).to_string();
    socket.send(Message::text(hello)).await.expect("hello");
    next(socket).await
}

/// Reads messages until one has the type `kind`.
pub(super) async fn until(socket: &mut Socket, kind: &str) -> Value {
    loop {
        let message = next(socket).await.unwrap_or_else(|| panic!("no {kind}"));
        if message["type"] == kind {
            return message;
        }
    }
}

#[tokio::test]
async fn fr_net_003_bearer_token_gives_the_stored_role() {
    let rig = rig().await;
    let coach = pair(&rig, "coach", "coach-1").await;
    let viewer = pair(&rig, "viewer", "viewer-1").await;
    for token in [&coach, &viewer] {
        let (status, body) = call(rig.remote, "GET", "/api/v1/session", &bearer(token), "").await;
        assert_eq!(status, 200, "{body}");
    }
    // The scheme name is not case sensitive.
    let lower = format!("authorization: bearer {viewer}\r\n");
    let (status, body) = call(rig.neighbour, "GET", "/api/v1/settings/app", &lower, "").await;
    assert_eq!(status, 200, "{body}");
    let patch = json!({"metrics": {"control_time_ms": 1500}}).to_string();
    let settings = "/api/v1/settings/app";
    let (status, body) = call(rig.remote, "PATCH", settings, &bearer(&viewer), &patch).await;
    assert_eq!((status, error_code(&body)), (403, "not_allowed"), "{body}");
    let (status, body) = call(rig.remote, "PATCH", settings, &bearer(&coach), &patch).await;
    assert_eq!(status, 200, "{body}");
    // A remote client is never the owner.
    let network = json!({"network": {"mdns": false}}).to_string();
    let (status, body) = call(rig.remote, "PATCH", settings, &bearer(&coach), &network).await;
    assert_eq!((status, error_code(&body)), (403, "not_allowed"), "{body}");
    let role = json!({"role": "viewer"}).to_string();
    let (status, body) = call(rig.remote, "POST", START, &bearer(&coach), &role).await;
    assert_eq!((status, error_code(&body)), (403, "not_allowed"), "{body}");

    // `last_seen_utc` follows the use of the token, at most once a minute.
    rig.clock.advance(Duration::from_secs(61));
    let (status, _) = call(rig.remote, "GET", "/api/v1/session", &bearer(&coach), "").await;
    assert_eq!(status, 200);
    let seen = utc_from_unix_ms(T0_MS as u128 + 63_000);
    let stored = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let value: String = library(&rig)
                .query_row(
                    "SELECT last_seen_utc FROM paired_client WHERE client_id='coach-1'",
                    [],
                    |row| row.get(0),
                )
                .expect("row");
            if value == seen {
                break value;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    assert_eq!(stored.ok().as_deref(), Some(seen.as_str()));
}

#[tokio::test]
async fn fr_net_003_hello_token_gives_the_stored_role() {
    let rig = rig().await;
    let coach = pair(&rig, "coach", "coach-ws").await;
    let viewer = pair(&rig, "viewer", "viewer-ws").await;
    // A browser sends the cookie with the upgrade and the token in hello.
    for (token, role) in [(&coach, Role::Coach), (&viewer, Role::Viewer)] {
        let mut ws = socket(rig.remote, &[("cookie", format!("oosst_token={token}"))])
            .await
            .expect("upgrade");
        let welcome = hello(&mut ws, Some(token), &["state"])
            .await
            .expect("welcome");
        assert_eq!(welcome["type"], "welcome", "{welcome}");
        assert_eq!(welcome["data"]["role"], role.name(), "{welcome}");
        assert_eq!(
            welcome["data"]["permissions"],
            json!(access::permissions(role))
        );
    }
    // A client without a browser sends the Bearer header with the upgrade.
    let mut ws = socket(
        rig.neighbour,
        &[("authorization", format!("Bearer {coach}"))],
    )
    .await
    .expect("upgrade");
    let welcome = hello(&mut ws, Some(&coach), &["state"])
        .await
        .expect("welcome");
    assert_eq!(welcome["data"]["role"], "coach", "{welcome}");
    // One socket has one client: a token of another client or an unknown
    // token in hello is refused, and the station closes the socket.
    for token in [viewer.clone(), format!("{coach}x"), String::new()] {
        let mut ws = socket(rig.remote, &[("cookie", format!("oosst_token={coach}"))])
            .await
            .expect("upgrade");
        let reply = hello(&mut ws, Some(&token), &["state"])
            .await
            .expect("reply");
        assert_eq!(reply["type"], "error", "{reply}");
        assert_eq!(reply["data"]["code"], "unauthorized", "{reply}");
        assert!(next(&mut ws).await.is_none(), "the socket must close");
    }
    // A loopback client stays the owner, also with a token.
    let mut ws = socket(rig.owner, &[]).await.expect("upgrade");
    let welcome = hello(&mut ws, Some(&viewer), &["state"])
        .await
        .expect("welcome");
    assert_eq!(welcome["data"]["role"], "owner", "{welcome}");
}

#[tokio::test]
async fn fr_net_003_unknown_token_gets_401() {
    let rig = rig().await;
    let coach = pair(&rig, "coach", "coach-2").await;
    // The valid token opens the route.
    let (status, body) = call(rig.remote, "GET", "/api/v1/session", &bearer(&coach), "").await;
    assert_eq!(status, 200, "{body}");
    let unknown = URL_SAFE_NO_PAD.encode([7u8; 16]);
    for extra in [
        bearer(&unknown),
        bearer(&format!("{coach}x")),
        bearer(""),
        format!("Authorization: Basic {coach}\r\n"),
        format!("Authorization: {coach}\r\n"),
        cookie(&unknown),
        // A wrong header does not fall back to a valid cookie.
        format!("{}{}", bearer(&unknown), cookie(&coach)),
    ] {
        let (status, body) = call(rig.remote, "GET", "/api/v1/session", &extra, "").await;
        assert_eq!(
            (status, error_code(&body)),
            (401, "unauthorized"),
            "{extra}: {body}"
        );
    }
    match socket(
        rig.remote,
        &[("authorization", format!("Bearer {unknown}"))],
    )
    .await
    {
        Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
            assert_eq!(response.status(), 401);
        }
        other => panic!("upgrade with an unknown token: {:?}", other.map(|_| ())),
    }
    // The public routes stay open.
    let (status, body) = call(rig.remote, "GET", "/api/v1/info", &bearer(&unknown), "").await;
    assert_eq!(status, 200, "{body}");
    // A loopback client stays the owner with an unknown token.
    let role = json!({"role": "viewer"}).to_string();
    let (status, body) = call(rig.owner, "POST", START, &bearer(&unknown), &role).await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test]
async fn fr_net_003_cookie_is_accepted_for_get_only() {
    let rig = rig().await;
    let coach = pair(&rig, "coach", "coach-3").await;
    let (status, body) = call(rig.remote, "GET", "/api/v1/session", &cookie(&coach), "").await;
    assert_eq!(status, 200, "{body}");
    // A state-changing request needs the Bearer header.
    let patch = json!({"metrics": {"control_time_ms": 1500}}).to_string();
    let settings = "/api/v1/settings/app";
    let pause = json!({"name": "session.pause"}).to_string();
    for (method, path, body) in [
        ("PATCH", settings, &patch),
        ("POST", "/api/v1/session/action", &pause),
    ] {
        let (status, text) = call(rig.remote, method, path, &cookie(&coach), body).await;
        assert_eq!(
            (status, error_code(&text)),
            (401, "unauthorized"),
            "{method} {path}: {text}"
        );
    }
    let (status, body) = call(rig.remote, "PATCH", settings, &bearer(&coach), &patch).await;
    assert_eq!(status, 200, "{body}");
    // The Origin check applies to a request with the token.
    let foreign = format!("Origin: http://attacker.example\r\n{}", bearer(&coach));
    let (status, body, _) = request_with(rig.remote, "PATCH", settings, &foreign, &patch).await;
    assert_eq!(
        (status, error_code(&body)),
        (403, "forbidden_origin"),
        "{body}"
    );
    // The WebSocket upgrade is a GET request: the cookie opens it.
    let mut ws = socket(rig.remote, &[("cookie", format!("oosst_token={coach}"))])
        .await
        .expect("upgrade");
    let welcome = hello(&mut ws, None, &["state"]).await.expect("welcome");
    assert_eq!(welcome["data"]["role"], "coach", "{welcome}");
}

#[tokio::test]
async fn fr_net_003_paired_viewer_receives_signal_cues() {
    let rig = rig().await;
    let viewer = pair(&rig, "viewer", "viewer-cue").await;
    let mut ws = socket(rig.remote, &[("cookie", format!("oosst_token={viewer}"))])
        .await
        .expect("upgrade");
    let welcome = hello(&mut ws, Some(&viewer), &["timer"])
        .await
        .expect("welcome");
    assert_eq!(welcome["data"]["role"], "viewer", "{welcome}");
    // The owner runs a match: the start of the match phase has a cue.
    let new = json!({"title": "Cues", "preset": "issf_10m_ap_qualification"});
    let (status, body, _) = post(rig.owner, "/api/v1/session", &new).await;
    assert_eq!(status, 200, "{body}");
    for name in ["session.start", "session.phase.next"] {
        let (status, body, _) = post(
            rig.owner,
            "/api/v1/session/action",
            &json!({ "name": name }),
        )
        .await;
        assert_eq!(status, 200, "{name}: {body}");
    }
    let cue = until(&mut ws, "signal.cue").await;
    assert_eq!(cue["ch"], "timer", "{cue}");
    assert!(cue["data"]["value"].is_string(), "{cue}");
}

/// The `Set-Cookie` pair (`name=value`) of a new pairing with `rig`.
async fn paired_cookie(rig: &Rig, id: &str) -> String {
    let pin = pin_of(&start(rig, "coach").await);
    let (status, paired, head) = post(rig.remote, COMPLETE, &client(("pin", &pin), id)).await;
    assert_eq!(status, 200, "{paired}");
    let token = paired["client_token"].as_str().expect("token");
    let name = head
        .lines()
        .find_map(|line| line.strip_prefix("set-cookie: "))
        .and_then(|cookie| cookie.split_once('='))
        .map(|(name, _)| name.to_owned())
        .expect("cookie");
    format!("{name}={token}")
}

#[tokio::test]
async fn fr_net_015_two_stations_of_one_computer_keep_their_pairings() {
    // A browser has one cookie store for all ports of a host: a cookie
    // with a known name replaces the old one.
    let (station, hub) = (rig().await, rig().await);
    let first = paired_cookie(&station, "tablet").await;
    let second = paired_cookie(&hub, "tablet").await;
    assert_ne!(first.split('=').next(), second.split('=').next());
    let both = format!("{first}; {second}");
    for to in [station.remote, hub.remote] {
        let (status, body) = call(
            to,
            "GET",
            "/api/v1/session",
            &format!("Cookie: {both}\r\n"),
            "",
        )
        .await;
        assert_eq!(status, 200, "{body}");
        socket(to, &[("cookie", both.clone())])
            .await
            .expect("upgrade");
    }
    // The cookie of the other port alone gives no role.
    let other = format!("Cookie: {second}\r\n");
    let (status, body) = call(station.remote, "GET", "/api/v1/session", &other, "").await;
    assert_eq!((status, error_code(&body)), (401, "unauthorized"), "{body}");
}

#[tokio::test]
async fn fr_net_015_a_client_with_the_cookie_of_an_older_version_stays_paired() {
    let rig = rig().await;
    let token = pair(&rig, "coach", "coach-old").await;
    let old = format!("Cookie: oosst_token={token}\r\n");
    let (status, body) = call(rig.remote, "GET", "/api/v1/session", &old, "").await;
    assert_eq!(status, 200, "{body}");
    // The cookie with the port comes first, also when it is second in the line.
    let port = rig.remote.port();
    let both = format!("Cookie: oosst_token=AAAA; oosst_token_{port}={token}\r\n");
    let (status, body) = call(rig.remote, "GET", "/api/v1/session", &both, "").await;
    assert_eq!(status, 200, "{body}");
}
