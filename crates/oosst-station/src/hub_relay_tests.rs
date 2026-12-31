//! The relay of the hub over real sockets (FR-HUB-004, docs/19 E2E-02
//! and E2E-03 for the hub). A simulated station streams a session; a hub
//! lists it as `s-1` with a stored station token, and browser clients
//! connect to `/api/v1/hub/stations/s-1/ws`.

use super::*;
use crate::hub_discovery::{Discovery, Event, Sighting, Source};
use crate::hub_relay::{LOST_CODE, LOST_REASON};
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

const RELAY: &str = "/api/v1/hub/stations/s-1/ws";

/// A hub that lists the station at `station` as `s-1`, with a station
/// token when `paired`.
async fn hub(station: SocketAddr, paired: bool) -> (SocketAddr, Arc<Discovery>) {
    let base = super::station(HubConfig::default(), false).await;
    let discovery = Arc::new(Discovery::new(Arc::clone(&base.stats)));
    discovery.apply(Event::Resolved(Sighting {
        station_id: "s-1".to_owned(),
        name: "Lane 1".to_owned(),
        lane: 1,
        addresses: vec![station.ip()],
        port: station.port(),
        instance: None,
        url: None,
        source: Source::Manual,
    }));
    if paired {
        discovery.tokens.insert_for_test("s-1", "station-token");
    }
    let state = AppState {
        sensors: Arc::default(),
        mode: crate::hub_mode::StationMode::Hub,
        stations: Some(Arc::clone(&discovery)),
        ..base.state.clone()
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("address");
    let policy = security::shared(security::Policy::new(addr.port(), &[]));
    let app = crate::router(state, policy).into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, app).await });
    (addr, discovery)
}

fn hello(client_id: &str, resume: Option<&Client>) -> Value {
    let resume = resume.map(|previous| {
        let from: BTreeMap<&String, u64> = previous
            .last_seq
            .iter()
            .map(|(ch, seq)| (ch, seq + 1))
            .collect();
        json!({"epoch": previous.welcome["data"]["epoch"], "from_seq": from})
    });
    json!({"type": "hello", "data": {"protocol": PROTOCOL, "client_id": client_id,
        "client_name": "Hub browser", "token": "browser-token", "want": ["*"], "resume": resume}})
}

#[tokio::test]
async fn e2e_02_fr_hub_004_two_hub_clients_receive_identical_aim_sequences() {
    let station = station_named("s-1", true).await;
    let (hub, discovery) = hub(station.addr, true).await;
    let mut first = Client::connect_hello_at(hub, RELAY, hello("browser-1", None)).await;
    let mut second = Client::connect_hello_at(hub, RELAY, hello("browser-2", None)).await;
    assert_eq!(first.welcome["data"]["station"], station_info(&second));
    assert_eq!(
        first.welcome["data"]["snapshot"]["session"]["status"],
        "running"
    );
    tokio::join!(
        first.collect(Duration::from_millis(2500)),
        second.collect(Duration::from_millis(2500))
    );
    assert!(first.gaps.is_empty() && second.gaps.is_empty());
    assert!(contiguous(&first.aims) && contiguous(&second.aims));
    let from = *first
        .aims
        .keys()
        .next()
        .expect("aims")
        .max(second.aims.keys().next().expect("aims"));
    let to = *first
        .aims
        .keys()
        .next_back()
        .expect("aims")
        .min(second.aims.keys().next_back().expect("aims"));
    assert!(to >= from + 40, "too few common aim samples: {from}..={to}");
    for seq in from..=to {
        assert_eq!(first.aims.get(&seq), second.aims.get(&seq), "aim seq {seq}");
    }

    // A command through the relay is refused, and the session runs on.
    let ack = first
        .request(json!({"type": "cmd", "id": "r-1", "data": {"name": "session.pause"}}))
        .await;
    assert_eq!(ack["data"]["error"]["code"], "not_allowed", "{ack}");
    let relay = &stations(hub).await["relay"];
    assert_eq!(relay["connections"], 2, "{relay}");
    assert_eq!(relay["open"], 2, "{relay}");
    assert_eq!(relay["refused_messages"], 1, "{relay}");
    let snapshot = first
        .request(json!({"type": "ping", "id": "p", "data": {"t0": 1}}))
        .await;
    assert_eq!(snapshot["type"], "pong", "{snapshot}");
    drop(discovery);
}

/// The `station` object of a welcome.
fn station_info(client: &Client) -> Value {
    client.welcome["data"]["station"].clone()
}

