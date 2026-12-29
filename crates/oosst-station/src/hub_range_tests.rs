//! Range commands of the hub over real sockets (FR-HUB-005). Stations
//! without a session are listed in a hub with a station token; the hub
//! sends `session.new` and `session.start` to all of them at once.

use super::*;
use crate::hub_discovery::{Discovery, Event, Sighting, Source};

const COMMAND: &str = "/api/v1/hub/range/command";

/// A hub that lists each `(station_id, address, paired)`.
async fn hub(stations: &[(&str, SocketAddr, bool)]) -> SocketAddr {
    let base = super::station(HubConfig::default(), false).await;
    let discovery = Arc::new(Discovery::new(Arc::clone(&base.stats)));
    for (lane, (station_id, address, paired)) in (1u16..).zip(stations) {
        discovery.apply(Event::Resolved(Sighting {
            station_id: (*station_id).to_owned(),
            name: format!("Lane {lane}"),
            lane,
            addresses: vec![address.ip()],
            port: address.port(),
            instance: None,
            url: None,
            source: Source::Manual,
        }));
        if *paired {
            discovery
                .tokens
                .insert_for_test(station_id, "station-token");
        }
    }
    let state = AppState {
        sensors: Arc::default(),
        mode: crate::hub_mode::StationMode::Hub,
        stations: Some(discovery),
        ..base.state.clone()
    };
    serve(state).await
}

async fn serve(state: AppState) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("address");
    let policy = security::shared(security::Policy::new(addr.port(), &[]));
    let app = crate::router(state, policy).into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, app).await });
    addr
}

/// Sends one HTTP request and gives the status and the JSON body.
async fn http(addr: SocketAddr, method: &str, path: &str, body: Option<&Value>) -> (u16, Value) {
    let body = body.map(Value::to_string).unwrap_or_default();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        addr.port(),
        body.len()
    );
    let mut stream = TcpStream::connect(addr).await.expect("tcp");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await.expect("read");
    let text = String::from_utf8_lossy(&response);
    let status = text
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("no status: {text}"));
    let body = text.split("\r\n\r\n").nth(1).unwrap_or_default();
    (status, serde_json::from_str(body).unwrap_or(Value::Null))
}

async fn range(hub: SocketAddr, body: Value) -> (u16, Value) {
    http(hub, "POST", COMMAND, Some(&body)).await
}

fn new_match() -> Value {
    json!({"title": "Range match", "preset": "issf_10m_ap_qualification", "input_mode": "simulator"})
}

#[tokio::test]
async fn fr_hub_005_range_start_reaches_4_lanes_within_100_ms() {
    let ids = ["s-1", "s-2", "s-3", "s-4"];
    let mut stations = Vec::new();
    for id in ids {
        stations.push(station_named(id, false).await);
    }
    let listed: Vec<(&str, SocketAddr, bool)> = ids
        .iter()
        .zip(&stations)
        .map(|(id, station)| (*id, station.addr, true))
        .collect();
    let hub = hub(&listed).await;

    let (status, created) = range(
        hub,
        json!({"station_ids": ids, "name": "session.new", "args": new_match()}),
    )
    .await;
    assert_eq!(status, 200, "{created}");
    assert_eq!(created["applied"], 4, "{created}");

    let (status, started) = range(hub, json!({"station_ids": ids, "name": "session.start"})).await;
    assert_eq!(status, 200, "{started}");
    assert_eq!(started["applied"], 4, "{started}");
    let spread = started["spread_us"].as_i64().expect("spread");
    assert!(spread < 100_000, "the lanes started {spread} µs apart");
    for (lane, id) in started["lanes"].as_array().expect("lanes").iter().zip(ids) {
        assert_eq!(lane["station_id"], id, "{lane}");
        assert_eq!(lane["ok"], true, "{lane}");
        assert_eq!(lane["session_status"], "running", "{lane}");
    }
    for station in &stations {
        let (_, session) = http(station.addr, "GET", "/api/v1/session", None).await;
        assert_eq!(session["status"], "running", "{session}");
        assert_eq!(
            session["preset_id"], "issf_10m_ap_qualification",
            "{session}"
        );
        assert_eq!(
            session["timer"]["kind"]["phase"], "preparation_sighting",
            "each lane starts the preparation: {session}"
        );
    }
    let (_, list) = http(hub, "GET", "/api/v1/hub/stations", None).await;
    assert_eq!(
        list["range"],
        json!({"commands": 2, "applied": 8, "refused": 0, "failed": 0})
    );
}

