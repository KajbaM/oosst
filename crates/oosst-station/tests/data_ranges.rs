//! FR-NET-008: the reads of a part of the data over a real station
//! (docs/17 §4.5, §4.6): live samples by sequence number, stored samples by
//! time, and the statistics of a session, a series and a phase.

mod common;

use common::{http, json_request, start};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use tokio_tungstenite::tungstenite::Message;

const RECORD: usize = 20;
const HEADER: usize = 28;

/// One record of docs/17 §3.5.1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    t_us: i64,
    x_mm: f32,
    y_mm: f32,
    flags: u16,
}

fn record(bytes: &[u8]) -> Sample {
    Sample {
        t_us: i64::from_le_bytes(bytes[..8].try_into().expect("t_us")),
        x_mm: f32::from_le_bytes(bytes[8..12].try_into().expect("x")),
        y_mm: f32::from_le_bytes(bytes[12..16].try_into().expect("y")),
        flags: u16::from_le_bytes(bytes[16..18].try_into().expect("flags")),
    }
}

/// The samples of a sequence of batches by sequence number.
fn batches(mut bytes: &[u8]) -> BTreeMap<u64, Sample> {
    let mut samples = BTreeMap::new();
    while !bytes.is_empty() {
        let count = usize::from(u16::from_le_bytes([bytes[2], bytes[3]]));
        let first = u64::from_le_bytes(bytes[4..12].try_into().expect("first_seq"));
        let (batch, rest) = bytes.split_at(HEADER + count * RECORD);
        for (index, sample) in batch[HEADER..].as_chunks::<RECORD>().0.iter().enumerate() {
            samples.insert(first + index as u64, record(sample));
        }
        bytes = rest;
    }
    samples
}

/// Follows the binary `aim` channel for `time`. Returns the epoch and the
/// received samples by sequence number.
async fn follow_aim(port: u16, time: Duration) -> (String, BTreeMap<u64, Sample>) {
    let (mut socket, _) =
        tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}/api/v1/ws"))
            .await
            .expect("websocket");
    let hello = json!({"type": "hello", "data": {"protocol": "oosst.v1", "client_id": "ranges",
        "client_name": "Ranges", "want": ["aim"], "spike_delay": true}});
    socket
        .send(Message::text(hello.to_string()))
        .await
        .expect("hello");
    let until = Instant::now() + time;
    let (mut epoch, mut samples) = (String::new(), BTreeMap::new());
    while let Ok(Some(Ok(message))) = tokio::time::timeout_at(until.into(), socket.next()).await {
        match message {
            Message::Text(text) => {
                let message: Value = serde_json::from_str(text.as_str()).expect("json");
                if message["type"] == "welcome" {
                    epoch = message["data"]["epoch"].as_str().expect("epoch").to_owned();
                }
            }
            Message::Binary(bytes) => samples.extend(batches(&bytes)),
            _ => {}
        }
    }
    (epoch, samples)
}

async fn action(port: u16, name: &str) {
    let path = "/api/v1/session/action";
    let (status, body) = json_request(port, "POST", path, Some(json!({ "name": name }))).await;
    assert_eq!(status, 200, "{name}: {body}");
}

async fn get(port: u16, path: &str) -> (u16, Value) {
    json_request(port, "GET", path, None).await
}

fn code(answer: &(u16, Value)) -> (u16, &str) {
    let code = answer.1["error"]["code"].as_str().unwrap_or_default();
    (answer.0, code)
}

