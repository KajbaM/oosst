//! Detection in very dim light (FR-DET-020).

use super::accuracy_tests::cascade;
use super::search::FrameSearch;
use super::synth;
use super::{Candidate, Detector, Hints, LumaFrame, Purpose, Roi};
use crate::settings::Settings;

const SIZE: (usize, usize) = (640, 360);
const R: f64 = 28.0;

#[derive(Clone, Copy, Debug)]
struct Scene {
    /// Level of the paper. The black has 0.4 and the wall 0.75 of it.
    paper: f64,
    /// Noise σ before the image is rounded.
    sigma: f64,
    /// σ of the blur of the disc edge, px.
    blur: f64,
    /// The noise has the grain of a camera that smooths its image.
    grain: bool,
    target: bool,
}

/// One frame and the centre of the disc.
fn render(seed: u64, scene: &Scene) -> (Vec<u8>, (f64, f64)) {
    let (w, h) = SIZE;
    let mut rng = synth::rng(seed);
    let u = synth::uniform(&mut rng, 310.0, 330.0);
    let v = synth::uniform(&mut rng, 170.0, 190.0);
    let white: Vec<f64> = (0..w * h)
        .map(|_| synth::standard_normal(&mut rng))
        .collect();
    let mut out = Vec::with_capacity(w * h);
    for i in 0..w * h {
        let (x, y) = (i % w, i / w);
        let (du, dv) = (x as f64 - u, y as f64 - v);
        let mut level = 0.75 * scene.paper;
        if scene.target && du.abs().max(dv.abs()) < 2.86 * R {
            let edge = (R - libm::hypot(du, dv)) / (scene.blur * core::f64::consts::SQRT_2);
            level = scene.paper * (1.0 - 0.3 * (1.0 + libm::erf(edge)));
        }
        let noise = if scene.grain {
            let near = |k: usize| white[(y + k / 3).min(h - 1) * w + (x + k % 3).min(w - 1)];
            (0..9).map(near).sum::<f64>() / 3.0
        } else {
            white[i]
        };
        out.push((level + scene.sigma * noise).round().clamp(0.0, 255.0) as u8);
    }
    (out, (u, v))
}

/// The first result in track mode and of the full-frame search, without a
/// calibration.
fn detect(data: &[u8], near: (f64, f64)) -> [Option<Candidate>; 2] {
    let settings = Settings::default();
    let detector = cascade(&settings);
    let frame = LumaFrame::packed(SIZE.0 as u32, SIZE.1 as u32, data).expect("frame");
    let track = Hints {
        predicted: Some(near),
        ..Hints::default()
    };
    let area = Roi::around(near.0, near.1, 2.0 * R, frame.width, frame.height);
    let find = Hints {
        purpose: Purpose::Find,
        ..Hints::default()
    };
    [
        detector.detect(&frame, &area, &track),
        FrameSearch::from_settings(&settings)
            .with(&detector)
            .detect(&frame, &frame.full_roi(), &find),
    ]
    .map(|found| {
        let accepted = |c: &Candidate| c.confidence >= settings.gate.min_confidence;
        found.first().copied().filter(accepted)
    })
}

/// Paper level, noise σ, blur and grain. In each scene, fewer than half of
/// the frames had a detection before FR-DET-020.
#[test]
fn fr_det_020_finds_the_disc_in_very_dim_light() {
    let scenes = [
        (20.0, 2.0, 0.5, false),
        (20.0, 6.0, 1.5, false),
        (20.0, 3.0, 1.5, true),
        (28.0, 4.0, 1.5, false),
        (28.0, 5.0, 1.5, true),
        (28.0, 8.0, 0.5, false),
    ];
    for (paper, sigma, blur, grain) in scenes {
        let scene = Scene {
            paper,
            sigma,
            blur,
            grain,
            target: true,
        };
        for seed in 0..6 {
            let (data, (u, v)) = render(seed, &scene);
            for (mode, found) in ["track", "search"].iter().zip(detect(&data, (u, v))) {
                let disc = found.unwrap_or_else(|| panic!("{scene:?} {seed} {mode}: no disc"));
                let error = libm::hypot(disc.u - u, disc.v - v);
                assert!(error < 1.5, "{scene:?} {seed} {mode}: {error} px");
            }
        }
    }
}

/// The number of 40 frames in which the tracker does not see the disc.
fn missed(paper: f64, sigma: f64) -> usize {
    let scene = Scene {
        paper,
        sigma,
        blur: 0.5,
        grain: true,
        target: true,
    };
    let seen = |seed: &u64| {
        let (data, (u, v)) = render(*seed, &scene);
        let [track, _] = detect(&data, (u, v));
        track.is_some_and(|disc| libm::hypot(disc.u - u, disc.v - v) < 1.5)
    };
    (0..40).filter(|seed| !seen(seed)).count()
}

/// The noise of these scenes is near the limit of the rule for dim light.
///
/// | Rule | Paper 20, σ 4 | Paper 18, σ 4.5 |
/// |---|---|---|
/// | 3.5 noise levels with fractions | 0 | 9 |
/// | 4 noise levels with fractions | 0 | 27 |
/// | 3.5 whole noise levels | 0 | 18 |
/// | 4 whole noise levels | 7 | 40 |
#[test]
fn fr_det_020_the_disc_does_not_go_away_in_single_frames() {
    assert_eq!(missed(20.0, 4.0), 0);
    let missed = missed(18.0, 4.5);
    assert!(missed <= 12, "{missed} of 40 frames without the disc");
}

/// Noise also makes dark areas with a small contrast. They are no discs.
#[test]
fn fr_det_020_noise_on_a_dim_wall_is_no_disc() {
    for (paper, sigma) in [(20.0, 2.0), (33.0, 4.0), (33.0, 7.0), (66.0, 12.0)] {
        let scene = Scene {
            paper,
            sigma,
            blur: 0.5,
            grain: false,
            target: false,
        };
        for seed in 0..20 {
            let (data, near) = render(seed, &scene);
            let found = detect(&data, near);
            assert_eq!(found, [None, None], "{scene:?} {seed}");
        }
    }
}
