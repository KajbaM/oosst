//! The sensor channels of the stream hub (FR-SEN-005, FR-SEN-040).

use super::*;

const HEART: &str = "sensor.hr.rr.v1";
const TRIGGER: &str = "sensor.trigger.force.v1";

fn frame(ch: &'static str, t_us: i64) -> ServerEvent {
    ServerEvent {
        kind: "sensor",
        ch,
        seq: 0,
        t_us,
        data: Value::Null,
        audience: Class::Public,
        text: None,
        frame: Some(vec![0; 32].into()),
        session_id: None,
    }
}

fn hub(client_queue_bytes: usize) -> Hub {
    let config = HubConfig {
        client_queue_bytes,
        ..HubConfig::default()
    };
    Hub::new(config, Arc::new(StationStats::new()))
}

fn connect(hub: &Hub, role: Role, resume: Option<u64>) -> (ClientHandle, Value) {
    let mut table = Value::Null;
    let resume = resume.map(|from| {
        let from = [HEART, TRIGGER].map(|ch| (ch.to_owned(), from));
        (Some(hub.epoch().to_owned()), BTreeMap::from(from))
    });
    let request = Connect {
        client_id: "test".into(),
        client_name: "Test".into(),
        want: vec![ALL.to_owned(), HEART.to_owned()],
        spike_delay: true,
        resume,
        fallback_session: None,
        paired: None,
        role,
    };
    let client = hub.connect(request, |channels, _| {
        table = channels;
        "{}".to_owned()
    });
    (client, table)
}

/// The sequence numbers of the frames of `ch`, and the `gap` ranges.
fn drain(hub: &Hub, client: &ClientHandle, ch: &str) -> (Vec<u64>, Vec<(u64, u64)>) {
    let (mut seqs, mut gaps) = (Vec::new(), Vec::new());
    for item in hub.drain(client).0 {
        match item {
            Outgoing::Entry(entry) if entry.ch == ch => {
                let Body::Frame(bytes) = &entry.body else {
                    panic!("not a frame");
                };
                let seq = u64::from_le_bytes(bytes[4..12].try_into().expect("seq"));
                assert_eq!(seq, entry.seq);
                seqs.push(seq);
            }
            Outgoing::Control(text) if text.contains(ch) => {
                let message: Value = serde_json::from_str(text.as_str()).expect("JSON");
                assert_eq!(message["type"], "gap", "{message}");
                let seq = |key: &str| message["data"][key].as_u64().expect("seq");
                gaps.push((seq("from_seq"), seq("to_seq")));
            }
            _ => {}
        }
    }
    (seqs, gaps)
}

/// FR-SEN-005 "Two clients": a client that does not read loses its own
/// oldest frames with an explicit gap. The other client gets each frame.
#[test]
fn fr_sen_005_a_slow_client_gets_a_gap_and_disturbs_nobody() {
    let hub = hub(3_200);
    let (fast, _) = connect(&hub, Role::Viewer, None);
    let (slow, _) = connect(&hub, Role::Viewer, None);
    let mut seen = Vec::new();
    for k in 0..150 {
        hub.ingest(frame(TRIGGER, k * 33_000), Instant::now());
        let (seqs, gaps) = drain(&hub, &fast, TRIGGER);
        assert!(gaps.is_empty());
        seen.extend(seqs);
    }
    assert_eq!(seen, (1..=150).collect::<Vec<_>>());
    let (seqs, gaps) = drain(&hub, &slow, TRIGGER);
    let first = seqs[0];
    assert!(first > 1);
    assert_eq!(seqs, (first..=150).collect::<Vec<_>>());
    assert_eq!(gaps, [(1, first - 1)]);
}

/// FR-SEN-040: a physiological channel does not exist for a coach or a
/// viewer: no frame, no `withheld`, no gap, no table entry and no counter.
#[test]
fn fr_sen_040_a_physiological_channel_exists_only_for_the_owner() {
    let hub = hub(3_200);
    for k in 0..5 {
        hub.ingest(frame(HEART, k), Instant::now());
        hub.ingest(frame(TRIGGER, k), Instant::now());
    }
    let (owner, table) = connect(&hub, Role::Owner, Some(1));
    assert_eq!(table[HEART]["last_seq"], 5);
    assert_eq!(drain(&hub, &owner, HEART).0, [1, 2, 3, 4, 5]);
    // `lagged` takes one number of each channel.
    for (role, last_seq) in [(Role::Coach, 5), (Role::Viewer, 6)] {
        let (client, table) = connect(&hub, role, Some(1));
        assert_eq!(table[HEART], Value::Null);
        assert_eq!(table[TRIGGER]["last_seq"], last_seq);
        hub.ingest(frame(HEART, 9), Instant::now());
        hub.lagged(3);
        let mut text = String::new();
        let mut frames = 0;
        for item in hub.drain(&client).0 {
            match item {
                Outgoing::Entry(entry) => {
                    assert_eq!(entry.ch, TRIGGER);
                    frames += 1;
                }
                Outgoing::Control(control) => text.push_str(control.as_str()),
            }
        }
        assert!(frames >= 5);
        assert!(text.contains(TRIGGER) && !text.contains(HEART), "{text}");
        hub.push_snapshot(&client, None);
        assert_eq!(drain(&hub, &client, HEART).0, [0_u64; 0]);
    }
    let diagnostics = hub.diagnostics();
    assert!(!diagnostics["channels"].to_string().contains("sensor.hr"));
    assert_eq!(diagnostics["ingested"], 5);
    // The table of the codes (FR-SEN-005 "Channel table").
    let codes = crate::protocol::binary_codes(Role::Viewer);
    assert_eq!(codes["sensor.imu.v1"], 18);
    assert_eq!(codes[HEART], Value::Null);
    assert_eq!(crate::protocol::binary_codes(Role::Owner)[HEART], 0x11);
}
