//! Protocol integration tests over real sockets against a simulated
//! session (docs/20 M4 acceptance; docs/19 E2E-02/E2E-03 at protocol
//! level; FR-NET-002, FR-NET-005, FR-NET-009, FR-EXT-005).

use crate::{
    app_settings, audio, camera,
    diagnostics::StationStats,
    hub::{Hub, HubConfig},
    protocol::{decode_aim_batch, PROTOCOL},
    security,
    session_actor::{run_actor_with_history, NewSessionSpec},
    task_guard::TaskGuard,
    AppState, Command,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{broadcast, mpsc, oneshot},
};
use tokio_tungstenite::{
    tungstenite::{client::IntoClientRequest, http::HeaderValue, Message},
    MaybeTlsStream, WebSocketStream,
};

struct Station {
    addr: SocketAddr,
    hub: Hub,
    stats: Arc<StationStats>,
    commands: mpsc::Sender<Command>,
    state: AppState,
    /// The Origin/Host policy of the guard (FR-NET-009).
    policy: security::SharedPolicy,
}

async fn station(config: HubConfig, simulate: bool) -> Station {
    let camera = camera::CameraSettingsStore::with_audio_test_history(Instant::now());
    station_with(config, simulate.then_some("simulator"), Arc::new(camera)).await
}

