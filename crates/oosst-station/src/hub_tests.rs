//! Stream hub unit tests (FR-NET-002, FR-DET-009 protocol part).

use super::*;
use crate::ServerEvent;
use std::collections::BTreeMap;

fn hub(config: HubConfig) -> Hub {
    Hub::new(config, Arc::new(StationStats::new()))
}

fn event(kind: &'static str, ch: &'static str, t_us: i64, data: Value) -> ServerEvent {
    ServerEvent {
        kind,
        ch,
        // Producer sequence numbers are ignored by the hub.
        seq: 999,
        t_us,
        data,
        audience: crate::access::Class::Public,
        text: None,
        frame: None,
        session_id: None,
    }
}

fn aim(t_us: i64, x_mm: f64) -> ServerEvent {
    event("aim", AIM, t_us, json!({"x_mm": x_mm, "y_mm": -x_mm}))
}

fn connect(hub: &Hub, want: &[&str], spike_delay: bool) -> ClientHandle {
    connect_with(hub, want, spike_delay, None)
}

fn connect_with(
    hub: &Hub,
    want: &[&str],
    spike_delay: bool,
    resume: Option<(Option<String>, BTreeMap<String, u64>)>,
) -> ClientHandle {
    hub.connect(
        Connect {
            client_id: "test".into(),
            client_name: "Test".into(),
            want: want.iter().map(|ch| (*ch).to_owned()).collect(),
            spike_delay,
            resume,
            fallback_session: None,
            paired: None,
            role: crate::access::Role::Owner,
        },
        |channels, snapshot| {
            json!({"type": "welcome", "data": {"channels": channels, "snapshot": snapshot}})
                .to_string()
        },
    )
}

/// Drained messages as JSON (aim samples in their JSON form).
fn drain(hub: &Hub, client: &ClientHandle) -> Vec<Value> {
    let (items, spike_delay) = hub.drain(client);
    items
        .into_iter()
        .map(|item| match item {
            Outgoing::Entry(entry) => entry.to_json(spike_delay),
            Outgoing::Control(text) => serde_json::from_str(text.as_str()).expect("control JSON"),
        })
        .collect()
}

fn seqs(messages: &[Value], kind: &str) -> Vec<u64> {
    messages
        .iter()
        .filter(|message| message["type"] == kind)
        .map(|message| message["seq"].as_u64().expect("seq"))
        .collect()
}

fn of_type<'a>(messages: &'a [Value], kind: &str) -> Vec<&'a Value> {
    messages
        .iter()
        .filter(|message| message["type"] == kind)
        .collect()
}

#[test]
fn fr_net_002_hub_numbers_each_channel_ignoring_producer_seq() {
    let hub = hub(HubConfig::default());
    let client = connect(&hub, &[ALL], true);
    let now = Instant::now();
    hub.ingest(aim(10, 1.0), now);
    hub.ingest(
        event("state", "state", 10, json!({"status": "running"})),
        now,
    );
    hub.ingest(aim(20, 2.0), now);
    hub.ingest(event("shot", "shot", 20, json!({"number": 1})), now);
    hub.ingest(event("tracking_lost", AIM, 30, json!({})), now);
    let messages = drain(&hub, &client);
    assert_eq!(messages[0]["type"], "welcome");
    assert_eq!(seqs(&messages, "aim"), [1, 2]);
    assert_eq!(seqs(&messages, "state"), [1]);
    assert_eq!(seqs(&messages, "shot"), [1]);
    // Every message of the aim channel takes the next aim seq.
    assert_eq!(seqs(&messages, "tracking_lost"), [3]);
    assert_eq!(messages[1]["data"]["x_mm"], 1.0);
    assert_eq!(messages[1]["data"]["flags"], 1);
}

