//! The docs/08 §10 accuracy table, row by row, for the default pipeline
//! (M2 acceptance, NFR-ACC-002; docs/19 §2.3). The detectors are the ones that the
//! station builds: the default cascade of `LiveD1`, `D2` and `D3` from
//! `Settings::default()`. The frames are 640×480 (docs/08 §9). Each row
//! uses seeded random sub-pixel centres. The detector unit tests
//! (`d1::tests`, `d2_tests`, `d3_tests`, `fusion_tests`) test each method
//! alone.

use super::d2::D2;
use super::d3::D3;
use super::fusion::FusedDetector;
use super::live_d1::LiveD1;
use super::synth::{self, Hole, RingLine, SynthParams};
use super::testutil::{self, ErrorStats, Image};
use super::types::{flags, Detector, Hints, Method};
use super::{ScaleHints, Tracker, TrackerConfig};
use crate::settings::{DetectorSettings, Fusion, Settings, ThresholdMode};

const TRIALS: u64 = 20;
const R: f64 = 50.0;

fn detectors(settings: &Settings) -> Vec<Box<dyn Detector + Send>> {
    vec![
        Box::new(LiveD1::new(settings.d1.clone(), None)),
        Box::new(D2::from_settings(settings)),
        Box::new(D3::from_settings(settings)),
    ]
}

/// The default cascade (D1 → D2, D3 when D1 finds nothing).
fn cascade(settings: &Settings) -> FusedDetector {
    FusedDetector::new(settings.detector.clone(), detectors(settings))
}

/// D1 alone (`detector.fusion = single`, primary D1).
fn d1_only(settings: &Settings) -> FusedDetector {
    let single = DetectorSettings {
        fusion: Fusion::Single,
        ..settings.detector.clone()
    };
    FusedDetector::new(single, detectors(settings))
}

/// The docs/08 §10 base case at a random sub-pixel centre in 640×480.
fn base(seed: u64) -> SynthParams {
    let mut rng = synth::rng(9_000 + seed);
    SynthParams {
        u: 320.0 + synth::uniform(&mut rng, -40.0, 40.0),
        v: 240.0 + synth::uniform(&mut rng, -30.0, 30.0),
        r: R,
        seed: 300 + seed,
        ..SynthParams::default()
    }
}

/// Runs a fresh detector on every trial (no state from earlier frames)
/// on the full frame and collects the centre errors.
fn run(
    make_detector: impl Fn() -> FusedDetector,
    hints: Hints,
    expected_methods: u8,
    make: impl Fn(u64) -> SynthParams,
    post: impl Fn(Image) -> Image,
) -> ErrorStats {
    let mut errors = Vec::new();
    for seed in 0..TRIALS {
        let params = make(seed);
        let image = post(Image::render(&params));
        let frame = image.frame();
        let detector = make_detector();
        let out = detector.run(&frame, &frame.full_roi(), &hints);
        let c = out
            .fused
            .unwrap_or_else(|| panic!("seed {seed}: no detection"));
        assert_eq!(out.methods, expected_methods, "seed {seed}: {c:?}");
        errors.push((c.u - params.u, c.v - params.v));
    }
    let s = testutil::stats(&errors);
    eprintln!("{s:?}");
    s
}

const CASCADE_BITS: u8 = Method::D1.bit() | Method::D2.bit();

#[test]
fn fr_det_005_accuracy_row_1_full_disk_cascade_0_03px_and_d1_only_0_08px_rms() {
    let settings = Settings::default();
    let s = run(
        || cascade(&settings),
        Hints::default(),
        CASCADE_BITS,
        base,
        |i| i,
    );
    assert!(s.rms <= 0.03, "cascade {s:?}");
    let s = run(
        || d1_only(&settings),
        Hints::default(),
        Method::D1.bit(),
        base,
        |i| i,
    );
    assert!(s.rms <= 0.08, "D1 only {s:?}");
}

#[test]
fn fr_det_005_accuracy_row_2_white_ring_lines_inside_the_disk_bias_at_most_0_05px() {
    // 2 px wide lines at the 10 m air-pistol ring radii inside the black.
    let lines = [0.19, 0.46, 0.73, 0.85].map(|f| RingLine {
        radius_px: f * R,
        width_px: 2.0,
    });
    let settings = Settings::default();
    let s = run(
        || cascade(&settings),
        Hints::default(),
        CASCADE_BITS,
        |seed| SynthParams {
            ring_lines: lines.to_vec(),
            ..base(seed)
        },
        |i| i,
    );
    assert!(s.bias <= 0.05, "{s:?}");
}

#[test]
fn fr_det_005_accuracy_row_3_disk_40pct_outside_the_frame_locked_radius_within_0_2px() {
    // A chord at 0.158R from the centre cuts off 40 % of the disk area; the
    // frame edge is at x = −½ (docs/10 §2).
    let settings = Settings::default();
    let hints = Hints {
        r_expected: Some(R),
        radius_locked: true,
        ..Hints::default()
    };
    let make = |seed: u64| {
        let mut p = base(seed);
        p.u = 0.158 * R - 0.5 + (p.u - 320.0) / 80.0;
        p
    };
    let mut errors = Vec::new();
    for seed in 0..TRIALS {
        let p = make(seed);
        let image = Image::render(&p);
        let frame = image.frame();
        let out = cascade(&settings).run(&frame, &frame.full_roi(), &hints);
        let c = out
            .fused
            .unwrap_or_else(|| panic!("seed {seed}: no detection"));
        // D2 with the locked radius gives the result (D1 or D3 starts it).
        assert_ne!(out.methods & Method::D2.bit(), 0, "seed {seed}: {c:?}");
        assert!(c.quality.border_touch);
        errors.push((c.u - p.u, c.v - p.v));
    }
    let s = testutil::stats(&errors);
    assert!(s.max <= 0.2, "{s:?}");
}

