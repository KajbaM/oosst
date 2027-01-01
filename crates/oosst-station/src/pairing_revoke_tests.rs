//! The list and the revoke of paired clients, and the pairing events
//! (FR-NET-006, FR-UI-004, docs/17 §2 and §4.8).

use super::{
    tokens::{bearer, call, cookie, hello, next, pair, socket, socket_at, until},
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
async fn fr_net_006_nfr_sec_004_revoke_closes_the_sockets_and_refuses_the_token() {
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
        assert_eq!(body["error"]["details"]["reason"], "revoked", "{body}");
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

/// FR-NET-006: the relay socket of a hub is a socket of the hub client. A
/// revoke closes it, although the station of the lane still sends.
#[tokio::test]
async fn fr_net_006_revoke_closes_the_relay_sockets_of_a_hub() {
    use crate::hub_discovery::{Discovery, Event, Sighting, Source};
    let lane = station_named("s-1", true).await;
    let address = lane.addr;
    let rig = rig_of(crate::network_api::NetworkState::local(), |state| {
        let discovery = Arc::new(Discovery::new(Arc::clone(&state.stats)));
        discovery.apply(Event::Resolved(Sighting {
            station_id: "s-1".to_owned(),
            name: "Lane 1".to_owned(),
            lane: 1,
            addresses: vec![address.ip()],
            port: address.port(),
            instance: None,
            url: None,
            source: Source::Manual,
        }));
        discovery.tokens.insert_for_test("s-1", "station-token");
        state.mode = crate::hub_mode::StationMode::Hub;
        state.stations = Some(discovery);
    })
    .await;
    let remote = rig.remote;
    let open = |token: String| async move {
        let cookie = [("cookie", format!("oosst_token={token}"))];
        let mut ws = socket_at(remote, "/api/v1/hub/stations/s-1/ws", &cookie)
            .await
            .expect("relay");
        let welcome = hello(&mut ws, Some(&token), &["state"]).await;
        assert_eq!(welcome.expect("welcome")["type"], "welcome");
        ws
    };
    let mut revoked = open(pair(&rig, "coach", "c-relay").await).await;
    let mut kept = open(pair(&rig, "viewer", "v-relay").await).await;
    let path = format!("{CLIENTS}/c-relay");
    let (status, body, _) = request(rig.owner, "DELETE", &path, "").await;
    assert_eq!(status, 200, "{body}");
    let error = until(&mut revoked, "error").await;
    assert_eq!(error["data"]["code"], "revoked", "{error}");
    assert!(next(&mut revoked).await.is_none(), "the socket must close");
    kept.send(Message::text(
        json!({"type": "ping", "id": "p", "data": {"t0": 1}}).to_string(),
    ))
    .await
    .expect("ping");
    assert_eq!(until(&mut kept, "pong").await["id"], "p");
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

/// The `Set-Cookie` of a `complete` answer, split in its parts. The
/// attribute names are lower case.
fn cookie_parts(head: &str) -> Vec<String> {
    let line = head
        .lines()
        .find_map(|line| line.strip_prefix("set-cookie: "))
        .unwrap_or_else(|| panic!("no set-cookie in {head}"));
    line.split(';').map(|part| part.trim().to_owned()).collect()
}

#[tokio::test]
async fn fr_net_003_fr_net_006_cookie_lasts_one_year_and_revoke_refuses_it() {
    let rig = rig().await;
    let pin = pin_of(&start(&rig, "viewer").await);
    let (status, paired, head) =
        post(rig.remote, COMPLETE, &client(("pin", &pin), "v-cookie")).await;
    assert_eq!(status, 200, "{paired}");
    let token = paired["client_token"].as_str().expect("token").to_owned();
    let mut parts = cookie_parts(&head);
    assert_eq!(
        parts.remove(0),
        format!(
            "oosst_token_{}={}",
            rig.remote.port(),
            token.to_ascii_lowercase()
        )
    );
    parts.sort();
    // A persistent cookie: the browser keeps it after a restart.
    assert_eq!(
        parts,
        [
            "httponly",
            "max-age=31536000",
            "path=/api/v1",
            "samesite=strict"
        ],
        "{head}"
    );
    let (status, body) = call(rig.remote, "GET", "/api/v1/session", &cookie(&token), "").await;
    assert_eq!(status, 200, "{body}");
    // Revoke refuses the cookie at once, although the browser keeps it.
    let (status, body, _) = request(rig.owner, "DELETE", &format!("{CLIENTS}/v-cookie"), "").await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = call(rig.remote, "GET", "/api/v1/session", &cookie(&token), "").await;
    assert_eq!((status, error_code(&body)), (401, "unauthorized"), "{body}");
}

/// Reads the `log` messages of `ws` until one has the type `last`.
async fn log_until(ws: &mut Socket, last: &str) -> Vec<Value> {
    let mut messages = Vec::new();
    loop {
        let message = next(ws).await.unwrap_or_else(|| panic!("no {last}"));
        if message["ch"] == "log" {
            let done = message["type"] == last;
            messages.push(message);
            if done {
                return messages;
            }
        }
    }
}

/// Reads `count` messages of the `log` channel from `ws`.
async fn log_messages(ws: &mut Socket, count: usize) -> Vec<Value> {
    let mut messages = Vec::new();
    while messages.len() < count {
        let message = next(ws).await.expect("log message");
        if message["ch"] == "log" {
            messages.push(message);
        }
    }
    messages
}

#[tokio::test]
async fn fr_ui_004_pairing_events_reach_owner_clients_only() {
    let rig = rig().await;
    let mut owner = socket(rig.owner, &[]).await.expect("upgrade");
    hello(&mut owner, None, &["log"]).await.expect("welcome");
    let coach = pair(&rig, "coach", "c-audience").await;
    let viewer = pair(&rig, "viewer", "v-audience").await;
    log_until(&mut owner, "pairing.paired").await;
    log_until(&mut owner, "pairing.paired").await;
    let mut others = Vec::new();
    for token in [&coach, &viewer] {
        let mut ws = socket(rig.remote, &[("cookie", format!("oosst_token={token}"))])
            .await
            .expect("upgrade");
        let welcome = hello(&mut ws, Some(token), &["log"])
            .await
            .expect("welcome");
        let last = welcome["data"]["channels"]["log"]["last_seq"]
            .as_u64()
            .expect("log seq");
        others.push((ws, last));
    }

    pair(&rig, "viewer", "x-secret").await;
    let path = format!("{CLIENTS}/x-secret");
    let (status, body, _) = request(rig.owner, "DELETE", &path, "").await;
    assert_eq!(status, 200, "{body}");
    let seen = log_until(&mut owner, "pairing.revoked").await;
    let kinds: Vec<&str> = seen.iter().filter_map(|m| m["type"].as_str()).collect();
    assert_eq!(kinds, ["pairing.paired", "pairing.revoked"], "{seen:?}");

    // A message for all roles on the same channel.
    let notice = crate::ServerEvent {
        kind: "notice",
        ch: "log",
        seq: 0,
        t_us: 0,
        data: json!({"level": "info", "message": "for all"}),
        audience: crate::access::Class::Public,
        text: None,
        frame: None,
        session_id: None,
    };
    assert!(rig.events.send(notice).is_ok(), "the hub runs");
    assert_eq!(log_until(&mut owner, "notice").await.len(), 1);

    // A coach and a viewer get no pairing event and no client name. The
    // `log` sequence numbers stay without a jump, so a client sees no gap.
    let private = |message: &Value| {
        let text = message.to_string();
        assert!(
            !text.contains("x-secret") && !text.contains("Coach iPad"),
            "{text}"
        );
    };
    for (ws, last) in &mut others {
        let messages = log_messages(ws, 3).await;
        let seqs: Vec<u64> = messages.iter().filter_map(|m| m["seq"].as_u64()).collect();
        assert_eq!(seqs, [*last + 1, *last + 2, *last + 3], "{messages:?}");
        for message in &messages[..2] {
            assert_eq!(message["type"], "withheld", "{message}");
            assert_eq!(message["data"], json!({}), "{message}");
            private(message);
        }
        assert_eq!(messages[2]["type"], "notice", "{messages:?}");
        assert_eq!(messages[2]["data"]["message"], "for all");
    }

    // A replay to a viewer also withholds the pairing events.
    let mut ws = socket(rig.remote, &[("cookie", format!("oosst_token={viewer}"))])
        .await
        .expect("upgrade");
    let welcome = hello(&mut ws, Some(&viewer), &["log"])
        .await
        .expect("welcome");
    let epoch = welcome["data"]["epoch"].clone();
    drop(ws);
    let mut ws = socket(rig.remote, &[("cookie", format!("oosst_token={viewer}"))])
        .await
        .expect("upgrade");
    let resume = json!({"type": "hello", "data": {"protocol": crate::protocol::PROTOCOL,
        "client_id": "remote-ws", "client_name": "Remote", "token": viewer, "want": ["log"],
        "resume": {"epoch": epoch, "from_seq": {"log": 1}}}});
    ws.send(Message::text(resume.to_string()))
        .await
        .expect("hello");
    let replay = log_until(&mut ws, "notice").await;
    let seqs: Vec<u64> = replay.iter().filter_map(|m| m["seq"].as_u64()).collect();
    assert_eq!(seqs, (1..=5).collect::<Vec<u64>>(), "{replay:?}");
    for message in &replay[..4] {
        assert_eq!(message["type"], "withheld", "{message}");
        private(message);
    }
}

#[tokio::test]
async fn fr_net_003_fr_net_006_re_pair_closes_a_socket_of_the_old_token() {
    let rig = rig().await;
    let old = pair(&rig, "coach", "c-race").await;
    // Two sockets pass the upgrade with the old token. They send no
    // hello yet, so the hub does not know them.
    let headers = [("cookie", format!("oosst_token={old}"))];
    let mut cookie_only = socket(rig.remote, &headers).await.expect("upgrade");
    let mut new_hello = socket(rig.remote, &headers).await.expect("upgrade");
    // The same client pairs again: the old token stops working.
    let new = pair(&rig, "coach", "c-race").await;
    assert_ne!(new, old);

    // A socket of the old token without a hello token is closed.
    let answer = hello(&mut cookie_only, None, &["state"]).await;
    let answer = answer.expect("an answer before the close");
    assert_eq!(answer["type"], "error", "{answer}");
    assert_eq!(answer["data"]["code"], "revoked", "{answer}");
    assert!(
        next(&mut cookie_only).await.is_none(),
        "the socket must close"
    );
    // The new token in the hello does not make the old upgrade valid.
    let answer = hello(&mut new_hello, Some(&new), &["state"]).await;
    let answer = answer.expect("an answer before the close");
    assert_eq!(answer["type"], "error", "{answer}");
    assert_eq!(answer["data"]["code"], "unauthorized", "{answer}");
    assert!(
        next(&mut new_hello).await.is_none(),
        "the socket must close"
    );
    // A socket of the new token works.
    let mut ws = socket(rig.remote, &[("cookie", format!("oosst_token={new}"))])
        .await
        .expect("upgrade");
    let welcome = hello(&mut ws, Some(&new), &["state"])
        .await
        .expect("welcome");
    assert_eq!(welcome["type"], "welcome", "{welcome}");
    assert_eq!(welcome["data"]["role"], "coach", "{welcome}");
}