#[test]
fn fr_net_002_two_clients_receive_identical_aim_sequences() {
    let hub = hub(HubConfig::default());
    let shooter = connect(&hub, &[ALL], true);
    let coach = connect(&hub, &["aim", "shot"], true);
    let now = Instant::now();
    let mut shooter_seen = Vec::new();
    for index in 0..1000 {
        hub.ingest(aim(index * 10_000, index as f64 * 0.01), now);
        if index % 7 == 0 {
            shooter_seen.extend(drain(&hub, &shooter));
        }
    }
    shooter_seen.extend(drain(&hub, &shooter));
    let coach_seen = drain(&hub, &coach);
    let aims = |messages: &[Value]| -> Vec<Value> {
        of_type(messages, "aim").into_iter().cloned().collect()
    };
    assert_eq!(aims(&shooter_seen).len(), 1000);
    assert_eq!(aims(&shooter_seen), aims(&coach_seen));
    assert_eq!(seqs(&coach_seen, "aim"), (1..=1000).collect::<Vec<_>>());
    assert!(of_type(&coach_seen, "gap").is_empty());
}

#[test]
fn fr_net_002_resume_replays_missed_messages_in_hub_order() {
    let hub = hub(HubConfig::default());
    let first = connect(&hub, &[ALL], true);
    let now = Instant::now();
    for index in 1..=5 {
        hub.ingest(aim(index * 10, 0.0), now);
    }
    let seen = drain(&hub, &first);
    assert_eq!(seqs(&seen, "aim"), [1, 2, 3, 4, 5]);
    drop(first);
    // Disconnected: an aim, a shot, two more aims.
    hub.ingest(aim(60, 0.0), now);
    hub.ingest(event("shot", "shot", 60, json!({"number": 1})), now);
    hub.ingest(aim(70, 0.0), now);
    hub.ingest(aim(80, 0.0), now);
    let from = BTreeMap::from([("aim".to_owned(), 6), ("shot".to_owned(), 1)]);
    let second = connect_with(
        &hub,
        &[ALL],
        true,
        Some((Some(hub.epoch().to_owned()), from)),
    );
    hub.ingest(aim(90, 0.0), now);
    let messages = drain(&hub, &second);
    let order: Vec<(String, u64)> = messages
        .iter()
        .skip(1)
        .map(|message| {
            (
                message["type"].as_str().expect("type").to_owned(),
                message["seq"].as_u64().expect("seq"),
            )
        })
        .collect();
    assert_eq!(messages[0]["type"], "welcome");
    assert_eq!(
        order,
        [
            ("aim".into(), 6),
            ("shot".into(), 1),
            ("aim".into(), 7),
            ("aim".into(), 8),
            ("aim".into(), 9)
        ]
    );
}

#[test]
fn fr_net_002_expired_replay_reports_an_explicit_gap() {
    let hub = hub(HubConfig {
        aim_max_entries: 10,
        ..HubConfig::default()
    });
    let now = Instant::now();
    for index in 1..=30 {
        hub.ingest(aim(index * 10, 0.0), now);
    }
    let from = BTreeMap::from([("aim".to_owned(), 5)]);
    let client = connect_with(
        &hub,
        &["aim"],
        true,
        Some((Some(hub.epoch().to_owned()), from)),
    );
    let messages = drain(&hub, &client);
    assert_eq!(
        messages[0]["data"]["channels"]["aim"],
        json!({"last_seq": 30, "buffer_from_seq": 21})
    );
    let gap = &messages[1];
    assert_eq!(gap["type"], "gap");
    assert_eq!(gap["ch"], "aim");
    assert_eq!(gap["data"]["from_seq"], 5);
    assert_eq!(gap["data"]["to_seq"], 20);
    assert_eq!(gap["data"]["reason"], "expired");
    assert_eq!(gap["data"]["epoch"], hub.epoch());
    assert_eq!(seqs(&messages, "aim"), (21..=30).collect::<Vec<_>>());
}

