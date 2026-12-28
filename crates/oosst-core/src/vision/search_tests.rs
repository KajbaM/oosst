//! Tests of the full-frame search in two steps (FR-DET-015).

use super::super::accuracy_tests::cascade;
use super::super::synth;
use super::*;
use std::cell::RefCell as Cell;

const SIZE: (u32, u32) = (1920, 1080);

/// A paper card with the disc in front of a darker wall with dark and
/// light objects, in dim light. The noise has the grain of a camera that
/// smooths its image: each value is the sum of its 3×3 neighbours.
fn room(seed: u64, disc: Option<(f64, f64, f64)>, sigma: f64) -> Vec<u8> {
    let (w, h) = (SIZE.0 as usize, SIZE.1 as usize);
    let mut rng = synth::rng(seed);
    let mut objects = synth::rng(7);
    let mut draw = |lo: f64, hi: f64| synth::uniform(&mut objects, lo, hi);
    let boxes: Vec<[f64; 5]> = (0..20)
        .map(|_| {
            let (x, y) = (draw(0.0, 1920.0), draw(0.0, 1080.0));
            [
                x,
                y,
                x + draw(30.0, 400.0),
                y + draw(30.0, 400.0),
                draw(40.0, 100.0),
            ]
        })
        .collect();
    let white: Vec<f64> = (0..w * h)
        .map(|_| synth::standard_normal(&mut rng))
        .collect();
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f64, y as f64);
            let mut level = 66.0;
            for b in &boxes {
                if fx > b[0] && fy > b[1] && fx < b[2] && fy < b[3] {
                    level = b[4];
                }
            }
            if let Some((u, v, r)) = disc {
                let card = 170.0 / 59.5 * r;
                if (fx - u).abs() < card && (fy - v).abs() < card {
                    let edge = r - libm::hypot(fx - u, fy - v);
                    level = 110.0 - 80.0 * (edge + 0.5).clamp(0.0, 1.0);
                }
            }
            let mut noise = 0.0;
            for dy in 0..3 {
                for dx in 0..3 {
                    noise += white[(y + dy).min(h - 1) * w + (x + dx).min(w - 1)];
                }
            }
            out.push((level + sigma * noise / 3.0).round().clamp(0.0, 255.0) as u8);
        }
    }
    out
}

/// A detector that writes down the areas that it searched.
struct Recorder<'a> {
    inner: &'a dyn Detector,
    areas: Cell<Vec<Roi>>,
}

impl Detector for Recorder<'_> {
    fn method(&self) -> Method {
        self.inner.method()
    }
    fn detect(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints) -> Vec<Candidate> {
        self.areas.borrow_mut().push(*roi);
        self.inner.detect(frame, roi, hints)
    }
}

fn locked(r: f64) -> Hints {
    Hints {
        r_expected: Some(r),
        radius_locked: true,
        ..Hints::default()
    }
}

#[test]
fn fr_det_015_reduction_keeps_the_disc_and_a_small_frame() {
    let search = FrameSearch::from_settings(&Settings::default());
    // (locked radius, frame width) → reduction.
    for (r, width, expected) in [
        (Some(85.0), 1920, 4),
        (Some(85.0), 1280, 2),
        (Some(85.0), 640, 1),
        (Some(12.0), 1920, 2),
        (Some(8.0), 1920, 1),
        (Some(400.0), 3840, 8),
        (None, 1920, 4),
        (None, 640, 1),
    ] {
        assert_eq!(search.reduction(r, width), expected, "{r:?} at {width}");
    }
}

#[test]
fn fr_det_015_a_reduced_pixel_is_the_mean_of_its_block() {
    let (w, h, stride) = (37u32, 21u32, 40u32);
    let data: Vec<u8> = (0..stride * h).map(|i| (i * 73 % 251) as u8).collect();
    let frame = LumaFrame::new(w, h, stride, &data).unwrap();
    let (mut sums, mut out) = (Vec::new(), Vec::new());
    for f in [2, 4, 8] {
        reduce(&frame, f, &mut sums, &mut out);
        assert_eq!(out.len() as u32, (w / f) * (h / f));
        for (i, &value) in out.iter().enumerate() {
            let (x, y) = (i as u32 % (w / f), i as u32 / (w / f));
            let sum: u32 = (0..f * f)
                .map(|k| u32::from(frame.at(x * f + k % f, y * f + k / f)))
                .sum();
            assert_eq!(u32::from(value), sum / (f * f), "f {f} at ({x}, {y})");
        }
    }
}

#[test]
fn fr_det_015_a_small_frame_uses_the_detector_directly() {
    let settings = Settings::default();
    let detector = cascade(&settings);
    let search = FrameSearch::from_settings(&settings);
    let params = synth::SynthParams::default();
    let data = synth::render(&params);
    let frame = LumaFrame::packed(params.width, params.height, &data).unwrap();
    let roi = frame.full_roi();
    for hints in [Hints::default(), locked(50.0)] {
        assert_eq!(
            search.with(&detector).detect(&frame, &roi, &hints),
            detector.detect(&frame, &roi, &hints)
        );
    }
}

#[test]
fn fr_det_015_finds_the_disc_in_a_dim_room_with_noise() {
    let settings = Settings::default();
    let detector = cascade(&settings);
    let search = FrameSearch::from_settings(&settings);
    let places = [
        (1200.3, 500.6, 85.0),
        (300.7, 760.2, 85.0),
        (960.0, 540.0, 40.0),
    ];
    for (seed, &(u, v, r)) in places.iter().enumerate() {
        let data = room(seed as u64, Some((u, v, r)), 15.0);
        let frame = LumaFrame::packed(SIZE.0, SIZE.1, &data).unwrap();
        for hints in [locked(r), Hints::default()] {
            let recorder = Recorder {
                inner: &detector,
                areas: Cell::default(),
            };
            let found = search
                .with(&recorder)
                .detect(&frame, &frame.full_roi(), &hints);
            let best = found.first().expect("disc");
            let error = libm::hypot(best.u - u, best.v - v);
            assert!(error < 0.6, "{hints:?}: {error} px");
            assert!(best.confidence >= 0.7, "{hints:?}: {best:?}");
            // The full-resolution work is limited: at most 4 small areas.
            let areas = recorder.areas.borrow();
            assert!(areas.len() <= CONFIRM_MAX, "{areas:?}");
            if hints.radius_locked {
                let side = 4.0 * 1.3 * r + 2.0;
                assert!(areas.iter().all(|a| f64::from(a.width()) <= side));
            }
        }
    }
}

#[test]
fn fr_det_015_a_disc_at_the_frame_edge_and_a_room_without_a_disc() {
    let settings = Settings::default();
    let detector = cascade(&settings);
    let search = FrameSearch::from_settings(&settings);
    // 30 % of the diameter is outside the frame.
    let (u, v, r) = (34.0, 500.0, 85.0);
    let data = room(1, Some((u, v, r)), 8.0);
    let frame = LumaFrame::packed(SIZE.0, SIZE.1, &data).unwrap();
    let found = search
        .with(&detector)
        .detect(&frame, &frame.full_roi(), &locked(r));
    let best = found.first().expect("disc");
    assert!(best.quality.border_touch);
    assert!(libm::hypot(best.u - u, best.v - v) < 1.0, "{best:?}");

    let data = room(2, None, 15.0);
    let frame = LumaFrame::packed(SIZE.0, SIZE.1, &data).unwrap();
    let found = search
        .with(&detector)
        .detect(&frame, &frame.full_roi(), &locked(r));
    let limit = settings.gate.min_confidence;
    assert!(found.iter().all(|c| c.confidence < limit), "{found:?}");
}
