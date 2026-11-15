//! The list and the revoke of paired clients, and the pairing events
//! (FR-NET-006, FR-UI-004, docs/17 §2 and §4.8).

use super::{
    tokens::{bearer, call, cookie, hello, next, pair, socket, until},
    *,
};

const CLIENTS: &str = "/api/v1/pairing/clients";

/// An open WebSocket of a paired client with the cookie and the hello token.
async fn connect(rig: &Rig, token: &str) -> Socket {
    let mut ws = socket(rig.remote, &[("cookie", format!("oosst_token={token}"))])
        .await
        .expect("upgrade");
    let welcome = hello(&mut ws, Some(token), &["state"])
        .await
        .expect("welcome");
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    ws
}

fn rows(rig: &Rig) -> Vec<String> {
    let library = library(rig);
    let mut statement = library
        .prepare("SELECT client_id FROM paired_client ORDER BY client_id")
        .expect("query");
    let ids = statement
        .query_map([], |row| row.get(0))
        .expect("rows")
        .collect::<Result<_, _>>()
        .expect("ids");
    ids
}

#[tokio::test]
async fn fr_net_006_list_paired_clients() {
    let rig = rig().await;
    let coach = pair(&rig, "coach", "c-list").await;
    let viewer = pair(&rig, "viewer", "v-list").await;
    let _ws = connect(&rig, &coach).await;
    let (status, body, head) = request(rig.owner, "GET", CLIENTS, "").await;
    assert_eq!(status, 200, "{body}");
    assert!(head.contains("cache-control: no-store"), "{head}");
    let created = |ms: u128| utc_from_unix_ms(T0_MS as u128 + ms);
    assert_eq!(
        body,
        json!({"clients": [
            {"client_id": "c-list", "client_name": "Coach iPad", "role": "coach",
                "created_utc": created(0), "last_seen_utc": created(2_000), "connected": true},
            {"client_id": "v-list", "client_name": "Coach iPad", "role": "viewer",
                "created_utc": created(1_000), "last_seen_utc": created(1_000), "connected": false},
        ]})
    );
    // The list has no token and no hash.
    let text = body.to_string();
    for token in [&coach, &viewer] {
        assert!(!text.contains(token.as_str()), "{text}");
    }
    assert!(!text.contains("hash") && !text.contains("token"), "{text}");
}

#[tokio::test]
async fn fr_net_006_revoke_closes_the_sockets_and_refuses_the_token() {
    let rig = rig().await;
    let coach = pair(&rig, "coach", "c-revoke").await;
    let viewer = pair(&rig, "viewer", "v-keep").await;
    let mut first = connect(&rig, &coach).await;
    let mut second = connect(&rig, &coach).await;
    let mut kept = connect(&rig, &viewer).await;

    let path = format!("{CLIENTS}/c-revoke");
    let (status, body, _) = request(rig.owner, "DELETE", &path, "").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, json!({"client_id": "c-revoke", "closed_sockets": 2}));
    for ws in [&mut first, &mut second] {
        let error = until(ws, "error").await;
        assert_eq!(error["data"]["code"], "revoked", "{error}");
        assert!(next(ws).await.is_none(), "the socket must close");
    }
    // The token is refused at once, over REST and WebSocket.
    for extra in [bearer(&coach), cookie(&coach)] {
        let (status, body) = call(rig.remote, "GET", "/api/v1/session", &extra, "").await;
        assert_eq!((status, error_code(&body)), (401, "unauthorized"), "{body}");
    }
    match socket(rig.remote, &[("cookie", format!("oosst_token={coach}"))]).await {
        Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
            assert_eq!(response.status(), 401);
        }
        other => panic!("upgrade after revoke: {:?}", other.map(|_| ())),
    }
    assert_eq!(rows(&rig), vec!["v-keep".to_owned()]);
    // The other client keeps its socket and its token.
    kept.send(Message::text(
        json!({"type": "ping", "id": "p", "data": {"t0": 1}}).to_string(),
    ))
    .await
    .expect("ping");
    assert_eq!(until(&mut kept, "pong").await["id"], "p");
    let (status, body) = call(rig.remote, "GET", "/api/v1/session", &bearer(&viewer), "").await;
    assert_eq!(status, 200, "{body}");
    // An unknown client is not found.
    let (status, body, _) = request(rig.owner, "DELETE", &path, "").await;
    assert_eq!((status, error_code(&body)), (404, "not_found"), "{body}");
    let (_, body, _) = request(rig.owner, "GET", CLIENTS, "").await;
    assert_eq!(body["clients"].as_array().map(Vec::len), Some(1), "{body}");
}

