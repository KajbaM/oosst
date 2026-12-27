//! The what-if replay over REST (FR-SHOT-012, docs/09 §5.3, docs/17
//! §4.1). The session actor replays the recorded gate inputs with the
//! patched settings. The settings and the session do not change.

use super::*;
use crate::session_actor::AudioMeta;
use oosst_core::audio::{
    AimingContext, Candidate, Features, FireMode, RecordedGateInput, RejectReason, SessionGate,
};

const WHAT_IF: &str = "/api/v1/audio/what-if";

/// A recorded audio decision at `onset_us` with the gate result `gate`.
fn meta(id: u64, peak_db: f64, rise_ms: f64, gate: Option<RejectReason>) -> AudioMeta {
    let features = Features {
        peak_db,
        rise_ms,
        ..Features::default()
    };
    AudioMeta {
        candidate_id: id,
        onset_at: Instant::now(),
        av_offset_us: 0,
        features: json!(features),
        similarity: None,
        label: None,
        fire_mode: None,
        gate_input: Some(RecordedGateInput {
            fire_mode: FireMode::Dry,
            session: SessionGate::Accepting,
            candidate: Candidate {
                trigger_index: 0,
                onset_index: 0,
                peak_index: 0,
                noise_floor_db: Some(-70.0),
                threshold_db: -40.0,
                features,
            },
            onset_us: id as i64 * 1_000_000,
            rapid_fire: false,
            aiming: AimingContext::Aiming,
            motion: None,
        }),
        gate_reason: gate,
        aim: None,
    }
}

async fn reject(station: &Station, meta: AudioMeta, reason: &str) {
    station
        .commands
        .send(Command::AudioRejected {
            at: Instant::now(),
            meta,
            reason: reason.into(),
            message: reason.into(),
        })
        .await
        .expect("rejected");
}

pub(super) async fn send(station: &Station, method: &str, path: &str, body: &str) -> (u16, Value) {
    let port = station.addr.port();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\n\
         Connection: close\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect(station.addr).await.expect("tcp");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut response = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut response)).await;
    let response = String::from_utf8_lossy(&response).into_owned();
    let (head, body) = response.split_once("\r\n\r\n").unwrap_or((&response, ""));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    (status, serde_json::from_str(body).unwrap_or(Value::Null))
}

/// The `[decision, reason]` pairs of `side` (`old` or `new`) of each event.
fn decisions(body: &Value, side: &str) -> Vec<Value> {
    body["events"]
        .as_array()
        .expect("events")
        .iter()
        .map(|event| match &event[side] {
            Value::Null => Value::Null,
            value => json!([value["decision"], value["reason"]]),
        })
        .collect()
}

#[tokio::test]
async fn fr_shot_012_what_if_does_not_change_the_settings() {
    let camera = camera::CameraSettingsStore::with_audio_test_history(Instant::now());
    let station = station_with(HubConfig::default(), Some("camera"), Arc::new(camera)).await;
    // Three own shots that G2 rejected (rise), a quiet neighbour, and an
    // event that the session actor rejected after the gates passed.
    for id in 1..=3 {
        reject(
            &station,
            meta(id, -10.0, 4.0, Some(RejectReason::Rise)),
            "rise",
        )
        .await;
    }
    reject(
        &station,
        meta(4, -24.0, 0.5, Some(RejectReason::Level)),
        "level",
    )
    .await;
    reject(&station, meta(5, -10.0, 0.5, None), "not_aiming").await;
    let (_, before) = send(&station, "GET", "/api/v1/settings/app", "").await;
    let (_, state) = send(&station, "GET", "/api/v1/session", "").await;

    // A slower rise accepts the own shots. G5 then rejects the neighbour.
    let (status, body) = send(
        &station,
        "POST",
        WHAT_IF,
        &json!({"audio": {"max_rise_ms": 5.0}}).to_string(),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let rejected = |reason: &str| json!(["rejected", reason]);
    let accepted = json!(["accepted", null]);
    assert_eq!(
        decisions(&body, "old"),
        [
            rejected("rise"),
            rejected("rise"),
            rejected("rise"),
            rejected("level"),
            rejected("not_aiming"),
        ]
    );
    assert_eq!(
        decisions(&body, "new"),
        [
            accepted.clone(),
            accepted.clone(),
            accepted.clone(),
            rejected("relative_level"),
            Value::Null,
        ]
    );
    let events = body["events"].as_array().expect("events");
    let flags: Vec<_> = events.iter().map(|event| &event["reevaluated"]).collect();
    assert_eq!(flags, [true, true, true, true, false]);
    assert_eq!(events[3]["level_dbfs"], -24.0);
    assert_eq!(events[0]["new"]["gates"]["G2"], "pass");

    // A larger relative margin accepts the neighbour too.
    let patch = json!({"audio": {"max_rise_ms": 5.0, "rel_margin_db": 20.0}});
    let (status, body) = send(&station, "POST", WHAT_IF, &patch.to_string()).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(decisions(&body, "new")[3], accepted);

    // The settings validator refuses a value out of range.
    let bad = json!({"audio": {"rel_margin_db": 99.0}});
    let (status, body) = send(&station, "POST", WHAT_IF, &bad.to_string()).await;
    assert_eq!(status, 400, "{body}");
    assert!(
        body["errors"].to_string().contains("rel_margin_db"),
        "{body}"
    );

    // The settings and the recorded decisions did not change.
    let (_, after) = send(&station, "GET", "/api/v1/settings/app", "").await;
    assert_eq!(after, before);
    assert_eq!(after["settings"]["audio"]["rel_margin_db"], 12.0);
    let (_, now) = send(&station, "GET", "/api/v1/session", "").await;
    assert_eq!(now["sound_events"], state["sound_events"]);
    assert_eq!(now["rejections"], state["rejections"]);
}
