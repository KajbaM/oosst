//! WebSocket `cmd` and the station `perf` channel over real sockets
//! (FR-NET-002, FR-NET-005; docs/17 §3.5, §3.7).

use super::*;

async fn session_status(commands: &mpsc::Sender<Command>) -> String {
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::Snapshot(reply))
        .await
        .expect("snapshot");
    result.await.expect("reply").status
}

#[tokio::test]
async fn fr_net_002_cmd_known_command_runs_through_the_session_actor() {
    let station = station(HubConfig::default(), true).await;
    let mut client = Client::connect(&station, None).await;
    let ack = client
        .request(
            json!({"type": "cmd", "id": "r-17", "data": {"name": "session.pause", "args": {}}}),
        )
        .await;
    assert_eq!(ack["type"], "ack", "{ack}");
    assert_eq!(ack["id"], "r-17", "{ack}");
    assert_eq!(ack["data"]["ok"], true, "{ack}");
    assert_eq!(session_status(&station.commands).await, "paused");
    let ack = client
        .request(json!({"type": "cmd", "id": "r-18", "data": {"name": "session.resume"}}))
        .await;
    assert_eq!(ack["id"], "r-18", "{ack}");
    assert_eq!(ack["data"]["ok"], true, "{ack}");
    assert_eq!(session_status(&station.commands).await, "running");
}

#[tokio::test]
async fn fr_net_002_cmd_unknown_command_is_refused_and_the_socket_stays_open() {
    let station = station(HubConfig::default(), true).await;
    let mut client = Client::connect(&station, None).await;
    let ack = client
        .request(json!({"type": "cmd", "id": "r-1", "data": {"name": "session.teleport"}}))
        .await;
    assert_eq!(ack["type"], "ack", "{ack}");
    assert_eq!(ack["id"], "r-1", "{ack}");
    assert_eq!(ack["data"]["ok"], false, "{ack}");
    assert_eq!(ack["data"]["error"]["code"], "unknown_command", "{ack}");
    assert!(ack["data"]["error"]["message"].is_string(), "{ack}");
    let pong = client
        .request(json!({"type": "ping", "id": "p", "data": {"t0": 1}}))
        .await;
    assert_eq!(pong["type"], "pong", "the socket must stay open");
    assert_eq!(session_status(&station.commands).await, "running");
}

#[tokio::test]
async fn fr_net_002_cmd_error_of_the_handler_is_acknowledged() {
    // No session runs, so the session actor refuses the pause.
    let station = station(HubConfig::default(), false).await;
    let mut client = Client::connect(&station, None).await;
    let ack = client
        .request(json!({"type": "cmd", "id": 5, "data": {"name": "session.pause"}}))
        .await;
    assert_eq!(ack["type"], "ack", "{ack}");
    assert_eq!(ack["id"], 5, "{ack}");
    assert_eq!(ack["data"]["ok"], false, "{ack}");
    assert_eq!(ack["data"]["error"]["code"], "invalid_state", "{ack}");
    let ack = client
        .request(json!({"type": "cmd", "id": 6, "data": {"args": {}}}))
        .await;
    assert_eq!(ack["data"]["error"]["code"], "invalid_args", "{ack}");
    let ack = client
        .request(
            json!({"type": "cmd", "id": 7, "data": {"name": "session.new",
            "args": {"title": "Over WebSocket", "target_id": "no_such_target"}}}),
        )
        .await;
    assert_eq!(ack["data"]["ok"], false, "{ack}");
    assert_eq!(ack["data"]["error"]["code"], "invalid_args", "{ack}");
    let ack = client
        .request(
            json!({"type": "cmd", "id": 8, "data": {"name": "session.new",
            "args": {"title": "Over WebSocket"}}}),
        )
        .await;
    assert_eq!(ack["data"]["ok"], true, "{ack}");
    assert!(ack["data"]["result"]["session_id"].is_string(), "{ack}");
    assert_eq!(session_status(&station.commands).await, "running");
}

#[tokio::test]
async fn fr_net_005_station_perf_channel() {
    let station = station(HubConfig::default(), true).await;
    tokio::spawn(crate::perf::run(station.state.clone(), crate::perf::PERIOD));
    let hello = json!({"type": "hello", "data": {"protocol": PROTOCOL, "client_id": "perf",
        "want": ["perf"]}});
    let mut client = Client::connect_hello(&station, hello).await;
    let first = tokio::time::timeout(Duration::from_secs(3), client.next_json())
        .await
        .expect("perf in time")
        .expect("open socket");
    assert_eq!(first["type"], "perf", "{first}");
    assert_eq!(first["ch"], "perf", "{first}");
    client.record_json(first);
    client.collect(Duration::from_millis(2500)).await;
    let perf: Vec<&Value> = client
        .others
        .iter()
        .filter(|message| message["type"] == "perf")
        .collect();
    assert_eq!(perf.len(), client.others.len(), "only perf was asked for");
    // One message per second: the first one and then two or three more.
    assert!(
        (3..=4).contains(&perf.len()),
        "{} perf messages",
        perf.len()
    );
    for message in &perf {
        let data = &message["data"];
        for key in [
            "cap_fps",
            "proc_fps",
            "drops",
            "drops_total",
            "lat_capture_ms",
            "lat_arrival_ms",
            "cpu_pct",
            "tracking",
        ] {
            assert!(data.get(key).is_some(), "perf.{key} is missing: {message}");
        }
    }
    let last = &perf.last().expect("perf")["data"];
    // The test camera has pipeline counters, so the rates have a value.
    assert!(last["cap_fps"].as_f64().is_some(), "{last}");
    assert!(last["proc_fps"].as_f64().is_some(), "{last}");
    assert!(last["drops"].as_u64().is_some(), "{last}");
    if cfg!(target_os = "linux") {
        assert!(
            last["cpu_pct"].as_f64().is_some_and(|cpu| cpu >= 0.0),
            "{last}"
        );
    }
}