#[tokio::test]
async fn e2e_03_fr_hub_004_reconnect_through_the_hub_resumes_without_missing_samples() {
    let station = station_named("s-1", true).await;
    let (hub, _discovery) = hub(station.addr, true).await;
    let mut client = Client::connect_hello_at(hub, RELAY, hello("browser-1", None)).await;
    client.collect(Duration::from_millis(800)).await;
    let before = client.aims.len();
    client.socket.close(None).await.expect("close");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let mut resumed = Client::connect_hello_at(hub, RELAY, hello("browser-1", Some(&client))).await;
    assert_eq!(
        resumed.welcome["data"]["epoch"],
        client.welcome["data"]["epoch"]
    );
    resumed.collect(Duration::from_millis(800)).await;
    assert!(resumed.gaps.is_empty(), "{:?}", resumed.gaps);
    let mut all = client.aims.clone();
    all.extend(resumed.aims.clone());
    assert!(contiguous(&all), "missing aim samples after the reconnect");
    assert!(
        all.len() > before + 50,
        "{before} samples before, {} in all",
        all.len()
    );
}

/// A station that accepts one WebSocket, answers the `hello` with
/// `answer` and closes. It returns the `hello` that it received.
async fn closing_station(
    answer: Value,
) -> (SocketAddr, oneshot::Receiver<(Value, Option<String>)>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("address");
    let (sender, received) = oneshot::channel();
    tokio::spawn(async move {
        // The hub reads the station id first.
        let (mut stream, _) = listener.accept().await.expect("accept");
        let mut request = [0_u8; 1024];
        let _ = stream.read(&mut request).await.expect("info request");
        let info = json!({"mode": "station", "station_id": "s-1", "lane_number": 1}).to_string();
        let info = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{info}",
            info.len()
        );
        stream.write_all(info.as_bytes()).await.expect("info");
        drop(stream);
        let (stream, _) = listener.accept().await.expect("accept");
        let mut bearer = None;
        // The tungstenite `Callback` trait fixes the error type of the closure.
        #[allow(clippy::result_large_err)]
        let callback = |request: &tokio_tungstenite::tungstenite::handshake::server::Request,
                        response| {
            bearer = request
                .headers()
                .get("authorization")
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);
            Ok(response)
        };
        let mut socket = tokio_tungstenite::accept_hdr_async(stream, callback)
            .await
            .expect("upgrade");
        let Some(Ok(Message::Text(text))) = socket.next().await else {
            panic!("no hello");
        };
        let hello: Value = serde_json::from_str(text.as_str()).expect("json");
        socket
            .send(Message::text(answer.to_string()))
            .await
            .expect("answer");
        let _ = socket.close(None).await;
        let _ = sender.send((hello, bearer));
    });
    (addr, received)
}

#[tokio::test]
async fn fr_hub_004_lost_station_connection_closes_the_browser_socket() {
    let (station, received) = closing_station(json!({"type": "welcome", "data": {}})).await;
    let (hub, _discovery) = hub(station, true).await;
    let origin = format!("http://127.0.0.1:{}", hub.port());
    let mut socket = open_at(hub, RELAY, Some(&origin)).await.expect("connect");
    socket
        .send(Message::text(hello("browser-1", None).to_string()))
        .await
        .expect("hello");
    let Some(Ok(Message::Text(welcome))) = socket.next().await else {
        panic!("no welcome");
    };
    assert!(welcome.as_str().contains("welcome"), "{welcome}");
    let (sent, bearer) = received.await.expect("station");
    assert_eq!(sent["data"]["token"], "station-token", "{sent}");
    assert_eq!(bearer.as_deref(), Some("Bearer station-token"));
    match socket.next().await {
        Some(Ok(Message::Close(Some(frame)))) => {
            assert_eq!(frame.code, CloseCode::from(LOST_CODE));
            assert_eq!(frame.reason.as_str(), LOST_REASON);
        }
        other => panic!("no close frame: {other:?}"),
    }
    let relay = &stations(hub).await["relay"];
    assert_eq!(relay["lost"], 1, "{relay}");
    assert_eq!(relay["open"], 0, "{relay}");
}

/// FR-HUB-004: the browser socket does not open while the station does not
/// answer, so the tile does not show the lane as connected.
#[tokio::test]
async fn fr_hub_004_no_browser_socket_without_a_station_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let off = listener.local_addr().expect("address");
    drop(listener);
    let (hub, _discovery) = hub(off, true).await;
    let origin = format!("http://127.0.0.1:{}", hub.port());
    match open_at(hub, RELAY, Some(&origin)).await {
        Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
            assert_eq!(response.status().as_u16(), 502);
        }
        other => panic!("not refused: {:?}", other.map(|_| ())),
    }
    let relay = &stations(hub).await["relay"];
    assert_eq!((&relay["lost"], &relay["open"]), (&json!(1), &json!(0)));
}