#[test]
fn fr_net_002_aim_ring_keeps_the_last_120_seconds() {
    let hub = hub(HubConfig::default());
    let start = Instant::now();
    hub.ingest(aim(1, 0.0), start);
    hub.ingest(aim(2, 0.0), start + Duration::from_secs(60));
    hub.tick(start + Duration::from_secs(121));
    let client = connect(&hub, &["aim"], true);
    let messages = drain(&hub, &client);
    assert_eq!(messages[0]["data"]["channels"]["aim"]["buffer_from_seq"], 2);
}

#[test]
fn fr_net_002_other_epoch_is_a_gap_not_a_replay() {
    let hub = hub(HubConfig::default());
    let now = Instant::now();
    hub.ingest(aim(10, 0.0), now);
    let from = BTreeMap::from([("aim".to_owned(), 1)]);
    let client = connect_with(
        &hub,
        &[ALL],
        true,
        Some((Some("previous-run".into()), from)),
    );
    let messages = drain(&hub, &client);
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[1]["type"], "gap");
    assert_eq!(messages[1]["data"]["reason"], "epoch");
}

#[test]
fn fr_net_002_nfr_rel_004_slow_client_drops_oldest_with_gap_without_affecting_others() {
    let hub = hub(HubConfig {
        client_queue_bytes: 4096,
        ..HubConfig::default()
    });
    let slow = connect(&hub, &["aim", "shot"], true);
    let fast = connect(&hub, &["aim", "shot"], true);
    drain(&hub, &slow);
    let now = Instant::now();
    let mut fast_seen = Vec::new();
    for index in 1..=1000 {
        hub.ingest(aim(index * 10, 0.0), now);
        fast_seen.extend(drain(&hub, &fast));
    }
    hub.ingest(event("shot", "shot", 10_010, json!({"number": 1})), now);
    fast_seen.extend(drain(&hub, &fast));
    assert_eq!(seqs(&fast_seen, "aim"), (1..=1000).collect::<Vec<_>>());
    assert!(of_type(&fast_seen, "gap").is_empty());

    let slow_seen = drain(&hub, &slow);
    let gap = &slow_seen[0];
    assert_eq!(gap["type"], "gap");
    assert_eq!(gap["data"]["reason"], "slow_client");
    assert_eq!(gap["data"]["from_seq"], 1);
    let kept = seqs(&slow_seen, "aim");
    assert_eq!(gap["data"]["to_seq"].as_u64(), Some(kept[0] - 1));
    assert_eq!(gap["data"]["dropped"].as_u64(), Some(kept[0] - 1));
    assert_eq!(*kept.last().expect("newest kept"), 1000);
    assert!(kept.len() < 1000);
    assert_eq!(seqs(&slow_seen, "shot"), [1]);
    let diagnostics = hub.diagnostics();
    assert_eq!(diagnostics["dropped_events"].as_u64(), Some(kept[0] - 1));
    let clients = diagnostics["clients"].as_array().expect("clients");
    assert_eq!(
        clients
            .iter()
            .map(|c| c["dropped"].as_u64().expect("dropped"))
            .sum::<u64>(),
        kept[0] - 1
    );
    assert_eq!(hub.0.stats.diagnostic_lagged_events(), kept[0] - 1);
}

#[test]
fn fr_net_002_hub_lag_reserves_a_seq_and_reports_the_loss() {
    let hub = hub(HubConfig::default());
    let client = connect(&hub, &[ALL], true);
    let now = Instant::now();
    hub.ingest(aim(10, 0.0), now);
    hub.lagged(5);
    hub.ingest(aim(20, 0.0), now);
    let messages = drain(&hub, &client);
    assert_eq!(seqs(&messages, "aim"), [1, 3]);
    let gap = of_type(&messages, "gap");
    assert_eq!(gap.len(), 1);
    assert_eq!(gap[0]["data"]["from_seq"], 2);
    assert_eq!(gap[0]["data"]["to_seq"], 2);
    assert_eq!(gap[0]["data"]["reason"], "hub_lagged");
    assert_eq!(gap[0]["data"]["dropped"], 5);
    // A later replay over the reserved seq reports it too.
    let from = BTreeMap::from([("aim".to_owned(), 1)]);
    let late = connect_with(
        &hub,
        &["aim"],
        true,
        Some((Some(hub.epoch().to_owned()), from)),
    );
    let replay = drain(&hub, &late);
    assert_eq!(seqs(&replay, "aim"), [1, 3]);
    assert_eq!(of_type(&replay, "gap")[0]["data"]["from_seq"], 2);
}

