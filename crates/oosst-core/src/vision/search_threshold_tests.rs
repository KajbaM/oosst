//! The threshold of D1 in a search and after it (FR-DET-019).

use super::super::accuracy_tests::cascade;
use super::super::synth;
use super::super::tracker::{ScaleHints, Tracker, TrackerConfig};
use super::*;

const SIZE: (u32, u32) = (640, 360);
const PERIOD: i64 = 10_000;
const R: f64 = 28.0;

/// Grey levels of the paper, the black and the wall.
type Light = (f64, f64, f64);
/// Centre and radius, px.
type Disc = (f64, f64, f64);

/// Discs `(u, v, r)` on cards in front of a wall, with noise σ `sigma`.
fn image(seed: u64, light: Light, discs: &[Disc], sigma: f64) -> Vec<u8> {
    let mut rng = synth::rng(seed);
    let mut out = Vec::with_capacity((SIZE.0 * SIZE.1) as usize);
    for i in 0..SIZE.0 * SIZE.1 {
        let (x, y) = (f64::from(i % SIZE.0), f64::from(i / SIZE.0));
        let mut level = light.2;
        for &(u, v, r) in discs {
            let (du, dv) = (x - u, y - v);
            if du.abs().max(dv.abs()) < 2.86 * r {
                let inside = (r - libm::hypot(du, dv) + 0.5).clamp(0.0, 1.0);
                level = light.0 + (light.1 - light.0) * inside;
            }
        }
        level += sigma * synth::standard_normal(&mut rng);
        out.push(level.round().clamp(0.0, 255.0) as u8);
    }
    out
}

/// Writes down the start threshold of each area that the detector searches.
struct Recorder<'a>(&'a dyn Detector, RefCell<Vec<Option<u8>>>);

impl Detector for Recorder<'_> {
    fn method(&self) -> Method {
        self.0.method()
    }
    fn detect(&self, frame: &LumaFrame<'_>, roi: &Roi, hints: &Hints) -> Vec<Candidate> {
        self.1.borrow_mut().push(hints.threshold.level);
        self.0.detect(frame, roi, hints)
    }
}

/// The gun aims at a target in bright light, then at a bright wall without
/// a target, then at a target in dim light. The tracker must have the dim
/// target from the first frame, with the accuracy of track mode.
#[test]
fn fr_det_019_the_target_is_found_at_once_after_a_change_of_the_light() {
    let settings = Settings::default();
    let detector = cascade(&settings);
    let search = FrameSearch::from_settings(&settings);
    let config = TrackerConfig::from_settings(&settings, PERIOD, ScaleHints::default());
    let mut tracker = Tracker::new(config.expect("config"));
    let disc = (330.4, 170.7, R);
    let scenes: [(Light, &[Disc]); 3] = [
        ((235.0, 60.0, 150.0), &[disc]),
        ((235.0, 60.0, 240.0), &[]),
        ((58.0, 22.0, 40.0), &[disc]),
    ];
    for k in 0..90_i64 {
        let (light, discs) = scenes[(k / 30) as usize];
        let data = image(k as u64, light, discs, 3.0);
        let frame = LumaFrame::packed(SIZE.0, SIZE.1, &data).expect("frame");
        let held = tracker
            .process(
                &frame,
                k * PERIOD,
                k as u64,
                &detector,
                Some(&search.with(&detector)),
            )
            .held;
        if discs.is_empty() {
            assert!(held.is_none(), "frame {k}: {held:?}");
        } else {
            let held = held.unwrap_or_else(|| panic!("frame {k}: no target"));
            let error = libm::hypot(f64::from(held.u_px) - disc.0, f64::from(held.v_px) - disc.1);
            assert!(error < 0.3, "frame {k}: {error} px, {held:?}");
            // Track mode has the correct threshold and needs no search.
            let report = tracker.last_frame().expect("report");
            assert!(!report.reacquired, "frame {k}");
        }
    }
}

/// On a much brighter wall, the card and its disc are one dark object. The
/// disc is a second object with the same centre, and it has its threshold.
#[test]
fn fr_det_018_the_card_does_not_hide_its_disc_with_the_same_centre() {
    let settings = Settings::default();
    let detector = cascade(&settings);
    let search = FrameSearch::from_settings(&settings);
    let data = image(1, (58.0, 22.0, 200.0), &[(330.4, 170.7, R)], 2.0);
    let frame = LumaFrame::packed(SIZE.0, SIZE.1, &data).expect("frame");
    let recorder = Recorder(&detector, RefCell::default());
    let found = search
        .with(&recorder)
        .detect(&frame, &frame.full_roi(), &Hints::default());
    let best = found.first().expect("the disc");
    assert!((best.r - R).abs() < 0.5, "{found:?}");
    // The area of the disc starts with the threshold of the disc, and the
    // tracker gets it for the next frame.
    let middle = best.quality.middle;
    assert!(middle.is_some_and(|m| m.abs_diff(40) <= 4), "{middle:?}");
    assert_eq!(recorder.1.into_inner().last(), Some(&middle));
}

/// Three equal targets: `Find` measures one, `Survey` measures all.
#[test]
fn fr_det_019_find_stops_at_the_first_accepted_disc() {
    let settings = Settings::default();
    let detector = cascade(&settings);
    let search = FrameSearch::from_settings(&settings);
    let discs = [(110.0, 180.0, R), (320.0, 180.0, R), (530.0, 180.0, R)];
    let data = image(1, (180.0, 40.0, 100.0), &discs, 3.0);
    let frame = LumaFrame::packed(SIZE.0, SIZE.1, &data).expect("frame");
    let run = |purpose| {
        let recorder = Recorder(&detector, RefCell::default());
        let hints = Hints {
            purpose,
            r_expected: Some(R),
            radius_locked: true,
            ..Hints::default()
        };
        let found = search
            .with(&recorder)
            .detect(&frame, &frame.full_roi(), &hints);
        (found.len(), recorder.1.into_inner().len())
    };
    assert_eq!(run(Purpose::Find), (1, 1));
    assert_eq!(run(Purpose::Survey), (3, 3));
}

/// A threshold that only divides noise gives no possible disc, so the only
/// call of the detector is the one for the full frame.
#[test]
fn fr_det_019_noise_in_blank_paper_is_not_measured() {
    let settings = Settings::default();
    let detector = cascade(&settings);
    let search = FrameSearch::from_settings(&settings);
    for seed in 0..8 {
        let data = image(seed, (0.0, 0.0, 110.0), &[], 30.0);
        let frame = LumaFrame::packed(SIZE.0, SIZE.1, &data).expect("frame");
        let recorder = Recorder(&detector, RefCell::default());
        search
            .with(&recorder)
            .detect(&frame, &frame.full_roi(), &Hints::default());
        assert_eq!(recorder.1.into_inner(), [None], "seed {seed}");
    }
}