/// FR-HUB-003: a station that revokes the hub ends the pairing of that
/// lane only. The browser does not get the `error` of the station, because
/// it would delete its own hub token.
#[tokio::test]
async fn fr_hub_003_a_revoke_of_the_hub_on_a_lane_does_not_reach_the_browser() {
    let revoked = json!({"type": "error", "id": null, "data": {"code": "revoked",
        "message": "the owner revoked this client"}});
    let (station, _received) = closing_station(revoked).await;
    let (hub, discovery) = hub(station, true).await;
    let origin = format!("http://127.0.0.1:{}", hub.port());
    let mut socket = open_at(hub, RELAY, Some(&origin)).await.expect("connect");
    socket
        .send(Message::text(hello("browser-1", None).to_string()))
        .await
        .expect("hello");
    match socket.next().await {
        Some(Ok(Message::Close(Some(frame)))) => {
            assert_eq!(frame.code, CloseCode::from(LOST_CODE));
        }
        other => panic!("no close frame: {other:?}"),
    }
    assert_eq!(discovery.tokens.token("s-1"), None);
    assert_eq!(stations(hub).await["stations"][0]["paired"], false);
}

#[tokio::test]
async fn fr_hub_004_relay_needs_a_listed_and_paired_station() {
    let station = station_named("s-1", false).await;
    let (hub, _discovery) = hub(station.addr, false).await;
    let origin = format!("http://127.0.0.1:{}", hub.port());
    for (path, status) in [(RELAY, 409), ("/api/v1/hub/stations/s-9/ws", 404)] {
        match open_at(hub, path, Some(&origin)).await {
            Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
                assert_eq!(response.status().as_u16(), status, "{path}");
            }
            other => panic!("{path}: not refused: {:?}", other.map(|_| ())),
        }
    }
    // A station refuses the relay route (FR-HUB-001).
    let origin = format!("http://127.0.0.1:{}", station.addr.port());
    match open_at(station.addr, RELAY, Some(&origin)).await {
        Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
            assert_eq!(response.status().as_u16(), 409);
        }
        other => panic!("station mode: not refused: {:?}", other.map(|_| ())),
    }
}

#[tokio::test]
async fn fr_hub_004_the_target_of_a_lane_comes_from_its_station() {
    let station = station_named("s-1", false).await;
    let mut custom: Value = serde_json::from_str(include_str!(
        "../../../data/targets/issf_10m_air_pistol.json"
    ))
    .expect("target");
    custom["id"] = json!("club_target");
    custom["name"] = json!("Club target");
    crate::target_registry::set("club_target", &custom.to_string());
    let (address, discovery) = hub(station.addr, true).await;
    let path = |target: &str| format!("/api/v1/hub/stations/s-1/targets/{target}");
    assert_eq!(
        get_json(address, &path("club_target")).await["name"],
        "Club target"
    );
    assert_eq!(
        get_json(address, &path("issf_10m_air_pistol")).await["id"],
        "issf_10m_air_pistol"
    );
    assert_eq!(
        get_json(address, &path("no_target")).await["error"]["code"],
        "not_found"
    );
    assert_eq!(
        get_json(address, &path("a%2F..%2Fb")).await["error"]["code"],
        "invalid_args"
    );
    crate::hub_pairing::forget(&discovery, "s-1", "station-token");
    assert_eq!(
        get_json(address, &path("club_target")).await["error"]["code"],
        "not_paired"
    );
}

/// The state messages have only the last shots, so the ranking of the hub
/// page reads the session of the lane.
#[tokio::test]
async fn fr_hub_009_the_session_of_a_lane_comes_from_its_station() {
    let station = station_named("s-1", true).await;
    let (address, discovery) = hub(station.addr, true).await;
    let path = "/api/v1/hub/stations/s-1/session";
    let session = get_json(address, path).await;
    let own = get_json(station.addr, "/api/v1/session").await;
    assert!(session["session_id"].is_string(), "{session}");
    assert_eq!(session["session_id"], own["session_id"]);
    assert_eq!(session["shots_offset"], 0);
    assert!(session["shots"].is_array(), "{session}");
    crate::hub_pairing::forget(&discovery, "s-1", "station-token");
    assert_eq!(get_json(address, path).await["error"]["code"], "not_paired");
    assert_eq!(
        get_json(address, "/api/v1/hub/stations/s-9/session").await["error"]["code"],
        "not_paired"
    );
}

/// `GET /api/v1/hub/stations` of the hub.
async fn stations(hub: SocketAddr) -> Value {
    get_json(hub, "/api/v1/hub/stations").await
}

/// The JSON answer of `GET path` of the hub.
async fn get_json(hub: SocketAddr, path: &str) -> Value {
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        hub.port()
    );
    let mut stream = TcpStream::connect(hub).await.expect("tcp");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await.expect("read");
    let text = String::from_utf8_lossy(&response);
    let body = text.split("\r\n\r\n").nth(1).unwrap_or_default();
    serde_json::from_str(body).unwrap_or_else(|_| panic!("not json: {text}"))
}