#[test]
fn fr_net_002_subscribe_from_seq_replaces_queued_messages() {
    let hub = hub(HubConfig::default());
    let now = Instant::now();
    for index in 1..=4 {
        hub.ingest(aim(index * 10, 0.0), now);
    }
    let client = connect(&hub, &["aim"], true);
    hub.ingest(aim(50, 0.0), now);
    let result = hub.subscribe(
        &client,
        &Subscribe {
            ch: "aim".into(),
            from_seq: Some(2),
            epoch: Some(hub.epoch().to_owned()),
            spike_delay: None,
        },
    );
    assert_eq!(result["replayed"], 4);
    assert_eq!(result["last_seq"], 5);
    let messages = drain(&hub, &client);
    assert_eq!(seqs(&messages, "aim"), [2, 3, 4, 5]);
    hub.unsubscribe(&client, "aim");
    hub.ingest(aim(60, 0.0), now);
    assert!(drain(&hub, &client).is_empty());
}

#[test]
fn fr_net_002_snapshot_carries_latest_state_messages_only() {
    let hub = hub(HubConfig::default());
    let now = Instant::now();
    hub.ingest(
        event("state", "state", 1, json!({"status": "created"})),
        now,
    );
    hub.ingest(
        event(
            "trace_settings",
            "state",
            2,
            json!({"outside_hold_ms": 1500}),
        ),
        now,
    );
    hub.ingest(
        event("state", "state", 3, json!({"status": "running"})),
        now,
    );
    hub.ingest(event("error", "state", 4, json!({"message": "boom"})), now);
    hub.ingest(
        event("episode.start", "episode", 5, json!({"id": "e1"})),
        now,
    );
    assert!(hub.has_session_state());
    let client = connect(&hub, &[ALL], true);
    let welcome = &drain(&hub, &client)[0];
    let snapshot = &welcome["data"]["snapshot"];
    assert_eq!(snapshot["session"], json!({"status": "running"}));
    let kinds: Vec<&str> = snapshot["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .map(|message| message["type"].as_str().expect("type"))
        .collect();
    assert_eq!(kinds, ["trace_settings", "state", "episode.start"]);
    assert_eq!(snapshot["messages"][1]["seq"], 3);
    hub.push_snapshot(&client, Some(json!("s-1")));
    let reply = &drain(&hub, &client)[0];
    assert_eq!(reply["type"], "snapshot");
    assert_eq!(reply["id"], "s-1");
    assert_eq!(reply["data"]["channels"]["state"]["last_seq"], 4);
}

/// FR-NET-011: the hub keeps the bounded text of a `state` message as it
/// is, so the `welcome` snapshot and the `snapshot` reply are bounded.
#[test]
fn fr_net_011_welcome_and_snapshot_reply_are_bounded() {
    let hub = hub(HubConfig::default());
    let episode = |id: u64| {
        json!({"id": id, "t_start_us": 0, "t_end_us": 1, "kind": "non_shot", "shot_ids": [],
            "valid_samples": 1, "end_reason": "target_lost", "preview": false})
    };
    let sound = |id: u64| {
        json!({"id": id, "t_us": 0, "source": "audio", "accepted": false, "reason": "level",
            "message": "level", "shot_id": null, "x_mm": null, "y_mm": null})
    };
    let mut snapshot: crate::session_actor::view::Snapshot = serde_json::from_value(json!({
        "session_id": "s1", "status": "running", "title": "", "target_id": "t",
        "input_mode": "camera", "elapsed_us": 0, "shots": [],
        "episodes": (0..25).map(episode).collect::<Vec<_>>(),
        "sound_events": (0..25).map(sound).collect::<Vec<_>>(),
    }))
    .expect("snapshot");
    let text = snapshot.wire_json();
    hub.ingest(
        ServerEvent {
            text: Some(text),
            frame: None,
            session_id: Some(json!("s1")),
            ..event("state", "state", 5, Value::Null)
        },
        Instant::now(),
    );
    let check = |session: &Value| {
        for list in ["episodes", "sound_events"] {
            assert_eq!(session[list].as_array().map(Vec::len), Some(20), "{list}");
            assert_eq!(session[list][0]["id"], 5, "{list}");
            assert_eq!(session[format!("{list}_offset")], 5, "{list}");
        }
        assert_eq!(session["session_id"], "s1");
    };
    let client = connect(&hub, &[ALL], true);
    let welcome = &drain(&hub, &client)[0];
    check(&welcome["data"]["snapshot"]["session"]);
    check(&welcome["data"]["snapshot"]["messages"][0]["data"]);
    hub.push_snapshot(&client, Some(json!("s-1")));
    let reply = &drain(&hub, &client)[0];
    check(&reply["data"]["snapshot"]["session"]);
}

#[test]
fn fr_net_002_fallback_session_is_used_before_any_state_message() {
    let hub = hub(HubConfig::default());
    assert!(!hub.has_session_state());
    let client = hub.connect(
        Connect {
            client_id: "c".into(),
            client_name: String::new(),
            want: vec![ALL.into()],
            spike_delay: true,
            resume: None,
            fallback_session: Some(json!({"status": "idle", "elapsed_us": 7})),
            paired: None,
            role: crate::access::Role::Owner,
        },
        |_, snapshot| json!({"type": "welcome", "data": {"snapshot": snapshot}}).to_string(),
    );
    let welcome = &drain(&hub, &client)[0];
    assert_eq!(welcome["data"]["snapshot"]["session"]["status"], "idle");
    assert_eq!(welcome["data"]["snapshot"]["messages"][0]["type"], "state");
    assert_eq!(welcome["data"]["snapshot"]["messages"][0]["t_us"], 7);
}

fn provisional(t_us: i64, x_mm: f64, producer_seq: u64) -> ServerEvent {
    ServerEvent {
        seq: producer_seq,
        ..event(
            "aim",
            AIM,
            t_us,
            json!({"x_mm": x_mm, "y_mm": 0.0, "provisional": true}),
        )
    }
}

#[test]
fn fr_det_009_spike_delay_holds_one_frame_and_retracts_spikes() {
    let hub = hub(HubConfig::default());
    let delayed = connect(&hub, &[ALL], true);
    let provisional_client = connect(&hub, &[ALL], false);
    drain(&hub, &delayed);
    drain(&hub, &provisional_client);
    let now = Instant::now();
    hub.ingest(provisional(10_000, 1.0, 41), now);
    // Held for the spike-delay client, sent at once to the other.
    assert!(drain(&hub, &delayed).is_empty());
    assert_eq!(seqs(&drain(&hub, &provisional_client), "aim"), [1]);
    hub.ingest(provisional(20_000, 30.0, 42), now);
    assert_eq!(seqs(&drain(&hub, &delayed), "aim"), [1]);
    // Sample 2 is reclassified as a spike one frame later.
    hub.ingest(event("aim.retract", "aim", 20_000, json!({"seq": 42})), now);
    hub.ingest(provisional(30_000, 1.2, 43), now);
    let delayed_seen = drain(&hub, &delayed);
    assert_eq!(seqs(&delayed_seen, "aim"), [2]);
    assert!(delayed_seen[0]["data"]["x_mm"].is_null());
    assert_eq!(
        delayed_seen[0]["data"]["flags"],
        u64::from(flags_spike_rejected())
    );
    assert!(of_type(&delayed_seen, "aim.retract").is_empty());

    let provisional_seen = drain(&hub, &provisional_client);
    let kinds: Vec<&str> = provisional_seen
        .iter()
        .map(|m| m["type"].as_str().expect("type"))
        .collect();
    assert_eq!(kinds, ["aim", "aim.retract", "aim"]);
    assert_eq!(provisional_seen[0]["data"]["x_mm"], 30.0);
    assert_eq!(
        provisional_seen[1]["data"],
        json!({"seq": 2, "t_us": 20_000})
    );
    assert_eq!(provisional_seen[1]["seq"], 1);
    // The last sample is released after the hold time without a next frame.
    hub.tick(now + Duration::from_millis(150));
    assert_eq!(seqs(&drain(&hub, &delayed), "aim"), [3]);
    hub.ingest(event("aim.retract", "aim", 0, json!({"seq": 7})), now);
    assert_eq!(hub.diagnostics()["retract_unmatched"], 1);
}

/// FR-DET-009 "The last sample before a loss waits one frame": the
/// confirmation releases the held sample, and no client gets a message
/// about it.
#[test]
fn fr_det_009_a_confirmed_last_sample_is_released_without_a_next_aim_message() {
    let hub = hub(HubConfig::default());
    let delayed = connect(&hub, &[ALL], true);
    let early = connect(&hub, &[ALL], false);
    drain(&hub, &delayed);
    drain(&hub, &early);
    let now = Instant::now();
    hub.ingest(provisional(10_000, 1.0, 41), now);
    assert!(drain(&hub, &delayed).is_empty());
    assert_eq!(seqs(&drain(&hub, &early), "aim"), [1]);
    hub.ingest(event("aim.confirm", AIM, 20_000, json!({"seq": 41})), now);
    let seen = drain(&hub, &delayed);
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seqs(&seen, "aim"), [1]);
    assert!(drain(&hub, &early).is_empty());
    // The confirmation takes no sequence number, so there is no gap (A6).
    hub.ingest(aim(30_000, 2.0), now);
    assert_eq!(seqs(&drain(&hub, &delayed), "aim"), [2]);
}

