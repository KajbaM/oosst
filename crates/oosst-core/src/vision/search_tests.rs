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
        (Some(85.0), 1280, 4),
        (Some(85.0), 640, 2),
        (Some(12.0), 640, 2),
        (Some(8.0), 640, 1),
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
fn fr_det_018_the_contrast_of_the_two_classes_of_a_threshold() {
    let mut histogram = [0u32; 256];
    histogram[30] = 10;
    histogram[40] = 10;
    histogram[100] = 300;
    histogram[104] = 100;
    assert!((class_contrast(&histogram, 70) - (101.0 - 35.0)).abs() < 1e-9);
    // Noise in blank paper.
    let noise: [u32; 256] = core::array::from_fn(|value| match value {
        98..=102 => 100,
        _ => 0,
    });
    assert!((class_contrast(&noise, 100) - 2.5).abs() < 1e-9);
}

/// The confirmation is a detector run in the area of the disc, so the result
/// is as good as that of the detector on the full frame.
#[test]
fn fr_det_015_a_small_frame_has_the_accuracy_of_the_detector() {
    let settings = Settings::default();
    let detector = cascade(&settings);
    let search = FrameSearch::from_settings(&settings);
    for (u, v) in [(320.3, 240.6), (101.2, 377.8), (560.7, 90.1)] {
        let params = synth::SynthParams {
            u,
            v,
            ..synth::SynthParams::default()
        };
        let data = synth::render(&params);
        let frame = LumaFrame::packed(params.width, params.height, &data).unwrap();
        for hints in [Hints::default(), locked(params.r)] {
            let found = search
                .with(&detector)
                .detect(&frame, &frame.full_roi(), &hints);
            let direct = detector.detect(&frame, &frame.full_roi(), &hints);
            let error = |c: &Candidate| libm::hypot(c.u - u, c.v - v);
            assert!(error(&found[0]) < 0.05, "{hints:?}: {found:?}");
            assert!(
                error(&found[0]) < error(&direct[0]) + 0.02,
                "{hints:?}: {found:?}, {direct:?}"
            );
            assert!((found[0].confidence - direct[0].confidence).abs() < 0.02);
        }
    }
}

/// D1 finds nothing in the small frame, so the full detector runs.
#[test]
fn fr_det_015_a_small_frame_without_a_find_uses_the_detector() {
    struct Fixed;
    impl Detector for Fixed {
        fn method(&self) -> Method {
            Method::D3
        }
        fn detect(&self, _: &LumaFrame<'_>, roi: &Roi, _: &Hints) -> Vec<Candidate> {
            vec![Candidate {
                u: f64::from(roi.width()),
                v: f64::from(roi.height()),
                r: 50.0,
                confidence: 1.0,
                method: Method::D3,
                quality: Default::default(),
            }]
        }
    }
    let search = FrameSearch::from_settings(&Settings::default());
    for ((w, h), expected) in [((640, 480), 1), ((1920, 1080), 0)] {
        let data = vec![120; (w * h) as usize];
        let frame = LumaFrame::packed(w, h, &data).unwrap();
        for hints in [Hints::default(), locked(85.0)] {
            let found = search
                .with(&Fixed)
                .detect(&frame, &frame.full_roi(), &hints);
            assert_eq!(found.len(), expected, "{w} px");
            assert!(found
                .iter()
                .all(|c| (c.u, c.v) == (f64::from(w), f64::from(h))));
        }
    }
}

