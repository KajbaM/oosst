//! FR-DET-009 over real sockets: a scripted one-frame spike goes through
//! the camera path (core tracker, camera history, input-loop forwarding,
//! session actor, hub) to one client with `spike_delay` and one without
//! (docs/08 §6.2, docs/17 §3.3).

use super::*;
use oosst_core::vision::{
    flags, Candidate, Detector, Hints, LumaFrame, Method, Quality, Roi, ScaleHints, Tracker,
    TrackerConfig,
};
use std::cell::Cell;

const CAMERA: &str = "synthetic-audio-camera";
const TARGET: &str = "issf_10m_air_pistol";
/// The frame whose candidate lies 5 px off the path.
const SPIKE_FRAME: u64 = 6;
const FRAMES: u64 = 12;

/// One candidate per frame at `u`, whatever the ROI.
struct Scripted(Cell<f64>);

impl Detector for Scripted {
    fn method(&self) -> Method {
        Method::D1
    }

    fn detect(&self, _frame: &LumaFrame<'_>, _roi: &Roi, _hints: &Hints) -> Vec<Candidate> {
        vec![Candidate {
            u: self.0.get(),
            v: 48.0,
            r: 10.0,
            confidence: 0.9,
            method: Method::D1,
            quality: Quality::default(),
        }]
    }
}

async fn client(station: &Station, spike_delay: bool) -> Client {
    let hello = json!({"type": "hello", "data": {"protocol": PROTOCOL, "client_id": "spike",
        "client_name": "Spike test", "want": ["*"], "spike_delay": spike_delay,
        "aim_encoding": "json"}});
    Client::connect_hello(station, hello).await
}

fn messages<'a>(client: &'a Client, kind: &str) -> Vec<&'a Value> {
    client
        .others
        .iter()
        .filter(|message| message["type"] == kind)
        .collect()
}

fn flag_bits(message: &Value) -> u16 {
    message["data"]["flags"]
        .as_u64()
        .and_then(|bits| u16::try_from(bits).ok())
        .expect("flags")
}

#[tokio::test]
async fn fr_det_009_camera_spike_reaches_both_spike_delay_modes() {
    let camera = Arc::new(camera::CameraSettingsStore::with_test_frames(&[]));
    let station = station_with(HubConfig::default(), Some("camera"), Arc::clone(&camera)).await;
    let mut delayed = client(&station, true).await;
    let mut early = client(&station, false).await;
    let config =
        TrackerConfig::from_settings(&former_jump_settings(), 10_000, ScaleHints::default())
            .expect("tracker configuration");
    let mut tracker = Tracker::new(config);
    let detector = Scripted(Cell::new(0.0));
    let blank = vec![200; 96 * 96];
    let frame = LumaFrame::packed(96, 96, &blank).expect("frame");
    let started = Instant::now();
    let mut cursor = crate::inputs::CameraCursor::default();
    for k in 0..FRAMES {
        let spike = if k == SPIKE_FRAME { 5.0 } else { 0.0 };
        detector.0.set(40.0 + 0.5 * k as f64 + spike);
        let released = tracker.process(&frame, k as i64 * 10_000, k, &detector, None);
        camera.record_test_output(CAMERA, &released, started, (96, 96));
        crate::inputs::forward_camera_samples(
            &camera,
            &station.commands,
            CAMERA,
            TARGET,
            &mut cursor,
        )
        .await;
    }
    // The hub sends the last held sample after the 100 ms hold.
    tokio::join!(
        delayed.collect(Duration::from_millis(400)),
        early.collect(Duration::from_millis(400))
    );

    // Without spike_delay: every sample one frame early, marked
    // provisional, and one retraction for the spike.
    let early_aims = messages(&early, "aim");
    assert_eq!(early_aims.len() as u64, FRAMES, "{early_aims:?}");
    for aim in &early_aims {
        assert_eq!(aim["data"]["provisional"], true, "{aim}");
        assert_ne!(flag_bits(aim) & flags::PROVISIONAL, 0);
        assert!(aim["data"]["x_mm"].is_number(), "{aim}");
    }
    let spike_seq = early_aims[SPIKE_FRAME as usize]["seq"].clone();
    let spike_t_us = early_aims[SPIKE_FRAME as usize]["t_us"].clone();
    let retracts = messages(&early, "aim.retract");
    assert_eq!(retracts.len(), 1, "{retracts:?}");
    assert_eq!(
        retracts[0]["data"],
        json!({"seq": spike_seq, "t_us": spike_t_us})
    );

    // With spike_delay: the classified samples, the spike without a
    // position, continuous seqs and no retraction.
    let delayed_aims = messages(&delayed, "aim");
    let seqs: Vec<&Value> = delayed_aims.iter().map(|aim| &aim["seq"]).collect();
    let early_seqs: Vec<&Value> = early_aims.iter().map(|aim| &aim["seq"]).collect();
    assert_eq!(seqs, early_seqs);
    for (index, aim) in delayed_aims.iter().enumerate() {
        let bits = flag_bits(aim);
        assert!(aim["data"]["provisional"].is_null(), "{aim}");
        assert_eq!(bits & flags::PROVISIONAL, 0);
        if index as u64 == SPIKE_FRAME {
            assert!(aim["data"]["x_mm"].is_null() && aim["data"]["y_mm"].is_null());
            assert_eq!(
                bits & (flags::SPIKE | flags::REJECTED | flags::VALID),
                flags::SPIKE | flags::REJECTED
            );
        } else {
            assert!(aim["data"]["x_mm"].is_number(), "{aim}");
            assert_ne!(bits & flags::VALID, 0);
        }
    }
    assert!(messages(&delayed, "aim.retract").is_empty());
    assert!(delayed.gaps.is_empty() && early.gaps.is_empty());
}

/// The default settings with the former jump gate of 6 px for the 96 px
/// test frames (FR-DET-008: `gate.jump_pct` is in % of the frame width).
fn former_jump_settings() -> oosst_core::settings::Settings {
    let mut settings = oosst_core::settings::Settings::default();
    settings.gate.jump_pct = 6.0 * 100.0 / 96.0;
    settings
}