/// FR-DET-009 (docs/17 §3.3): a client without `spike_delay` sees the
/// provisional mark (flag bit `PROVISIONAL`, JSON `provisional: true`).
/// A `spike_delay` client gets the classified sample without it.
#[test]
fn fr_det_009_only_clients_without_spike_delay_see_the_provisional_mark() {
    use oosst_core::vision::flags::{PROVISIONAL, VALID};
    let hub = hub(HubConfig::default());
    let delayed = connect(&hub, &[ALL], true);
    let early = connect(&hub, &[ALL], false);
    drain(&hub, &delayed);
    drain(&hub, &early);
    let now = Instant::now();
    hub.ingest(provisional(10_000, 1.0, 41), now);
    hub.ingest(aim(20_000, 2.0), now);
    let early_seen = of_type(&drain(&hub, &early), "aim")
        .into_iter()
        .map(|m| (m["data"]["flags"].clone(), m["data"]["provisional"].clone()))
        .collect::<Vec<_>>();
    assert_eq!(
        early_seen,
        [
            (json!(VALID | PROVISIONAL), json!(true)),
            (json!(VALID), Value::Null)
        ]
    );
    let delayed_seen = drain(&hub, &delayed);
    assert_eq!(seqs(&delayed_seen, "aim"), [1, 2]);
    assert!(delayed_seen
        .iter()
        .all(|m| m["data"]["flags"] == json!(VALID) && m["data"]["provisional"].is_null()));
}