/// A camera stream without a disc: the detector runs on each third full
/// frame. When it finds a disc, it runs on each frame until the next miss.
#[test]
fn fr_det_015_an_empty_camera_stream_needs_fewer_direct_searches() {
    /// Finds a disc in the frames that `finds` names, and counts its runs.
    struct Scripted {
        frame: core::cell::Cell<usize>,
        finds: core::ops::Range<usize>,
        runs: Cell<Vec<usize>>,
    }
    impl Detector for Scripted {
        fn method(&self) -> Method {
            Method::D3
        }
        fn detect(&self, _: &LumaFrame<'_>, _: &Roi, _: &Hints) -> Vec<Candidate> {
            let frame = self.frame.get();
            self.runs.borrow_mut().push(frame);
            let disc = Candidate {
                u: 320.0,
                v: 240.0,
                r: 50.0,
                confidence: 1.0,
                method: Method::D3,
                quality: Default::default(),
            };
            Vec::from_iter(self.finds.contains(&frame).then_some(disc))
        }
    }
    let settings = Settings::default();
    let data = vec![120; 640 * 480];
    let frame = LumaFrame::packed(640, 480, &data).unwrap();
    let search = FrameSearch::from_settings(&settings);
    let runs = |stream: bool, purpose: Purpose| {
        search.misses.set(0);
        let detector = Scripted {
            frame: core::cell::Cell::new(0),
            finds: 8..12,
            runs: Cell::default(),
        };
        let hints = Hints {
            purpose,
            ..locked(50.0)
        };
        let mut found = Vec::new();
        for k in 0..18 {
            detector.frame.set(k);
            let with = if stream {
                search.in_stream(&detector)
            } else {
                search.with(&detector)
            };
            if !with.detect(&frame, &frame.full_roi(), &hints).is_empty() {
                found.push(k);
            }
        }
        (detector.runs.into_inner(), found)
    };
    let stream = runs(true, Purpose::Find);
    // The disc comes in frame 8, and the search finds it in frame 9.
    assert_eq!(stream.0, [0, 3, 6, 9, 10, 11, 12, 15]);
    assert_eq!(stream.1, [9, 10, 11]);
    // Single images, and the survey for a wrong object, search each frame.
    let all: Vec<usize> = (0..18).collect();
    let images = runs(false, Purpose::Find);
    assert_eq!(images, (all.clone(), vec![8, 9, 10, 11]));
    let survey = runs(true, Purpose::Survey);
    assert_eq!(survey, (all, vec![8, 9, 10, 11]));
}