#[test]
fn fr_det_005_accuracy_row_4_mjpeg_quality_70_rms_at_most_0_1px() {
    let settings = Settings::default();
    let s = run(
        || cascade(&settings),
        Hints::default(),
        CASCADE_BITS,
        base,
        |i| i.jpeg_roundtrip(70),
    );
    assert!(s.rms <= 0.1, "{s:?}");
}

#[test]
fn fr_det_009_accuracy_row_5_one_frame_impostor_30px_away_never_appears_in_output() {
    // The tracker with the default cascade: the disk drifts 1 px/frame.
    // On frame 10 only an impostor disk 30 px away is visible.
    let settings = Settings::default();
    let detector = cascade(&settings);
    let config = TrackerConfig::from_settings(
        &settings,
        10_000,
        ScaleHints {
            r_expected: Some(R),
            radius_locked: true,
            px_per_mm: Some(1.7),
        },
    )
    .unwrap();
    let mut tracker = Tracker::new(config);
    let truth = |k: i64| 300.0 + k as f64;
    let mut out = Vec::new();
    for k in 0..20_i64 {
        let params = SynthParams {
            u: if k == 10 { truth(k) + 30.0 } else { truth(k) },
            v: 240.3,
            seed: 40 + k as u64,
            ..SynthParams::default()
        };
        let image = Image::render(&params);
        let frame = image.frame();
        out.extend(
            tracker
                .process(&frame, k * 10_000, k as u64, &detector, None)
                .iter()
                .copied(),
        );
    }
    out.extend(tracker.flush().iter().copied());
    assert_eq!(out.len(), 20);
    let impostor = out[10].sample;
    assert!(!impostor.is_valid());
    assert_ne!(impostor.flags & (flags::SPIKE | flags::REJECTED), 0);
    for (k, s) in out.iter().enumerate().filter(|(_, s)| s.sample.is_valid()) {
        let error = (f64::from(s.sample.u_px) - truth(k as i64)).abs();
        assert!(error < 0.1, "frame {k}: {:?}", s.sample);
    }
    assert_eq!(out.iter().filter(|s| s.sample.is_valid()).count(), 19);
}

#[test]
fn fr_det_005_accuracy_row_6_linear_gradient_40_levels_otsu_and_adaptive_bias_at_most_0_1px() {
    for mode in [ThresholdMode::Otsu, ThresholdMode::Adaptive] {
        let mut settings = Settings::default();
        settings.d1.threshold_mode = mode;
        // The adaptive mode needs the scale (Q-DET-4).
        let hints = Hints {
            r_expected: Some(R),
            ..Hints::default()
        };
        let s = run(
            || cascade(&settings),
            hints,
            CASCADE_BITS,
            |seed| SynthParams {
                gradient: 40.0,
                ..base(seed)
            },
            |i| i,
        );
        assert!(s.bias <= 0.1, "{mode:?}: {s:?}");
    }
}

#[test]
fn fr_det_005_accuracy_row_7_pellet_hole_inside_the_black_bias_at_most_0_05px() {
    // r = 0.04R holes, all on one side so that any bias adds up.
    let holes = [(0.8, 0.5), (0.5, 0.9), (0.88, 0.2)].map(|(d, a): (f64, f64)| Hole {
        du_px: d * R * libm::cos(a),
        dv_px: d * R * libm::sin(a),
        radius_px: 0.04 * R,
    });
    let settings = Settings::default();
    let s = run(
        || cascade(&settings),
        Hints::default(),
        CASCADE_BITS,
        |seed| SynthParams {
            holes: holes.to_vec(),
            ..base(seed)
        },
        |i| i,
    );
    assert!(s.bias <= 0.05, "{s:?}");
}

#[test]
fn nfr_acc_003_cascade_tracks_over_the_60_to_250_px_setup_range() {
    // NFR-ACC-003: the black-disk diameter at both ends of the setup range
    // (docs/06 §3), with the row-1 limit of 0.03 px RMS (docs/08 §10).
    let settings = Settings::default();
    for radius in [30.0, 125.0] {
        let s = run(
            || cascade(&settings),
            Hints::default(),
            CASCADE_BITS,
            |seed| SynthParams {
                r: radius,
                ..base(seed)
            },
            |i| i,
        );
        assert!(s.rms <= 0.03, "r = {radius} px: {s:?}");
    }
    assert!(crate::vision::quality::in_setup_range(60.0));
    assert!(crate::vision::quality::in_setup_range(250.0));
    assert!(!crate::vision::quality::in_setup_range(59.9));
    assert!(!crate::vision::quality::in_setup_range(250.1));
}