fn flags_spike_rejected() -> u16 {
    oosst_core::vision::flags::SPIKE | oosst_core::vision::flags::REJECTED
}

#[test]
fn fr_net_005_session_offset_is_the_minimum_recent_arrival_delay() {
    let hub = hub(HubConfig::default());
    assert_eq!(hub.session_offset_us(), None);
    let start = hub.0.started;
    hub.ingest(
        aim(1_000_000, 0.0),
        start + Duration::from_micros(1_500_000),
    );
    hub.ingest(
        aim(1_010_000, 0.0),
        start + Duration::from_micros(1_502_000),
    );
    assert_eq!(hub.session_offset_us(), Some(492_000));
}

/// FR-MOD-004: a new session starts its clock at 0. The offsets of the old
/// session do not stay in the estimate, so the clients schedule the cues of
/// the new session at once with the new offset. This is true also when the
/// old session was shorter than 1 s.
#[test]
fn fr_mod_004_new_session_clock_replaces_the_old_offset() {
    let hub = hub(HubConfig::default());
    let start = hub.0.started;
    let at = |us: u64| start + Duration::from_micros(us);
    let state =
        |t_us: i64, session: &str| event("state", "state", t_us, json!({"session_id": session}));
    hub.ingest(state(0, "a"), at(4_300_000));
    hub.ingest(aim(200_000, 0.0), at(4_500_000));
    // The old session ended: its state keeps the frozen session time.
    hub.ingest(state(300_000, "a"), at(4_700_000));
    assert_eq!(hub.session_offset_us(), Some(4_300_000));
    // The new session starts at station 5 000 000 µs.
    hub.ingest(state(0, "b"), at(5_001_000));
    assert_eq!(hub.session_offset_us(), None);
    hub.ingest(aim(10_000, 0.0), at(5_012_000));
    assert_eq!(hub.session_offset_us(), Some(5_002_000));
    // A state of the same session keeps the estimate.
    hub.ingest(state(40_000, "b"), at(5_041_000));
    hub.ingest(aim(30_000, 0.0), at(5_042_000));
    assert_eq!(hub.session_offset_us(), Some(5_001_000));
}

