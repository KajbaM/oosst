//! Large discs with an edge that is not sharp (FR-DET-021).

use super::accuracy_tests::cascade;
use super::reduced::Reduced;
use super::{synth, Candidate, Detector, Hints, LumaFrame, Purpose, Roi};
use crate::settings::Settings;

/// The image shows the same view with more or fewer pixels: all lengths
/// are parts of the disc radius `r` in px.
#[derive(Clone, Copy, Debug)]
struct Scene {
    r: f64,
    /// σ of the blur of the disc edge, part of `r`.
    blur: f64,
    paper: f64,
    black: f64,
    /// Height of the disc / its width.
    axis_ratio: f64,
}

const DIM: Scene = Scene {
    r: 170.0,
    blur: 0.05,
    paper: 60.0,
    black: 18.0,
    axis_ratio: 1.0,
};

impl Scene {
    /// Track mode, without a calibration: the accepted disc and its error
    /// as a part of `r`.
    fn track(&self, seed: u64) -> Option<(Candidate, f64)> {
        let (w, h) = ((7.0 * self.r) as u32, (6.0 * self.r) as u32);
        let mut rng = synth::rng(seed);
        let u = 3.5 * self.r + synth::uniform(&mut rng, -9.0, 9.0);
        let v = 3.0 * self.r + synth::uniform(&mut rng, -9.0, 9.0);
        let mut data = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                let distance = libm::hypot(f64::from(x) - u, (f64::from(y) - v) / self.axis_ratio);
                let edge = (self.r - distance) / (self.blur * self.r * core::f64::consts::SQRT_2);
                let dark = 0.5 * (1.0 + libm::erf(edge));
                let noise = 4.0 * synth::standard_normal(&mut rng);
                let level = self.paper + (self.black - self.paper) * dark + noise;
                data.push(level.round().clamp(0.0, 255.0) as u8);
            }
        }
        let frame = LumaFrame::packed(w, h, &data).expect("frame");
        let hints = Hints {
            predicted: Some((u, v)),
            purpose: Purpose::Follow,
            ..Hints::default()
        };
        let area = Roi::around(u, v, 2.0 * self.r, w, h);
        let settings = Settings::default();
        let found = cascade(&settings).detect(&frame, &area, &hints);
        let disc = found.first().copied()?;
        (disc.confidence >= settings.gate.min_confidence)
            .then(|| (disc, libm::hypot(disc.u - u, disc.v - v) / self.r))
    }
}

/// The edge of this view is found with a radius of 28 to 80 px. Before, no
/// frame with a radius of 120 px or more had a detection.
#[test]
fn fr_det_021_more_pixels_do_not_hide_a_soft_edge() {
    for r in [40.0, 80.0, 120.0, 170.0] {
        for seed in 0..4 {
            let scene = Scene { r, ..DIM };
            let (disc, error) = scene
                .track(seed)
                .unwrap_or_else(|| panic!("{scene:?} {seed}: no disc"));
            assert!(error < 0.01, "{scene:?} {seed}: error {error} r");
            let size = disc.r / r;
            assert!((size - 1.0).abs() < 0.03, "{scene:?} {seed}: size {size}");
        }
    }
}

/// In normal light an edge with this blur was also too flat.
#[test]
fn fr_det_021_a_camera_out_of_focus_finds_the_disc() {
    let scene = Scene {
        blur: 0.18,
        paper: 200.0,
        black: 40.0,
        ..DIM
    };
    for seed in 0..4 {
        let (_, error) = scene.track(seed).expect("a disc");
        assert!(error < 0.01, "{seed}: error {error} r");
    }
}

/// A room has more soft shadows than sharp black shapes.
#[test]
fn fr_det_021_a_soft_shadow_that_is_not_round_is_no_disc() {
    for axis_ratio in [0.7, 0.8, 0.88] {
        for seed in 0..4 {
            let scene = Scene { axis_ratio, ..DIM };
            assert!(scene.track(seed).is_none(), "{scene:?} {seed}");
        }
    }
}

#[test]
fn fr_det_021_the_smaller_image_keeps_the_positions() {
    let (w, h) = (230u32, 170u32);
    // The grey level is the position, so the mean of a block is the level
    // at its centre.
    let data: Vec<u8> = (0..w * h).map(|i| (i % w) as u8).collect();
    let frame = LumaFrame::packed(w, h, &data).expect("frame");
    let roi = Roi {
        x0: 10,
        y0: 7,
        x1: 200,
        y1: 160,
    };
    assert!(Reduced::new(&frame, &roi, 55.9).is_none());
    let small = Reduced::new(&frame, &roi, 85.0).expect("factor 3");
    let area = small.roi;
    // Only complete blocks of the area.
    assert_eq!((area.x0, area.y0, area.x1, area.y1), (4, 3, 66, 53));
    let hints = small.hints(&Hints {
        predicted: Some((100.0, 70.0)),
        r_expected: Some(85.0),
        ..Hints::default()
    });
    let (u, v) = hints.predicted.expect("position");
    assert_eq!((u, v), (33.0, 23.0));
    assert_eq!(hints.r_expected, Some(85.0 / 3.0));
    let pixels = small.frame().expect("frame");
    assert_eq!(pixels.data[(23 * pixels.width + 33) as usize], 100);
}
