//! Robust detection with the default settings (`robust-detection`,
//! FR-DET-005, docs/08 §10): each case that a real setup gives must have a
//! correct centre and a confidence far above `gate.min_confidence`. The
//! renderer draws an ellipse with a soft edge, so that a camera that is not
//! square to the target and an unsharp image are test cases.

use super::accuracy_tests::cascade;
use super::synth;
use super::tracker_io::FAINT_CONFIDENCE;
use super::types::{Candidate, Hints};
use super::{LumaFrame, ScaleHints, Tracker, TrackerConfig};
use crate::settings::Settings;

#[derive(Clone, Copy)]
struct Scene {
    size: (u32, u32),
    r: f64,
    /// Angle between the camera axis and the target normal, degrees.
    tilt_deg: f64,
    blur: f64,
    noise: f64,
    paper: f64,
    black: f64,
    /// Locked radius / real radius. `None`: no locked scale.
    lock: Option<f64>,
}

const BASE: Scene = Scene {
    size: (640, 480),
    r: 50.0,
    tilt_deg: 0.0,
    blur: 1.0,
    noise: 4.0,
    paper: 200.0,
    black: 25.0,
    lock: None,
};

impl Scene {
    fn centre(&self) -> (f64, f64) {
        (
            f64::from(self.size.0) / 2.0 + 0.3,
            f64::from(self.size.1) / 2.0 - 0.2,
        )
    }

    fn render(&self, seed: u64) -> Vec<u8> {
        let mut rng = synth::rng(seed);
        let (u, v) = self.centre();
        let squeeze = libm::cos(self.tilt_deg.to_radians());
        // The variance of a pixel area is 1/12.
        let sigma = libm::sqrt(self.blur * self.blur + 1.0 / 12.0);
        let mut out = Vec::with_capacity((self.size.0 * self.size.1) as usize);
        for y in 0..self.size.1 {
            for x in 0..self.size.0 {
                let distance = libm::hypot((f64::from(x) - u) / squeeze, f64::from(y) - v);
                let dark =
                    0.5 * libm::erfc((distance - self.r) / (sigma * core::f64::consts::SQRT_2));
                // A uniform value in ±√3 has the standard deviation 1.
                let noise = self.noise * synth::uniform(&mut rng, -1.732, 1.732);
                let level = self.paper + (self.black - self.paper) * dark + noise;
                out.push(level.clamp(0.0, 255.0) as u8);
            }
        }
        out
    }

    fn detect(&self) -> (Candidate, f64) {
        let image = self.render(7);
        let frame = LumaFrame::packed(self.size.0, self.size.1, &image).expect("frame");
        let hints = Hints {
            r_expected: self.lock.map(|factor| factor * self.r),
            radius_locked: self.lock.is_some(),
            ..Hints::default()
        };
        let c = cascade(&Settings::default())
            .run(&frame, &frame.full_roi(), &hints)
            .fused
            .expect("a detection");
        let (u, v) = self.centre();
        (c, libm::hypot(c.u - u, c.v - v))
    }

    fn check(&self, name: &str, min_confidence: f64, max_error_px: f64) {
        let (c, error) = self.detect();
        assert!(
            c.confidence >= min_confidence && error <= max_error_px,
            "{name}: confidence {:.2}, error {error:.2} px, r {:.1} px",
            c.confidence,
            c.r
        );
    }
}

/// The distance to the target changes, so the locked radius is not exact.
/// D2 measures the radius and does not force the locked one.
#[test]
fn fr_det_005_a_locked_radius_that_is_not_exact_keeps_the_confidence() {
    for r in [30.0, 50.0, 79.3, 169.5] {
        for lock in [0.84, 0.9, 0.95, 0.99, 1.0, 1.005, 1.01, 1.02, 1.05, 1.1] {
            let scene = Scene {
                r,
                lock: Some(lock),
                ..BASE
            };
            scene.check(&format!("r {r}, lock × {lock}"), 0.9, 0.05);
            assert!((scene.detect().0.r - r).abs() < 0.2, "r {r}, lock × {lock}");
        }
    }
}