#[test]
fn fr_set_001_hub_buffers_come_from_the_settings_schema() {
    let config = HubConfig::default();
    assert_eq!(config.aim_retention, std::time::Duration::from_secs(120));
    assert_eq!(config.aim_max_entries, 30_000);
    assert_eq!(config.client_queue_bytes, 4 << 20);
    let mut settings = oosst_core::settings::Settings::default();
    settings.network.aim_replay_buffer_s = 60;
    settings.network.client_queue_max_mb = 8;
    let config = HubConfig::from_settings(&settings);
    assert_eq!(config.aim_retention, std::time::Duration::from_secs(60));
    assert_eq!(config.aim_max_entries, 15_000);
    let hub = hub(config);
    assert_eq!(hub.client_queue_bytes(), 8 << 20);
    hub.set_client_queue_bytes(1 << 20);
    assert_eq!(hub.client_queue_bytes(), 1 << 20);
}

/// The batches of a range: (first_seq, episode byte, positions).
fn batches(mut bytes: &[u8]) -> Vec<(u64, u8, Vec<f32>)> {
    let mut found = Vec::new();
    while !bytes.is_empty() {
        let count = usize::from(u16::from_le_bytes([bytes[2], bytes[3]]));
        let length = crate::protocol::AIM_HEADER_BYTES + count * crate::protocol::AIM_RECORD_BYTES;
        let batch = crate::protocol::decode_aim_batch(&bytes[..length]).expect("batch");
        let positions = batch.records.iter().map(|record| record.x_mm).collect();
        found.push((batch.first_seq, batch.episode[15], positions));
        bytes = &bytes[length..];
    }
    found
}