/// A station with the station id `id`, for the hub tests: the hub checks
/// the id at each address (FR-HUB-002).
async fn station_named(id: &str, simulate: bool) -> Station {
    let base = station(HubConfig::default(), simulate).await;
    let mut state = base.state.clone();
    state.network = Arc::new(crate::network_api::NetworkState::new(
        false,
        false,
        Some(id.to_owned()),
    ));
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

/// A station with a running session of `input_mode`, if one is given.
async fn station_with(
    config: HubConfig,
    input_mode: Option<&str>,
    camera_settings: Arc<camera::CameraSettingsStore>,
) -> Station {
    station_as(config, input_mode, camera_settings, None).await
}

/// A station whose clients all have `role` through the test-only seam
/// (FR-NET-003). With `None`, the peer address decides the role.
async fn station_as(
    config: HubConfig,
    input_mode: Option<&str>,
    camera_settings: Arc<camera::CameraSettingsStore>,
    role: Option<crate::access::Role>,
) -> Station {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    station_on(config, input_mode, camera_settings, role, listener, None).await
}

/// A station served on `listener`. With `peer`, each request has this
/// socket peer address in place of the real one (FR-NET-001, FR-NET-003).
async fn station_on(
    config: HubConfig,
    input_mode: Option<&str>,
    camera_settings: Arc<camera::CameraSettingsStore>,
    role: Option<crate::access::Role>,
    listener: TcpListener,
    peer: Option<SocketAddr>,
) -> Station {
    station_build(
        config,
        input_mode,
        camera_settings,
        role,
        listener,
        peer,
        None,
    )
    .await
}

/// A station as [`station_on`]. With `history`, the session actor and the
/// REST API use this library.
async fn station_build(
    config: HubConfig,
    input_mode: Option<&str>,
    camera_settings: Arc<camera::CameraSettingsStore>,
    role: Option<crate::access::Role>,
    listener: TcpListener,
    peer: Option<SocketAddr>,
    history: Option<(
        Arc<crate::history::HistoryStore>,
        crate::history::HistoryWriter,
    )>,
) -> Station {
    let (commands, receiver) = mpsc::channel(128);
    let (events, _) = broadcast::channel(2048);
    let stats = Arc::new(StationStats::new());
    let hub = Hub::new(config, Arc::clone(&stats));
    let guard = TaskGuard::new(commands.clone(), events.clone(), Arc::clone(&stats));
    hub.start_pump(&guard, events.subscribe());
    let (store, writer) = history.unzip();
    tokio::spawn(run_actor_with_history(receiver, events.clone(), writer));
    if let Some(input_mode) = input_mode {
        let (reply, result) = oneshot::channel();
        // Free training starts when it is created (preset `start: auto`).
        let new = Command::NewSession {
            spec: NewSessionSpec {
                title: "Protocol".into(),
                target_id: crate::session_api::default_target(),
                input_mode: input_mode.into(),
                ..NewSessionSpec::default()
            },
            reply,
        };
        commands.send(new).await.expect("new session");
        result.await.expect("reply").expect("session");
    }
    let state = AppState {
        sensors: Arc::default(),
        history: store,
        commands: commands.clone(),
        events,
        camera_settings,
        app_settings: Arc::new(app_settings::AppSettingsStore::load_from(
            std::env::temp_dir().join(format!("oosst-ws-test-{}.json", uuid::Uuid::now_v7())),
        )),
        audio: Arc::new(audio::AudioService::new()),
        stats: Arc::clone(&stats),
        hub: hub.clone(),
        pairing: crate::pairing::Pairing::system(),
        network: crate::network_api::NetworkState::local(),
        mode: crate::hub_mode::StationMode::Station,
        stations: None,
    };
    let addr = listener.local_addr().expect("address");
    let policy = security::shared(security::Policy::new(addr.port(), &[]));
    let mut app = crate::router(state.clone(), Arc::clone(&policy));
    if let Some(role) = role {
        app = app.layer(axum::Extension(crate::access::TestRole(role)));
    }
    if let Some(peer) = peer {
        // This layer runs after the connection layer of `serve`.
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
    Station {
        addr,
        hub,
        stats,
        commands,
        state,
        policy,
    }
}

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn open(
    addr: SocketAddr,
    origin: Option<&str>,
) -> Result<Socket, tokio_tungstenite::tungstenite::Error> {
    open_at(addr, "/api/v1/ws", origin).await
}

/// Opens the WebSocket at `path` of `addr`.
async fn open_at(
    addr: SocketAddr,
    path: &str,
    origin: Option<&str>,
) -> Result<Socket, tokio_tungstenite::tungstenite::Error> {
    let mut request = format!("ws://{addr}{path}").into_client_request()?;
    if let Some(origin) = origin {
        request
            .headers_mut()
            .insert("origin", HeaderValue::from_str(origin).expect("origin"));
    }
    tokio_tungstenite::connect_async(request)
        .await
        .map(|(socket, _)| socket)
}

/// A protocol client that records what it receives.
struct Client {
    socket: Socket,
    /// aim seq → (t_us, x_mm, y_mm)
    aims: BTreeMap<u64, (i64, f32, f32)>,
    gaps: Vec<Value>,
    last_seq: BTreeMap<String, u64>,
    welcome: Value,
    others: Vec<Value>,
}

impl Client {
    async fn connect(station: &Station, resume: Option<&Client>) -> Self {
        let resume = resume.map(|previous| {
            let from: BTreeMap<&String, u64> = previous
                .last_seq
                .iter()
                .map(|(ch, seq)| (ch, seq + 1))
                .collect();
            json!({"epoch": previous.welcome["data"]["epoch"], "from_seq": from})
        });
        let hello = json!({"type": "hello", "data": {"protocol": PROTOCOL, "client_id": "test",
            "client_name": "Protocol test", "want": ["*"], "resume": resume}});
        Self::connect_hello(station, hello).await
    }

    /// Connects with the given `hello` message.
    async fn connect_hello(station: &Station, hello: Value) -> Self {
        Self::connect_hello_at(station.addr, "/api/v1/ws", hello).await
    }

    /// Connects to the WebSocket at `path` of `addr` with `hello`.
    async fn connect_hello_at(addr: SocketAddr, path: &str, hello: Value) -> Self {
        let origin = format!("http://127.0.0.1:{}", addr.port());
        let mut socket = open_at(addr, path, Some(&origin)).await.expect("connect");
        let resume = hello["data"]
            .get("resume")
            .filter(|resume| !resume.is_null());
        let last_seq = resume_seqs(resume);
        socket
            .send(Message::text(hello.to_string()))
            .await
            .expect("hello");
        let mut client = Self {
            socket,
            aims: BTreeMap::new(),
            gaps: Vec::new(),
            last_seq,
            welcome: Value::Null,
            others: Vec::new(),
        };
        let welcome = client.next_json().await.expect("welcome");
        assert_eq!(welcome["type"], "welcome", "{welcome}");
        client.welcome = welcome;
        client
    }

    async fn next_json(&mut self) -> Option<Value> {
        loop {
            match self.socket.next().await? {
                Ok(Message::Text(text)) => return serde_json::from_str(text.as_str()).ok(),
                Ok(Message::Binary(bytes)) => self.record_batch(&bytes),
                Ok(Message::Close(_)) | Err(_) => return None,
                Ok(_) => {}
            }
        }
    }

    fn record_batch(&mut self, bytes: &[u8]) {
        let batch = decode_aim_batch(bytes).expect("aim batch");
        for (offset, record) in batch.records.iter().enumerate() {
            let seq = batch.first_seq + offset as u64;
            self.check_seq("aim", seq);
            self.aims
                .insert(seq, (record.t_us, record.x_mm, record.y_mm));
        }
    }

    /// Sequence numbers must continue without an unexplained jump (A6).
    fn check_seq(&mut self, ch: &str, seq: u64) {
        if let Some(last) = self.last_seq.get(ch) {
            assert_eq!(
                seq,
                last + 1,
                "{ch}: seq {seq} after {last} without a gap message"
            );
        }
        self.last_seq.insert(ch.to_owned(), seq);
    }

    fn record_json(&mut self, message: Value) {
        if message["type"] == "gap" {
            if let (Some(ch), Some(to)) =
                (message["ch"].as_str(), message["data"]["to_seq"].as_u64())
            {
                self.last_seq.insert(ch.to_owned(), to);
            }
            self.gaps.push(message);
            return;
        }
        if let (Some(ch), Some(seq)) = (message["ch"].as_str(), message["seq"].as_u64()) {
            self.check_seq(ch, seq);
        }
        self.others.push(message);
    }

    /// Reads for `duration`, recording everything.
    async fn collect(&mut self, duration: Duration) {
        let deadline = tokio::time::Instant::now() + duration;
        while let Ok(Some(message)) = tokio::time::timeout_at(deadline, self.next_json()).await {
            self.record_json(message);
        }
    }

    async fn request(&mut self, message: Value) -> Value {
        self.socket
            .send(Message::text(message.to_string()))
            .await
            .expect("send");
        loop {
            let reply = tokio::time::timeout(Duration::from_secs(2), self.next_json())
                .await
                .expect("reply in time")
                .expect("open socket");
            if matches!(
                reply["type"].as_str(),
                Some("pong" | "ack" | "error" | "snapshot")
            ) {
                return reply;
            }
            self.record_json(reply);
        }
    }
}

fn resume_seqs(resume: Option<&Value>) -> BTreeMap<String, u64> {
    resume
        .and_then(|resume| resume["from_seq"].as_object())
        .map(|from| {
            from.iter()
                .map(|(ch, seq)| (ch.clone(), seq.as_u64().expect("seq") - 1))
                .collect()
        })
        .unwrap_or_default()
}

fn contiguous(aims: &BTreeMap<u64, (i64, f32, f32)>) -> bool {
    match (aims.keys().next(), aims.keys().next_back()) {
        (Some(first), Some(last)) => (last - first + 1) as usize == aims.len(),
        _ => false,
    }
}

#[tokio::test]
async fn e2e_02_fr_net_002_two_clients_receive_identical_aim_sequences() {
    let station = station(HubConfig::default(), true).await;
    let mut shooter = Client::connect(&station, None).await;
    let mut coach = Client::connect(&station, None).await;
    assert_eq!(shooter.welcome["data"]["protocol"], PROTOCOL);
    assert_eq!(shooter.welcome["data"]["role"], "owner");
    assert_eq!(
        shooter.welcome["data"]["snapshot"]["session"]["status"],
        "running"
    );
    tokio::join!(
        shooter.collect(Duration::from_millis(2500)),
        coach.collect(Duration::from_millis(2500))
    );
    assert!(shooter.gaps.is_empty() && coach.gaps.is_empty());
    assert!(contiguous(&shooter.aims) && contiguous(&coach.aims));
    let from = *shooter
        .aims
        .keys()
        .next()
        .expect("aims")
        .max(coach.aims.keys().next().expect("aims"));
    let to = *shooter
        .aims
        .keys()
        .next_back()
        .expect("aims")
        .min(coach.aims.keys().next_back().expect("aims"));
    assert!(to >= from + 40, "overlap {from}..={to} too short");
    let overlap = |aims: &BTreeMap<u64, (i64, f32, f32)>| -> Vec<(u64, (i64, f32, f32))> {
        aims.range(from..=to)
            .map(|(seq, sample)| (*seq, *sample))
            .collect()
    };
    assert_eq!(overlap(&shooter.aims), overlap(&coach.aims));
    // Sample times increase with the seq.
    let times: Vec<i64> = shooter.aims.values().map(|(t_us, _, _)| *t_us).collect();
    assert!(times.windows(2).all(|pair| pair[0] < pair[1]));
}

#[tokio::test]
async fn e2e_03_fr_net_002_reconnect_resumes_without_missing_samples() {
    let station = station(HubConfig::default(), true).await;
    let mut witness = Client::connect(&station, None).await;
    let mut client = Client::connect(&station, None).await;
    let witness_run = tokio::spawn(async move {
        witness.collect(Duration::from_millis(3500)).await;
        witness
    });
    client.collect(Duration::from_millis(800)).await;
    let before = client.aims.len();
    client.socket.close(None).await.expect("close");
    // Disconnected for 1.5 s while the session keeps streaming.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let mut resumed = Client::connect(&station, Some(&client)).await;
    assert_eq!(
        resumed.welcome["data"]["epoch"],
        client.welcome["data"]["epoch"]
    );
    resumed.collect(Duration::from_millis(800)).await;
    assert!(resumed.gaps.is_empty(), "{:?}", resumed.gaps);
    let mut all = client.aims.clone();
    all.extend(resumed.aims.clone());
    assert!(contiguous(&all), "missing aim samples after reconnect");
    assert!(
        all.len() > before + 50,
        "{} samples before, {} total",
        before,
        all.len()
    );
    let witness = witness_run.await.expect("witness");
    for (seq, sample) in &all {
        if let Some(seen) = witness.aims.get(seq) {
            assert_eq!(seen, sample, "seq {seq} differs between clients");
        }
    }
}

#[tokio::test]
async fn fr_net_002_resume_past_the_replay_buffer_reports_a_gap() {
    let config = HubConfig {
        aim_max_entries: 10,
        ..HubConfig::default()
    };
    let station = station(config, true).await;
    let mut client = Client::connect(&station, None).await;
    client.collect(Duration::from_millis(300)).await;
    let last = *client.last_seq.get("aim").expect("aim received");
    client.socket.close(None).await.expect("close");
    // ~30 Hz simulator: well over 10 samples while away.
    tokio::time::sleep(Duration::from_millis(1000)).await;
    let mut resumed = Client::connect(&station, Some(&client)).await;
    resumed.collect(Duration::from_millis(300)).await;
    let gap = resumed
        .gaps
        .iter()
        .find(|gap| gap["ch"] == "aim")
        .expect("aim gap");
    assert_eq!(gap["data"]["from_seq"].as_u64(), Some(last + 1));
    assert_eq!(gap["data"]["reason"], "expired");
    assert_eq!(gap["data"]["epoch"], client.welcome["data"]["epoch"]);
    let first_after = *resumed.aims.keys().next().expect("aims after gap");
    assert_eq!(gap["data"]["to_seq"].as_u64(), Some(first_after - 1));
    assert!(contiguous(&resumed.aims));
}

#[tokio::test]
async fn fr_net_002_protocol_mismatch_is_refused() {
    let station = station(HubConfig::default(), false).await;
    let origin = format!("http://localhost:{}", station.addr.port());
    let mut socket = open(station.addr, Some(&origin)).await.expect("connect");
    let hello = json!({"type": "hello", "data": {"protocol": "oosst.v0"}});
    socket
        .send(Message::text(hello.to_string()))
        .await
        .expect("hello");
    let Some(Ok(Message::Text(text))) = socket.next().await else {
        panic!("error message")
    };
    let error: Value = serde_json::from_str(text.as_str()).expect("json");
    assert_eq!(error["type"], "error");
    assert_eq!(error["data"]["code"], "protocol_mismatch");
    assert!(matches!(
        socket.next().await,
        Some(Ok(Message::Close(_))) | None
    ));
}

#[tokio::test]
async fn fr_net_005_ping_pong_and_client_perf_reach_diagnostics() {
    let station = station(HubConfig::default(), true).await;
    let mut client = Client::connect(&station, None).await;
    client.collect(Duration::from_millis(200)).await;
    let pong = client
        .request(json!({"type": "ping", "id": "p1", "data": {"t0": 1234.5}}))
        .await;
    assert_eq!(pong["type"], "pong");
    assert_eq!(pong["id"], "p1");
    assert_eq!(pong["data"]["t0"], 1234.5);
    let (t1, t2) = (
        pong["data"]["t1"].as_i64().expect("t1"),
        pong["data"]["t2"].as_i64().expect("t2"),
    );
    assert!(0 < t1 && t1 <= t2);
    assert!(pong["data"]["session_offset_us"].is_i64(), "{pong}");
    let perf = json!({"type": "client.perf", "data": {"e2e_p50_ms": 12.5, "e2e_p95_ms": 30.0,
        "render_fps": 60.0, "dropped_render_frames": 1, "rtt_ms": 0.8, "bogus": "x"}});
    client
        .socket
        .send(Message::text(perf.to_string()))
        .await
        .expect("perf");
    let reply = client
        .request(json!({"type": "snapshot.get", "id": 7}))
        .await;
    assert_eq!(reply["type"], "snapshot");
    assert_eq!(reply["data"]["snapshot"]["session"]["status"], "running");
    let diagnostics = station.hub.diagnostics();
    let stored = &diagnostics["clients"][0]["perf"];
    assert_eq!(stored["e2e_p50_ms"], 12.5);
    assert_eq!(stored["e2e_p95_ms"], 30.0);
    assert!(stored.get("bogus").is_none());
    let invalid = client
        .request(json!({"type": "client.perf", "data": {"e2e_p50_ms": "slow"}}))
        .await;
    assert_eq!(invalid["data"]["code"], "invalid_args");
}

#[tokio::test]
async fn fr_net_002_subscribe_unsubscribe_and_unknown_messages() {
    let station = station(HubConfig::default(), true).await;
    let mut client = Client::connect(&station, None).await;
    client.collect(Duration::from_millis(200)).await;
    let ack = client
        .request(json!({"type": "unsubscribe", "id": "u", "data": {"ch": "*"}}))
        .await;
    assert_eq!(ack["data"]["ok"], true);
    client.collect(Duration::from_millis(100)).await;
    client.aims.clear();
    client.collect(Duration::from_millis(300)).await;
    assert!(
        client.aims.is_empty(),
        "unsubscribed client still receives aim"
    );
    let last = *client.last_seq.get("aim").expect("aim before unsubscribe");
    let ack = client
        .request(
            json!({"type": "subscribe", "id": "s", "data": {"ch": "aim", "from_seq": last + 1,
            "epoch": client.welcome["data"]["epoch"]}}),
        )
        .await;
    assert_eq!(ack["type"], "ack");
    assert_eq!(ack["data"]["result"]["ch"], "aim");
    assert!(
        ack["data"]["result"]["replayed"]
            .as_u64()
            .expect("replayed")
            > 0
    );
    assert!(contiguous(&client.aims) && client.aims.keys().next() == Some(&(last + 1)));
    let error = client.request(json!({"type": "teleport", "id": 1})).await;
    assert_eq!(error["data"]["code"], "unknown_type");
}

#[tokio::test]
async fn nfr_sec_003_a_client_has_at_most_64_channels() {
    let station = station(HubConfig::default(), true).await;
    let names = |count: usize| -> Vec<String> { (0..count).map(|i| format!("ch{i}")).collect() };
    let hello = |want: Vec<String>, from_seq: Value| {
        json!({"type": "hello", "data": {"protocol": PROTOCOL, "want": want,
            "resume": {"epoch": "e", "from_seq": from_seq}}})
    };
    let many: serde_json::Map<String, Value> =
        names(65).into_iter().map(|ch| (ch, json!(1))).collect();
    for refused in [
        hello(names(65), json!({})),
        hello(names(1), Value::Object(many)),
    ] {
        let origin = format!("http://127.0.0.1:{}", station.addr.port());
        let mut socket = open(station.addr, Some(&origin)).await.expect("connect");
        socket
            .send(Message::text(refused.to_string()))
            .await
            .expect("hello");
        let answer = socket.next().await.expect("answer").expect("message");
        let answer: Value = serde_json::from_str(answer.to_text().expect("text")).expect("json");
        assert_eq!(answer["data"]["code"], "invalid_args", "{answer}");
    }
    let mut client = Client::connect_hello(&station, hello(names(64), json!({}))).await;
    // A channel that the client has is no new channel.
    for (ch, ok) in [("aim", false), ("ch63", true)] {
        let request = json!({"type": "subscribe", "id": ch, "data": {"ch": ch}});
        let ack = client.request(request).await;
        assert_eq!(ack["data"]["ok"], ok, "{ack}");
    }
}

#[tokio::test]
async fn fr_ext_005_sensor_announce_and_frames_are_validated_not_streamed() {
    let station = station(HubConfig::default(), false).await;
    let mut client = Client::connect(&station, None).await;
    let announce = json!({"type": "sensor.announce", "id": "a", "data": {"stream_kind": "hr.bpm.v1",
        "device": {"name": "chest strap"}, "channel_code": 16}});
    let reply = client.request(announce).await;
    assert_eq!(reply["data"]["code"], "not_implemented");
    let bad = json!({"type": "sensor.announce", "id": "b", "data": {"stream_kind": "hr", "device": {}, "channel_code": 1}});
    assert_eq!(client.request(bad).await["data"]["code"], "invalid_args");
    client
        .socket
        .send(Message::binary(vec![0x10, 1, 0, 0]))
        .await
        .expect("frame");
    let reply = client.next_json().await.expect("reply");
    assert_eq!(reply["data"]["code"], "not_implemented");
    client
        .socket
        .send(Message::binary(vec![0x01, 1, 0, 0]))
        .await
        .expect("frame");
    let reply = client.next_json().await.expect("reply");
    assert_eq!(reply["data"]["code"], "invalid_frame");
}

#[path = "ws_spike_tests.rs"]
mod spike;

#[path = "ws_calibration_tests.rs"]
mod calibration;

#[path = "ws_command_tests.rs"]
mod commands;

#[path = "ws_role_tests.rs"]
mod roles;

#[path = "hub_mode_tests.rs"]
mod hub_mode;

#[path = "hub_stations_tests.rs"]
mod hub_stations;

#[path = "ws_notes_tests.rs"]
mod notes;

#[path = "connection_limit_tests.rs"]
mod connection_limits;

#[path = "ws_lan_tests.rs"]
mod lan;

#[path = "ws_lane_tests.rs"]
mod lane;

#[path = "pairing_tests.rs"]
mod pairing;

#[path = "hub_relay_tests.rs"]
mod hub_relay;

#[path = "hub_range_tests.rs"]
mod hub_range;

#[path = "hub_collect_tests.rs"]
mod hub_collect;

#[path = "presets_api_tests.rs"]
mod presets_api;

#[path = "what_if_tests.rs"]
mod what_if;

#[path = "fingerprint_tests.rs"]
mod fingerprint;

async fn http_status(addr: SocketAddr, request: &str) -> String {
    let mut stream = TcpStream::connect(addr).await.expect("tcp");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut response = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(2), stream.read_to_end(&mut response)).await;
    String::from_utf8_lossy(&response)
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned()
}

#[tokio::test]
async fn fr_net_009_foreign_origin_and_host_are_rejected_with_403() {
    let station = station(HubConfig::default(), false).await;
    let port = station.addr.port();
    let rebinding = http_status(
        station.addr,
        "GET /api/v1/info HTTP/1.1\r\nHost: attacker.example\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(rebinding.contains("403"), "{rebinding}");
    let own = format!("GET /api/v1/settings/trace HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n");
    assert!(http_status(station.addr, &own).await.contains("200"));
    let csrf = format!(
        "POST /api/v1/session/action HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://evil.example\r\n\
         Content-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
    );
    assert!(http_status(station.addr, &csrf).await.contains("403"));

    match open(station.addr, Some("http://evil.example")).await {
        Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
            assert_eq!(response.status(), 403)
        }
        other => panic!(
            "foreign-origin upgrade must be refused, got {:?}",
            other.map(|_| ())
        ),
    }
    assert!(
        open(station.addr, Some(&format!("http://127.0.0.1:{port}")))
            .await
            .is_ok()
    );
    let diagnostics = crate::diagnostics::build_security(&station.stats);
    assert_eq!(diagnostics["rejected_host"], 1);
    assert_eq!(diagnostics["rejected_origin"], 2);
}