/// FR-HUB-002, FR-HUB-005: the addresses of two lanes changed places.
/// The hub sends no command and no token to the wrong lane, and it keeps
/// the tokens.
#[tokio::test]
async fn fr_hub_005_a_command_does_not_go_to_another_station_at_the_address() {
    let first = station_named("s-1", false).await;
    let second = station_named("s-2", false).await;
    let hub = hub(&[("s-1", second.addr, true), ("s-2", first.addr, true)]).await;
    let (status, answer) = range(
        hub,
        json!({"station_ids": ["s-1", "s-2"], "name": "session.new", "args": new_match()}),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    for lane in answer["lanes"].as_array().expect("lanes") {
        assert_eq!(lane["ok"], false, "{answer}");
        assert_eq!(lane["error"]["code"], "station_changed", "{answer}");
    }
    for station in [&first, &second] {
        let (_, session) = http(station.addr, "GET", "/api/v1/session", None).await;
        assert!(session["session_id"].is_null(), "{session}");
    }
    let (_, list) = http(hub, "GET", "/api/v1/hub/stations", None).await;
    assert_eq!(list["discovery"]["identity_mismatches"], 2, "{list}");
    for entry in list["stations"].as_array().expect("stations") {
        assert_eq!(entry["paired"], true, "{list}");
        assert_eq!(entry["state"], "offline", "{list}");
    }
}

#[tokio::test]
async fn fr_hub_005_a_lane_that_refuses_is_shown_with_the_reason() {
    let free = station_named("s-1", false).await;
    // A lane with a running session refuses a new session.
    let busy = station_named("s-2", true).await;
    let unpaired = station_named("s-3", false).await;
    let hub = hub(&[
        ("s-1", free.addr, true),
        ("s-2", busy.addr, true),
        ("s-3", unpaired.addr, false),
    ])
    .await;
    let (status, answer) = range(
        hub,
        json!({"station_ids": ["s-1", "s-2", "s-3", "s-9"], "name": "session.new", "args": new_match()}),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["applied"], 1, "{answer}");
    let lanes = answer["lanes"].as_array().expect("lanes");
    assert_eq!(lanes[0]["ok"], true, "{answer}");
    assert_eq!(lanes[1]["ok"], false, "{answer}");
    assert_eq!(lanes[1]["status"], 409, "{answer}");
    assert!(
        !lanes[1]["error"]["message"]
            .as_str()
            .unwrap_or("")
            .is_empty(),
        "the reason of the station: {answer}"
    );
    assert_eq!(lanes[2]["error"]["code"], "not_paired", "{answer}");
    assert!(lanes[2]["status"].is_null(), "{answer}");
    assert_eq!(lanes[3]["error"]["code"], "not_found", "{answer}");
    let (_, session) = http(busy.addr, "GET", "/api/v1/session", None).await;
    assert_eq!(
        session["status"], "running",
        "the busy lane runs on: {session}"
    );
    let (_, list) = http(hub, "GET", "/api/v1/hub/stations", None).await;
    assert_eq!(
        list["range"],
        json!({"commands": 1, "applied": 1, "refused": 3, "failed": 0})
    );
}

/// A lane that accepts the connection and never answers does not hold the
/// other lanes, and it gets no second command before its answer.
#[tokio::test]
async fn fr_hub_021_a_silent_lane_gets_one_command_at_a_time() {
    let good = station_named("s-1", false).await;
    let silent = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let silent_addr = silent.local_addr().expect("address");
    let hub = hub(&[("s-1", good.addr, true), ("s-2", silent_addr, true)]).await;
    let ids = json!(["s-1", "s-2"]);
    let first = tokio::spawn(range(
        hub,
        json!({"station_ids": ids, "name": "session.new", "args": new_match()}),
    ));
    // The good lane has the session; the silent lane has the request.
    let _open = silent.accept().await.expect("accept");
    let created = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let (_, session) = http(good.addr, "GET", "/api/v1/session", None).await;
            if !session["session_id"].is_null() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });
    created.await.expect("the good lane gets the session");
    // The last answer of the good lane can still be on its way to the hub.
    let started = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let body = json!({"station_ids": ids, "name": "session.start"});
            let (status, answer) = range(hub, body).await;
            assert_eq!(status, 200, "{answer}");
            assert!(!first.is_finished(), "the first command still waits");
            assert_eq!(answer["lanes"][1]["error"]["code"], "lane_busy", "{answer}");
            assert!(answer["lanes"][1]["status"].is_null(), "{answer}");
            if answer["lanes"][0]["ok"] == true {
                break;
            }
            assert_eq!(answer["lanes"][0]["error"]["code"], "lane_busy", "{answer}");
        }
    });
    started.await.expect("the good lane starts");
    let (_, session) = http(good.addr, "GET", "/api/v1/session", None).await;
    assert_eq!(session["status"], "running", "{session}");
    // After the time-out, the hub sends to the silent lane again.
    let (status, answer) = first.await.expect("first command");
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["applied"], 1, "{answer}");
    assert_eq!(
        answer["lanes"][1]["error"]["code"], "station_timeout",
        "{answer}"
    );
    drop(silent);
    let (_, answer) = range(hub, json!({"station_ids": ["s-2"], "name": "session.end"})).await;
    assert_ne!(answer["lanes"][0]["error"]["code"], "lane_busy", "{answer}");
}

#[tokio::test]
async fn fr_hub_005_range_command_checks_the_body_and_the_mode() {
    let lane = station_named("s-1", false).await;
    let hub = hub(&[("s-1", lane.addr, true)]).await;
    for (body, field) in [
        (json!({"station_ids": ["s-1"], "name": "shot.undo"}), "name"),
        (
            json!({"station_ids": [], "name": "session.start"}),
            "station_ids",
        ),
        (
            json!({"station_ids": ["s-1", "s-1"], "name": "session.start"}),
            "station_ids",
        ),
        (
            json!({"station_ids": ["s-1"], "name": "session.start", "args": 5}),
            "args",
        ),
    ] {
        let (status, answer) = range(hub, body).await;
        assert_eq!(status, 400, "{answer}");
        assert_eq!(answer["error"]["details"]["field"], field, "{answer}");
    }
    let (status, answer) = range(
        lane.addr,
        json!({"station_ids": ["s-1"], "name": "session.start"}),
    )
    .await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!(answer["error"]["code"], "not_supported_in_station_mode");
}
