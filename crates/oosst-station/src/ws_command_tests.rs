//! WebSocket `cmd` and the station `perf` channel over real sockets
//! (FR-NET-002, FR-NET-005; docs/17 §3.5, §3.7).

use super::*;
use oosst_core::session::ShotStatus;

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

/// FR-UI-004: the station refuses a new session while a session runs. Only
/// the client that asked for it gets the reason. The other clients get no
/// error, and the session continues.
#[tokio::test]
async fn fr_ui_004_a_refused_new_session_sends_no_error_to_other_clients() {
    let station = station(HubConfig::default(), true).await;
    let mut other = Client::connect(&station, None).await;
    let mut client = Client::connect(&station, None).await;
    let ack = client
        .request(
            json!({"type": "cmd", "id": "n", "data": {"name": "session.new",
            "args": {"title": "Second"}}}),
        )
        .await;
    assert_eq!(ack["data"]["ok"], false, "{ack}");
    let reason = ack["data"]["error"]["message"].as_str().unwrap_or_default();
    assert!(reason.contains("End the active session"), "{ack}");
    // The answer of this command comes after each message of the refusal.
    let ack = other
        .request(json!({"type": "cmd", "id": "p", "data": {"name": "session.pause"}}))
        .await;
    assert_eq!(ack["data"]["ok"], true, "{ack}");
    for client in [&other, &client] {
        let error = client.others.iter().find(|m| m["type"] == "error");
        assert_eq!(error, None);
    }
    assert_eq!(session_status(&station.commands).await, "paused");
}

#[tokio::test]
async fn fr_ses_005_cmd_excludes_and_includes_a_shot() {
    let station = station(HubConfig::default(), true).await;
    let mut client = Client::connect(&station, None).await;
    let shot = client
        .request(json!({"type": "cmd", "id": "s", "data": {"name": "sim.shot"}}))
        .await;
    assert_eq!(shot["data"]["ok"], true, "{shot}");
    let shot_status = || async {
        let (reply, result) = oneshot::channel();
        station
            .commands
            .send(Command::Snapshot(reply))
            .await
            .expect("snapshot");
        let snapshot = result.await.expect("reply");
        let shot = snapshot.shots.last().expect("shot").clone();
        (shot.status, shot.counted_tenths, snapshot.audit.len())
    };
    let ack = client
        .request(
            json!({"type": "cmd", "id": "x", "data": {"name": "shot.exclude",
            "args": {"shot_id": 0}}}),
        )
        .await;
    assert_eq!(ack["data"]["ok"], true, "{ack}");
    let (status, counted, audit) = shot_status().await;
    assert_eq!((status, counted, audit), (ShotStatus::Excluded, 0, 1));
    let ack = client
        .request(
            json!({"type": "cmd", "id": "y", "data": {"name": "shot.exclude",
            "args": {"shot_id": 0}}}),
        )
        .await;
    assert_eq!(ack["data"]["error"]["code"], "invalid_state", "{ack}");
    let ack = client
        .request(
            json!({"type": "cmd", "id": "i", "data": {"name": "shot.include",
            "args": {"shot_id": 0}}}),
        )
        .await;
    assert_eq!(ack["data"]["ok"], true, "{ack}");
    let (status, _, audit) = shot_status().await;
    assert_eq!((status, audit), (ShotStatus::Valid, 2));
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
            "devices",
        ] {
            assert!(data.get(key).is_some(), "perf.{key} is missing: {message}");
        }
    }
    let last = &perf.last().expect("perf")["data"];
    // The state of the devices for the lane tile of the hub (FR-HUB-024).
    assert_eq!(last["devices"]["camera"], "ok", "{last}");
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