/// Four round objects that are 21.5 % too large have a better contrast than
/// the disc. Each of them is a possible disc, and the gate refuses it.
#[test]
fn fr_det_015_wrong_objects_in_a_camera_stream_take_turns() {
    const R: f64 = 50.0;
    let centres = [(90.0, 90.0), (540.0, 90.0), (90.0, 380.0), (540.0, 380.0)];
    let draw = |disc: Option<usize>| -> Vec<u8> {
        let object = |i: usize| match disc {
            Some(place) if place == i => (R, 70),
            _ => (1.215 * R, 20 + 5 * i as u8),
        };
        (0..640 * 480)
            .map(|i| {
                let (x, y) = (f64::from(i % 640), f64::from(i / 640));
                (0..4)
                    .find(|&i| libm::hypot(x - centres[i].0, y - centres[i].1) < object(i).0)
                    .map_or(150, |i| object(i).1)
            })
            .collect()
    };
    let settings = Settings::default();
    let detector = cascade(&settings);
    // The areas that one frame confirms, and the accepted disc.
    let run = |search: &FrameSearch, stream: bool, data: &[u8]| {
        let recorder = Recorder {
            inner: &detector,
            areas: Cell::default(),
        };
        let frame = LumaFrame::packed(640, 480, data).unwrap();
        let hints = locked(R);
        let with = if stream {
            search.in_stream(&recorder)
        } else {
            search.with(&recorder)
        };
        let found = with.detect(&frame, &frame.full_roi(), &hints);
        let disc = found
            .first()
            .copied()
            .filter(|c| search.passes_gate(c, &hints));
        (recorder.areas.into_inner(), disc)
    };
    let empty = draw(None);
    for (place, &(u, v)) in centres.iter().enumerate() {
        for quiet in 1..8 {
            let search = FrameSearch::from_settings(&settings);
            let mut seen: Vec<Roi> = Vec::new();
            for k in 0..quiet {
                let (areas, disc) = run(&search, true, &empty);
                assert_eq!((areas.len(), disc), (if k == 0 { 4 } else { 2 }, None));
                if k > 0 {
                    seen.extend(areas);
                }
            }
            if quiet >= 4 {
                // Three frames confirmed the best object and each other one.
                seen.sort_by_key(|roi| (roi.x0, roi.y0));
                seen.dedup();
                assert_eq!(seen.len(), 4);
            }
            // The disc is in the image now.
            let data = draw(Some(place));
            let late = (0..3).find(|_| {
                run(&search, true, &data)
                    .1
                    .is_some_and(|c| libm::hypot(c.u - u, c.v - v) < 1.0)
            });
            assert!(late.is_some(), "place {place} after {quiet} frames");
            // The search after the next loss confirms all of them again.
            assert_eq!(run(&search, true, &empty).0.len(), 4);
        }
    }
    // A single image has no turns.
    let search = FrameSearch::from_settings(&settings);
    for _ in 0..3 {
        assert_eq!(run(&search, false, &empty).0.len(), 4);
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

/// Default settings with manual radius limits, % of the image width.
fn manual(r_min_pct: f64, r_max_pct: f64) -> Settings {
    let mut settings = Settings::default();
    settings.d1.radius_limits = crate::settings::RadiusLimits::Manual;
    settings.d1.r_min_pct = r_min_pct;
    settings.d1.r_max_pct = r_max_pct;
    settings
}

/// The larger dark disc has the better contrast, but only the smaller one
/// is in the limits of the user. A calibration for the larger disc does
/// not change that.
#[test]
fn fr_det_017_the_search_finds_only_discs_in_the_manual_limits() {
    let mut data = room(3, Some((1300.0, 500.0, 60.0)), 6.0);
    let (u, v, r) = (400.0, 600.0, 150.0);
    for (i, pixel) in data.iter_mut().enumerate() {
        let (x, y) = ((i % 1920) as f64, (i / 1920) as f64);
        if (x - u).abs() < 300.0 && (y - v).abs() < 300.0 {
            *pixel = if libm::hypot(x - u, y - v) < r {
                15
            } else {
                200
            };
        }
    }
    let frame = LumaFrame::packed(SIZE.0, SIZE.1, &data).unwrap();
    let centres = |settings: &Settings, hints: &Hints| -> Vec<(f64, f64)> {
        let detector = cascade(settings);
        FrameSearch::from_settings(settings)
            .with(&detector)
            .detect(&frame, &frame.full_roi(), hints)
            .iter()
            .filter(|c| c.confidence >= settings.gate.min_confidence)
            .map(|c| (c.u, c.v))
            .collect()
    };
    let near = |found: &[(f64, f64)], u: f64, v: f64| {
        found.iter().any(|&(x, y)| libm::hypot(x - u, y - v) < 2.0)
    };
    // 2.6 % to 3.6 % of 1920 px: 50 px to 69 px.
    let limited = centres(&manual(2.6, 3.6), &Hints::default());
    assert!(near(&limited, 1300.0, 500.0), "{limited:?}");
    assert!(!near(&limited, u, v), "{limited:?}");
    let automatic = centres(&Settings::default(), &Hints::default());
    assert!(near(&automatic, u, v), "{automatic:?}");
}

#[test]
fn fr_det_017_manual_limits_replace_the_limits_of_the_locked_scale() {
    let settings = manual(2.0, 10.0);
    let d1 = D1::new(settings.d1.clone());
    assert_eq!(d1.radius_limits(Some(85.0), 1000), (20.0, 100.0));
    assert_eq!(d1.radius_limits(None, 1000), (20.0, 100.0));
    assert_eq!(d1.window_radius(None, 1000), Some(100.0));
    let automatic = D1::new(Settings::default().d1);
    assert_eq!(automatic.radius_limits(Some(40.0), 1000), (30.0, 50.0));
    assert_eq!(automatic.window_radius(None, 1000), None);
}

#[test]
fn fr_det_017_a_calibration_outside_the_limits_is_not_expected() {
    use super::super::ScaleHints;
    let scale = ScaleHints {
        r_expected: Some(85.0),
        radius_locked: true,
        px_per_mm: Some(1.4),
    };
    let inside = manual(4.0, 5.0);
    assert_eq!(scale.with_limits(&inside.d1, 1920), scale);
    let outside = manual(2.0, 3.0);
    assert_eq!(
        scale.with_limits(&outside.d1, 1920),
        ScaleHints {
            r_expected: None,
            radius_locked: false,
            px_per_mm: Some(1.4),
        }
    );
    assert_eq!(scale.with_limits(&Settings::default().d1, 100), scale);
}