/// A large disc is better, not worse: there is no upper size limit.
#[test]
fn nfr_acc_003_a_large_disc_has_the_same_accuracy() {
    for (size, r) in [
        ((640, 480), 169.5),
        ((640, 480), 210.0),
        ((1280, 720), 300.0),
        ((1920, 1080), 450.0),
    ] {
        for lock in [None, Some(1.0)] {
            let scene = Scene {
                size,
                r,
                lock,
                ..BASE
            };
            scene.check(&format!("{size:?}, r {r}, lock {lock:?}"), 0.95, 0.05);
        }
    }
}

/// A camera that is not square to the target sees an ellipse.
#[test]
fn fr_det_005_a_tilted_camera_keeps_the_centre() {
    for r in [30.0, 50.0, 150.0, 210.0] {
        for tilt_deg in [5.0, 10.0, 15.0, 20.0, 25.0, 30.0] {
            let scene = Scene {
                r,
                tilt_deg,
                ..BASE
            };
            scene.check(&format!("r {r}, tilt {tilt_deg}°"), 0.6, 0.05);
        }
    }
}

#[test]
fn fr_det_005_dark_unsharp_and_noisy_images_pass_the_gate() {
    for (paper, black) in [(120.0, 60.0), (90.0, 50.0), (70.0, 40.0), (50.0, 30.0)] {
        let scene = Scene {
            paper,
            black,
            noise: 3.0,
            ..BASE
        };
        scene.check(&format!("levels {paper} and {black}"), 0.8, 0.1);
    }
    for noise in [8.0, 12.0, 20.0] {
        Scene { noise, ..BASE }.check(&format!("noise {noise}"), 0.8, 0.05);
    }
    for r in [50.0, 150.0] {
        for (blur, max_error) in [(2.0, 0.1), (3.0, 0.15), (5.0, 0.4), (8.0, 0.4)] {
            Scene { r, blur, ..BASE }.check(&format!("r {r}, blur {blur}"), 0.7, max_error);
        }
    }
}

/// The case of the project owner on 2026-12-22: the locked radius was
/// 66.8 px and the real radius 79.3 px. Each frame must be valid.
#[test]
fn fr_det_005_the_tracker_accepts_each_frame_after_a_distance_change() {
    let settings = Settings::default();
    let detector = cascade(&settings);
    let config = TrackerConfig::from_settings(
        &settings,
        10_000,
        ScaleHints {
            r_expected: Some(66.8),
            radius_locked: true,
            px_per_mm: Some(2.247),
        },
    )
    .expect("configuration");
    let mut tracker = Tracker::new(config);
    let scene = Scene { r: 79.3, ..BASE };
    for k in 0..12_i64 {
        let image = scene.render(k as u64);
        let frame = LumaFrame::packed(640, 480, &image).expect("frame");
        tracker.process(&frame, k * 10_000, k as u64, &detector, None);
    }
    tracker.flush();
    let counters = tracker.counters();
    assert_eq!((counters.valid, counters.rejected), (12, 0), "{counters:?}");
}

/// FR-DET-014: `FAINT_CONFIDENCE` divides blank paper from a target with a
/// very low contrast.
#[test]
fn fr_det_014_blank_paper_is_faint_and_a_pale_target_is_not() {
    let detect = |size: (u32, u32), image: &[u8]| {
        let frame = LumaFrame::packed(size.0, size.1, image).expect("frame");
        cascade(&Settings::default())
            .run(&frame, &frame.full_roi(), &Hints::default())
            .fused
    };
    for size in [(640, 480), (1280, 960)] {
        for gradient in [0.0, 10.0, 40.0, 80.0] {
            for noise_sigma in [1.0, 6.0] {
                let image = synth::render(&synth::SynthParams {
                    width: size.0,
                    height: size.1,
                    r: 0.0,
                    u: -500.0,
                    v: -500.0,
                    gradient,
                    noise_sigma,
                    ..Default::default()
                });
                let confidence = detect(size, &image).map_or(0.0, |c| c.confidence);
                assert!(
                    confidence < 0.5 * FAINT_CONFIDENCE,
                    "{size:?}, gradient {gradient}, noise {noise_sigma}: {confidence:.3}"
                );
            }
        }
    }
    let pale = Scene {
        paper: 100.0,
        black: 90.0,
        noise: 2.0,
        ..BASE
    };
    let confidence = detect(pale.size, &pale.render(7)).map_or(0.0, |c| c.confidence);
    assert!(confidence > 1.5 * FAINT_CONFIDENCE, "{confidence:.3}");
}