#[tokio::test(flavor = "multi_thread")]
async fn fr_net_008_a_client_reads_ranges_of_samples_and_statistics_of_a_part() {
    let folder = std::env::temp_dir().join(format!("oosst-ranges-{}", uuid::Uuid::now_v7()));
    let station = start(&folder, &[]).await;
    let port = station.port;
    let spec = json!({"title": "Ranges", "input_mode": "simulator"});
    let (status, session) = json_request(port, "POST", "/api/v1/session", Some(spec)).await;
    assert_eq!(status, 200, "{session}");
    let id = session["session_id"].as_str().expect("id").to_owned();
    let (epoch, live) = follow_aim(port, Duration::from_secs(2)).await;
    assert!(live.len() > 50, "{} live samples", live.len());

    // The live range gives the samples that the WebSocket client got.
    let (first, last) = (
        *live.keys().next().expect("first"),
        *live.keys().next_back().expect("last"),
    );
    let range = |epoch: &str, from: u64, to: u64| {
        format!("/api/v1/live/aim?epoch={epoch}&from_seq={from}&to_seq={to}")
    };
    let (status, body) = http(port, "GET", &range(&epoch, first, last), None)
        .await
        .expect("live range");
    assert_eq!(status, 200);
    let answer = batches(&body);
    let text = |samples: &BTreeMap<u64, Sample>| format!("{samples:?}");
    assert_eq!(text(&answer), text(&live));
    let gone = get(port, &range("other", first, last)).await;
    assert_eq!(code(&gone), (410, "gone"));
    assert_eq!(gone.1["error"]["details"]["epoch"], epoch.as_str());
    for path in [range(&epoch, 0, 5), range(&epoch, 5, 4)] {
        assert_eq!(code(&get(port, &path).await), (400, "invalid_args"));
    }

    // At least two shots, then the stored samples and the statistics. The
    // station refuses `sim.shot` while the simulator does not aim.
    let until = Instant::now() + Duration::from_secs(40);
    loop {
        let (_, session) = get(port, "/api/v1/session").await;
        if session["shots"]
            .as_array()
            .is_some_and(|shots| shots.len() >= 2)
        {
            break;
        }
        assert!(Instant::now() < until, "{session}");
        let shot = json!({ "name": "sim.shot" });
        json_request(port, "POST", "/api/v1/session/action", Some(shot)).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    action(port, "session.end").await;
    let base = format!("/api/v1/sessions/{id}");
    let (status, all) = http(port, "GET", &format!("{base}/aim"), None)
        .await
        .expect("stored");
    assert_eq!(status, 200);
    let stored: Vec<Sample> = all
        .as_chunks::<RECORD>()
        .0
        .iter()
        .map(|r| record(r))
        .collect();
    assert_eq!(stored.len() * RECORD, all.len());
    assert!(stored.is_sorted_by_key(|sample| sample.t_us));
    let by_time: BTreeMap<i64, Sample> = live.values().map(|s| (s.t_us, *s)).collect();
    let both: Vec<(&Sample, &Sample)> = stored
        .iter()
        .filter(|sample| sample.flags & 1 != 0)
        .filter_map(|sample| Some((sample, by_time.get(&sample.t_us)?)))
        .collect();
    assert!(both.len() > 20, "{} samples in both", both.len());
    for (stored, live) in both {
        assert_eq!((stored.x_mm, stored.y_mm), (live.x_mm, live.y_mm));
    }
    let (from, to) = (stored[10].t_us, stored[20].t_us);
    let path = format!("{base}/aim?t_from_us={from}&t_to_us={to}");
    let (_, part) = http(port, "GET", &path, None).await.expect("part");
    let part: Vec<Sample> = part
        .as_chunks::<RECORD>()
        .0
        .iter()
        .map(|r| record(r))
        .collect();
    let expected: Vec<Sample> = stored
        .iter()
        .filter(|sample| (from..=to).contains(&sample.t_us))
        .copied()
        .collect();
    assert_eq!(format!("{part:?}"), format!("{expected:?}"));

    let (_, detail) = get(port, &format!("/api/v1/history/sessions/{id}")).await;
    let shots = detail["snapshot"]["shots"].as_array().expect("shots");
    let total: u64 = shots
        .iter()
        .filter_map(|s| s["score_tenths"].as_u64())
        .sum();
    let (status, session) = get(port, &format!("{base}/stats")).await;
    assert_eq!(status, 200, "{session}");
    assert_eq!(session["statistics"]["shots"], shots.len(), "{session}");
    assert_eq!(session["statistics"]["total_tenths"], total);
    let metrics = session["statistics"]["metrics"]
        .as_array()
        .expect("metrics");
    assert!(!metrics.is_empty(), "{session}");
    let (status, series) = get(port, &format!("{base}/stats?scope=series:1")).await;
    assert_eq!(status, 200, "{series}");
    assert_eq!(
        series["statistics"]["shots"],
        session["statistics"]["series"][0]["shots"]
    );
    let (_, phases) = get(port, &format!("{base}/phases")).await;
    let phase = phases[0]["id"].as_str().expect("phase");
    let (status, phase) = get(port, &format!("{base}/stats?scope=phase:{phase}")).await;
    assert_eq!(status, 200, "{phase}");
    assert_eq!(phase["statistics"]["total_tenths"], total, "{phase}");

    for path in [
        format!("{base}/stats?scope=series:99"),
        format!("{base}/stats?scope=phase:none"),
        "/api/v1/sessions/none/stats".to_owned(),
        "/api/v1/sessions/none/aim".to_owned(),
    ] {
        assert_eq!(code(&get(port, &path).await), (404, "not_found"), "{path}");
    }
    drop(station);
    let _ = std::fs::remove_dir_all(&folder);
}