#[tokio::test]
async fn fr_net_006_coach_cannot_manage_pairing() {
    let rig = rig().await;
    let coach = pair(&rig, "coach", "c-manage").await;
    let viewer = pair(&rig, "viewer", "v-manage").await;
    let revoke = format!("{CLIENTS}/v-manage");
    let role = json!({"role": "viewer"}).to_string();
    let calls = [
        ("GET", CLIENTS, String::new()),
        ("DELETE", revoke.as_str(), String::new()),
        ("POST", START, role),
    ];
    for token in [&coach, &viewer] {
        for (method, path, body) in &calls {
            let (status, text) = call(rig.remote, method, path, &bearer(token), body).await;
            assert_eq!(
                (status, error_code(&text)),
                (403, "not_allowed"),
                "{method} {path}: {text}"
            );
        }
    }
    for (method, path, body) in &calls {
        let (status, text) = call(rig.coach, method, path, "", body).await;
        assert_eq!((status, error_code(&text)), (403, "not_allowed"), "{text}");
        let (status, text) = call(rig.neighbour, method, path, "", body).await;
        assert_eq!((status, error_code(&text)), (401, "unauthorized"), "{text}");
    }
    assert_eq!(
        rows(&rig),
        vec!["c-manage".to_owned(), "v-manage".to_owned()]
    );
}

#[tokio::test]
async fn fr_ui_004_pairing_events_on_the_log_channel() {
    let rig = rig().await;
    let mut owner = socket(rig.owner, &[]).await.expect("upgrade");
    let welcome = hello(&mut owner, None, &["log"]).await.expect("welcome");
    assert_eq!(welcome["data"]["role"], "owner", "{welcome}");

    let token = pair(&rig, "coach", "c-log").await;
    let paired = until(&mut owner, "pairing.paired").await;
    assert_eq!(paired["ch"], "log", "{paired}");
    assert_eq!(paired["data"]["client_id"], "c-log", "{paired}");
    assert_eq!(paired["data"]["client_name"], "Coach iPad", "{paired}");
    assert_eq!(paired["data"]["role"], "coach", "{paired}");

    let pin = pin_of(&start(&rig, "viewer").await);
    for _ in 0..5 {
        let (status, text, _) =
            post(rig.remote, COMPLETE, &client(("pin", &wrong(&pin)), "x")).await;
        assert_eq!(status, 401, "{text}");
        rig.clock.advance(Duration::from_secs(1));
    }
    let ended = until(&mut owner, "pairing.ended").await;
    assert_eq!(ended["ch"], "log", "{ended}");
    assert_eq!(ended["data"]["failures"], 5, "{ended}");
    assert_eq!(ended["data"]["role"], "viewer", "{ended}");

    let (status, body, _) = request(rig.owner, "DELETE", &format!("{CLIENTS}/c-log"), "").await;
    assert_eq!(status, 200, "{body}");
    let revoked = until(&mut owner, "pairing.revoked").await;
    assert_eq!(revoked["ch"], "log", "{revoked}");
    assert_eq!(revoked["data"]["client_id"], "c-log", "{revoked}");
    assert_eq!(revoked["data"]["client_name"], "Coach iPad", "{revoked}");
    for event in [&paired, &ended, &revoked] {
        let text = event.to_string();
        assert!(!text.contains(&token) && !text.contains(&pin), "{text}");
    }
}
