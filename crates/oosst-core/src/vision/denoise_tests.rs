//! Tests of the noise filter (FR-DET-016).

use super::super::accuracy_tests::cascade;
use super::super::synth::{self, SynthParams};
use super::super::types::{Detector, Hints};
use super::*;
use crate::settings::{Settings, ThresholdMode};

/// A disc in dim light. The noise has the grain of a camera that smooths
/// its image: each value is the sum of its 3×3 neighbours.
fn dim(seed: u64, r: f64, (paper, black): (f64, f64), sigma: f64) -> (f64, f64, Vec<u8>) {
    const N: usize = 380;
    let mut rng = synth::rng(seed);
    let u = synth::uniform(&mut rng, 185.0, 195.0);
    let v = synth::uniform(&mut rng, 185.0, 195.0);
    let white: Vec<f64> = (0..N * N)
        .map(|_| synth::standard_normal(&mut rng))
        .collect();
    let clean = synth::render(&SynthParams {
        width: N as u32,
        height: N as u32,
        u,
        v,
        r,
        paper,
        black,
        noise_sigma: 0.0,
        ..SynthParams::default()
    });
    let image = clean
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let (x, y) = (i % N, i / N);
            let near: f64 = (0..9)
                .map(|k| white[(y + k / 3).min(N - 1) * N + (x + k % 3).min(N - 1)])
                .sum();
            (f64::from(p) + sigma * near / 3.0)
                .round()
                .clamp(0.0, 255.0) as u8
        })
        .collect();
    (u, v, image)
}

/// The accepted detections of 24 frames, and the RMS error of the centre.
fn track(filter: NoiseFilter, mode: ThresholdMode, light: (f64, f64), sigma: f64) -> (u32, f64) {
    let mut settings = Settings::default();
    settings.detector.noise_filter = filter;
    settings.d1.threshold_mode = mode;
    let detector = cascade(&settings);
    let (r, mut found, mut squares) = (85.0, 0, 0.0);
    for seed in 0..24 {
        let (u, v, image) = dim(seed, r, light, sigma);
        let frame = LumaFrame::packed(380, 380, &image).unwrap();
        let predicted = (u + 3.0, v - 3.0);
        let hints = Hints {
            r_expected: Some(r),
            radius_locked: true,
            predicted: Some(predicted),
            ..Hints::default()
        };
        let roi = Roi::around(predicted.0, predicted.1, 2.0 * r, 380, 380);
        if let Some(c) = detector.detect(&frame, &roi, &hints).first() {
            if c.confidence >= settings.gate.min_confidence {
                found += 1;
                squares += (c.u - u) * (c.u - u) + (c.v - v) * (c.v - v);
            }
        }
    }
    (found, libm::sqrt(squares / f64::from(found.max(1))))
}

#[test]
fn fr_det_016_the_kernels_keep_the_level_and_equal_the_definition() {
    let (w, h, stride) = (23u32, 17u32, 25u32);
    let data: Vec<u8> = (0..stride * h).map(|i| (i * 73 % 256) as u8).collect();
    let frame = LumaFrame::new(w, h, stride, &data).unwrap();
    let mut denoise = Denoise::default();
    let clamp = |i: i64, n: u32| i.clamp(0, i64::from(n) - 1) as u32;
    for (filter, kernel) in [
        (NoiseFilter::Light, LIGHT.as_slice()),
        (NoiseFilter::Strong, STRONG.as_slice()),
    ] {
        assert_eq!(kernel.iter().sum::<u16>(), 256);
        let reach = kernel.len() as i64 / 2;
        for roi in [
            frame.full_roi(),
            Roi {
                x0: 6,
                y0: 5,
                x1: 14,
                y1: 11,
            },
        ] {
            let out = denoise.apply(&frame, &roi, filter).unwrap();
            for y in roi.y0..roi.y1 {
                for x in roi.x0..roi.x1 {
                    // Each direction gives a rounded grey level.
                    let mean = |value: &dyn Fn(i64) -> u32| {
                        let weights = (0..).zip(kernel);
                        let sum: u32 = weights
                            .map(|(i, &weight)| u32::from(weight) * value(i - reach))
                            .sum();
                        (sum + 128) / 256
                    };
                    let expected = mean(&|j| {
                        let py = clamp(i64::from(y) + j, h);
                        mean(&|i| u32::from(frame.at(clamp(i64::from(x) + i, w), py)))
                    });
                    assert_eq!(u32::from(out.at(x, y)), expected, "{filter:?} ({x}, {y})");
                }
            }
        }
    }
    let white = vec![255u8; 100];
    let frame = LumaFrame::packed(10, 10, &white).unwrap();
    let out = denoise.apply(&frame, &frame.full_roi(), NoiseFilter::Strong);
    assert!(out.unwrap().data.iter().all(|&p| p == 255));
}