/// FR-NET-008, docs/17 §4.6: a range of live samples. A batch has one
/// episode and consecutive numbers. The range stops at the newest sample.
#[test]
fn fr_net_008_live_range_gives_batches_of_consecutive_samples() {
    let hub = hub(HubConfig {
        aim_max_entries: 6,
        ..HubConfig::default()
    });
    let epoch = hub.epoch().to_owned();
    assert_eq!(hub.aim_range(&epoch, 1, 9), Ok(Vec::new()));
    let now = Instant::now();
    let sample = |x: f64, episode: &str| {
        let data = json!({"x_mm": x, "y_mm": 0.0, "episode_id":
            format!("00000000-0000-0000-0000-0000000000{episode}")});
        event("aim", AIM, x as i64, data)
    };
    for (x, episode) in [(1.0, "01"), (2.0, "01"), (3.0, "01"), (4.0, "02")] {
        hub.ingest(sample(x, episode), now);
    }
    // Number 5 of the channel is not a sample.
    hub.ingest(event("tracking_lost", AIM, 5, json!({})), now);
    for x in [6.0, 7.0, 8.0] {
        hub.ingest(sample(x, "02"), now);
    }
    let range = |from, to| hub.aim_range(&epoch, from, to).map(|bytes| batches(&bytes));
    assert_eq!(
        range(3, 99),
        Ok(vec![
            (3, 1, vec![3.0]),
            (4, 2, vec![4.0]),
            (6, 2, vec![6.0, 7.0, 8.0])
        ])
    );
    assert_eq!(range(6, 7), Ok(vec![(6, 2, vec![6.0, 7.0])]));
    assert_eq!(range(9, 12), Ok(Vec::new()));
    // Six entries stay in the buffer: 3 to 8.
    let buffer_from_seq = 3;
    assert_eq!(range(2, 4), Err(AimRangeGone::Expired { buffer_from_seq }));
    assert_eq!(hub.aim_range("other", 3, 4), Err(AimRangeGone::Epoch));
}

/// FR-NET-008, FR-DET-009: a sample that waits for its spike decision is
/// not in the range, and a spike has no position.
#[test]
fn fr_net_008_live_range_has_only_decided_samples() {
    let hub = hub(HubConfig::default());
    let epoch = hub.epoch().to_owned();
    let now = Instant::now();
    hub.ingest(aim(10, 1.0), now);
    let provisional = json!({"x_mm": 40.0, "y_mm": 0.0, "provisional": true});
    hub.ingest(event("aim", AIM, 20, provisional), now);
    let range = || batches(&hub.aim_range(&epoch, 1, 9).expect("range"));
    assert_eq!(range(), [(1, 0, vec![1.0])]);
    hub.ingest(
        event(
            "aim.retract",
            AIM_RETRACT,
            30,
            json!({"seq": 999, "t_us": 20}),
        ),
        now,
    );
    hub.ingest(aim(30, 2.0), now);
    let decided = range();
    assert_eq!(decided[0].2.len(), 3);
    assert!(decided[0].2[1].is_nan(), "{decided:?}");
}

/// The next run of the pump goes on with the receiver of the run that
/// stopped, so the events between the two runs reach the clients.
#[tokio::test]
async fn nfr_rel_021_the_live_stream_goes_on_after_a_defect() {
    let hub = hub(HubConfig::default());
    let client = connect(&hub, &[ALL], true);
    let (sender, receiver) = broadcast::channel(16);
    let receiver = Arc::new(tokio::sync::Mutex::new(receiver));
    let first = tokio::spawn(hub.clone().pump(Arc::clone(&receiver)));
    tokio::task::yield_now().await;
    // An abort ends the task in the same way as a panic.
    first.abort();
    assert!(first.await.is_err_and(|error| error.is_cancelled()));

    let shot = event("shot", "shot", 20, json!({"number": 1}));
    assert!(sender.send(shot).is_ok());
    // The second run ends when the producers end.
    drop(sender);
    hub.clone().pump(receiver).await;
    assert_eq!(seqs(&drain(&hub, &client), "shot"), [1]);
}
