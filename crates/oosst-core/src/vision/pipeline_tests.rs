//! End-to-end vision pipeline: tracker + D1/D2/D3 cascade on realistic
//! synthetic frames (FR-DET-001/002/003/005, FR-TRK-001, docs/08 §10).

use super::d2::D2;
use super::d3::D3;
use super::fusion::FusedDetector;
use super::live_d1::LiveD1;
use super::synth::{render, SynthParams};
use super::{flags, Detector, LumaFrame, ScaleHints, Tracker, TrackerConfig};
use crate::settings::Settings;

fn cascade(settings: &Settings) -> FusedDetector {
    let detectors: Vec<Box<dyn Detector + Send>> = vec![
        Box::new(LiveD1::new(settings.d1.clone(), None)),
        Box::new(D2::from_settings(settings)),
        Box::new(D3::from_settings(settings)),
    ];
    FusedDetector::new(settings.detector.clone(), detectors)
}

/// A small disk (r = 22 px) swaying at up to ~2 px/frame across a 640×480
/// frame with blur, noise, an illumination gradient and a dark distractor;
/// the disk is hidden on two frames.
fn frame_params(k: u32) -> Option<SynthParams> {
    let t = f64::from(k) * 0.01;
    let u = 320.0 + 60.0 * libm::sin(t * 2.1) + 8.0 * libm::sin(t * 9.0);
    let v = 240.0 + 35.0 * libm::cos(t * 1.7);
    (!(40..42).contains(&k)).then(|| SynthParams {
        u,
        v,
        r: 22.0,
        paper: 185.0,
        black: 45.0,
        gradient: 40.0,
        blur_sigma: 1.5,
        noise_sigma: 5.0,
        extra_disks: vec![(80.0, 400.0, 9.0)],
        seed: u64::from(k),
        ..SynthParams::default()
    })
}

#[test]
fn fr_trk_001_cascade_tracks_small_disk_continuously() {
    let settings = Settings::default();
    let detector = cascade(&settings);
    let config = TrackerConfig::from_settings(
        &settings,
        10_000,
        ScaleHints {
            r_expected: Some(22.0),
            radius_locked: true,
            px_per_mm: Some(0.74),
        },
    )
    .unwrap();
    let mut tracker = Tracker::new(config);
    let mut truth = Vec::new();
    let mut out = Vec::new();
    for k in 0..120 {
        let params = frame_params(k);
        let image = render(&params.clone().unwrap_or(SynthParams {
            r: 0.0,
            ..frame_params(0).unwrap()
        }));
        truth.push(params.map(|p| (p.u, p.v)));
        let frame = LumaFrame::packed(640, 480, &image).unwrap();
        out.extend(
            tracker
                .process(&frame, i64::from(k) * 10_000, u64::from(k), &detector, None)
                .iter()
                .copied(),
        );
    }
    out.extend(tracker.flush().iter().copied());
    assert_eq!(out.len(), 120);
    let mut errors = Vec::new();
    for (sample, truth) in out.iter().map(|t| t.sample).zip(&truth) {
        match truth {
            Some((u, v)) => {
                assert!(
                    sample.is_valid(),
                    "frame {}: lost lock, flags {:#06x}",
                    sample.seq,
                    sample.flags
                );
                errors.push(libm::hypot(
                    f64::from(sample.u_px) - u,
                    f64::from(sample.v_px) - v,
                ));
            }
            None => assert!(
                sample.flags & flags::VALID == 0,
                "hidden frame reported valid"
            ),
        }
    }
    let rms = libm::sqrt(errors.iter().map(|e| e * e).sum::<f64>() / errors.len() as f64);
    let max = errors.iter().copied().fold(0.0, f64::max);
    assert!(rms < 0.1 && max < 0.3, "rms {rms:.3} px, max {max:.3} px");
    assert_eq!(tracker.counters().spikes, 0);
}