#[test]
fn fr_det_016_auto_filters_only_a_noisy_image() {
    let mut denoise = Denoise::default();
    let mut filtered = |sigma: f64, filter| {
        let (_, _, image) = dim(1, 85.0, (110.0, 30.0), sigma);
        let frame = LumaFrame::packed(380, 380, &image).unwrap();
        denoise
            .apply(&frame, &frame.full_roi(), filter)
            .map(|out| out.data.to_vec())
    };
    // The noise of a normal image (docs/08 §10: σ 4) changes nothing.
    assert_eq!(filtered(4.0, NoiseFilter::Auto), None);
    assert_eq!(filtered(25.0, NoiseFilter::Off), None);
    let light = filtered(11.0, NoiseFilter::Light);
    assert_eq!(filtered(11.0, NoiseFilter::Auto), light);
    let strong = filtered(25.0, NoiseFilter::Strong);
    assert_eq!(filtered(25.0, NoiseFilter::Auto), strong);
    assert_ne!(strong, filtered(25.0, NoiseFilter::Light));
}

/// The contrast of the disc decreases with the light, so the same noise
/// breaks its edge earlier.
#[test]
fn fr_det_020_auto_filters_less_noise_in_dim_light() {
    let mut denoise = Denoise::default();
    let mut filtered = |light: (f64, f64), filter| {
        let (_, _, image) = dim(1, 85.0, light, 6.0);
        let frame = LumaFrame::packed(380, 380, &image).unwrap();
        denoise
            .apply(&frame, &frame.full_roi(), filter)
            .map(|out| out.data.to_vec())
    };
    assert_eq!(filtered((110.0, 30.0), NoiseFilter::Auto), None);
    let dim = (35.0, 15.0);
    assert_eq!(
        filtered(dim, NoiseFilter::Auto),
        filtered(dim, NoiseFilter::Light)
    );
}

#[test]
fn fr_det_016_the_filter_finds_the_disc_in_dim_light_and_decreases_the_error() {
    for mode in [ThresholdMode::Otsu, ThresholdMode::Adaptive] {
        for (light, sigma, limit) in [((110.0, 30.0), 25.0, 0.3), ((70.0, 30.0), 15.0, 0.4)] {
            let (before, error_before) = track(NoiseFilter::Off, mode, light, sigma);
            let (after, error) = track(NoiseFilter::Auto, mode, light, sigma);
            let case = format!(
                "{mode:?} {light:?} σ {sigma}: {before} {error_before:.3} → {after} {error:.3}"
            );
            assert_eq!(after, 24, "{case}");
            assert!(error < limit, "{case}");
            assert!(before <= after, "{case}");
        }
    }
    // The adaptive threshold lost most frames of the darkest case.
    let (before, _) = track(
        NoiseFilter::Off,
        ThresholdMode::Adaptive,
        (70.0, 30.0),
        15.0,
    );
    assert!(before < 12, "{before}");
}

/// FR-DET-020: the noise level with fractions follows σ between two whole
/// grey levels. The rounding of the image adds 1/12 to σ².
#[test]
fn fr_det_020_the_fine_noise_level_has_fractions() {
    const N: usize = 256;
    for sigma in [2.0, 2.3, 2.6, 2.9, 3.2, 6.0] {
        let mut rng = synth::rng(5);
        let image: Vec<u8> = (0..N * N)
            .map(|_| (80.0 + sigma * synth::standard_normal(&mut rng)).round() as u8)
            .collect();
        let frame = LumaFrame::packed(N as u32, N as u32, &image).expect("frame");
        let level = fine_noise_level(&frame, &frame.full_roi());
        let expected = 0.95 * libm::sqrt(sigma * sigma + 1.0 / 12.0);
        assert!(
            (level - expected).abs() < 0.05 * expected,
            "{sigma}: {level} and {expected}"
        );
    }
    let flat = vec![80; N * N];
    let frame = LumaFrame::packed(N as u32, N as u32, &flat).expect("frame");
    assert!(fine_noise_level(&frame, &frame.full_roi()) <= 0.5);
}
