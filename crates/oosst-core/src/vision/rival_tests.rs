//! Tests of the change from a wrong disc to the target (FR-TRK-008).

use super::super::accuracy_tests::cascade;
use super::super::search::FrameSearch;
use super::super::synth;
use super::super::types::{Method, Quality};
use super::*;
use crate::settings::Settings;

const PERIOD: i64 = 10_000;
const SIZE: (u32, u32) = (640, 480);
/// The aim point without a calibration.
const AIM: (f64, f64) = (320.0, 240.0);
const R: f64 = 25.0;

/// The discs of the present image: (u, v, look).
struct Scene(Vec<(f64, f64, f64)>);

/// Gives the disc in the search area. The full-frame search gives all
/// discs, the best look first, and prefers the predicted place.
impl Detector for Scene {
    fn method(&self) -> Method {
        Method::D1
    }

    fn detect(&self, _: &LumaFrame<'_>, roi: &Roi, hints: &Hints) -> Vec<Candidate> {
        let inside = |u: f64, v: f64| {
            (f64::from(roi.x0)..f64::from(roi.x1)).contains(&u)
                && (f64::from(roi.y0)..f64::from(roi.y1)).contains(&v)
        };
        let mut found: Vec<Candidate> = self
            .0
            .iter()
            .filter(|(u, v, _)| inside(*u, *v))
            .map(|&(u, v, look)| Candidate {
                u,
                v,
                r: R,
                confidence: 1.0,
                method: Method::D1,
                quality: Quality {
                    look: Some(look),
                    ..Quality::default()
                },
            })
            .collect();
        let score = |c: &Candidate| {
            let near = hints
                .predicted
                .is_some_and(|(u, v)| libm::hypot(c.u - u, c.v - v) < 2.0 * R);
            c.quality.look.unwrap_or(0.0) + if near { 1.0 } else { 0.0 }
        };
        found.sort_by(|a, b| score(b).total_cmp(&score(a)));
        found
    }
}

struct Run {
    tracker: Tracker,
    k: i64,
    out: Vec<TrackedSample>,
}

impl Run {
    fn new() -> Self {
        let config =
            TrackerConfig::from_settings(&Settings::default(), PERIOD, ScaleHints::default());
        Self {
            tracker: Tracker::new(config.expect("config")),
            k: 0,
            out: Vec::new(),
        }
    }

    fn frame(&mut self, discs: &[(f64, f64, f64)]) {
        let data = vec![200; (SIZE.0 * SIZE.1) as usize];
        let frame = LumaFrame::packed(SIZE.0, SIZE.1, &data).expect("frame");
        let scene = Scene(discs.to_vec());
        let released =
            self.tracker
                .process(&frame, self.k * PERIOD, self.k as u64, &scene, Some(&scene));
        self.k += 1;
        self.out.extend(released.iter().copied());
    }

    fn last_valid(&self) -> &TrackedSample {
        let mut valid = self.out.iter().rev().filter(|s| s.sample.is_valid());
        valid.next().expect("a valid sample")
    }
}

/// The gun comes up: a lamp is in the image first. Then the target comes to
/// the aim point. The lamp stays in the image.
#[test]
fn fr_trk_008_the_target_replaces_a_lamp() {
    let mut run = Run::new();
    let lamp = (500.0, 100.0, 0.3);
    for _ in 0..50 {
        run.frame(&[lamp]);
    }
    assert!((f64::from(run.last_valid().sample.u_px) - lamp.0).abs() < 1.0);
    let from = run.k as u64;
    for _ in 0..100 {
        run.frame(&[lamp, (AIM.0 + 10.0, AIM.1, 0.6)]);
    }
    let after: Vec<&TrackedSample> = run.out.iter().filter(|s| s.sample.seq >= from).collect();
    let first = after
        .iter()
        .position(|s| s.sample.is_valid() && f64::from(s.sample.u_px) < 400.0)
        .expect("the tracker changes to the target");
    assert!(first <= 20, "after {first} frames");
    // The trace breaks, so no line goes from the lamp to the target.
    assert!(after[first].segment_start && !after[first].interpolated_join);
    assert!(after[first - 1].sample.flags & flags::REJ_JUMP != 0);
    // It stays on the target.
    assert!(after[first..]
        .iter()
        .all(|s| s.sample.is_valid() && f64::from(s.sample.u_px) < 400.0));
    let counters = run.tracker.counters();
    assert_eq!(counters.rival_changes, 1);
    assert!(counters.rival_searches >= 2);
}

/// An aim on the target or near it has no search, so a better looking
/// object cannot take the trace.
#[test]
fn fr_trk_008_an_aim_on_the_target_has_no_search() {
    let mut run = Run::new();
    for _ in 0..20 {
        run.frame(&[(AIM.0, AIM.1, 0.3)]);
    }
    for k in 0..300 {
        // The aim moves up to 2.9 radii away from the disc.
        let u = AIM.0 + 2.9 * R * libm::sin(f64::from(k) / 20.0);
        run.frame(&[(u, AIM.1, 0.3), (u + 150.0, AIM.1, 1.0)]);
    }
    let counters = run.tracker.counters();
    assert_eq!((counters.rival_searches, counters.rival_changes), (0, 0));
    assert!(run.out.iter().all(|s| s.sample.is_valid()));
}

/// The name, the other disc, and the frames that show it.
type Case = (&'static str, (f64, f64, f64), fn(i32) -> bool);

#[test]
fn fr_trk_008_a_weaker_a_farther_or_a_short_disc_changes_nothing() {
    let present = (100.0, 100.0, 0.5);
    let always = |_: i32| true;
    let short = |k: i32| k % 3 == 0;
    let cases: [Case; 3] = [
        ("weaker", (300.0, 240.0, 0.39), always),
        ("farther from the aim point", (600.0, 440.0, 1.0), always),
        // In one of two searches only.
        ("short", (300.0, 240.0, 1.0), short),
    ];
    for (name, other, visible) in cases {
        let mut run = Run::new();
        for _ in 0..20 {
            run.frame(&[present]);
        }
        for k in 0..200 {
            if visible(k) {
                run.frame(&[present, other]);
            } else {
                run.frame(&[present]);
            }
        }
        let counters = run.tracker.counters();
        assert_eq!(counters.rival_changes, 0, "{name}");
        assert!(counters.rival_searches >= 4, "{name}");
        assert!(run.out.iter().all(|s| s.sample.is_valid()), "{name}");
    }
}

/// Two targets with the same look, as in a range with lanes. The tracker
/// changes one time to the one that the shooter aims at.
#[test]
fn fr_trk_008_the_own_target_replaces_the_target_of_the_next_lane() {
    let mut run = Run::new();
    let (own, next) = (0.55, 0.6);
    for k in 0..300 {
        // The gun moves to the own target in 1 s.
        let shift = 260.0 * (1.0 - f64::from(k) / 100.0).max(0.0);
        run.frame(&[
            (AIM.0 + shift, AIM.1, own),
            (AIM.0 - 240.0 + shift, AIM.1, next),
        ]);
    }
    assert_eq!(run.tracker.counters().rival_changes, 1);
    assert!((f64::from(run.last_valid().sample.u_px) - AIM.0).abs() < 1.0);
}

/// The same with images, the default detectors and the full-frame search.
#[test]
fn fr_trk_008_the_target_replaces_a_dark_object_in_images() {
    let settings = Settings::default();
    let detector = cascade(&settings);
    let search = FrameSearch::from_settings(&settings);
    let config = TrackerConfig::from_settings(&settings, PERIOD, ScaleHints::default());
    let mut tracker = Tracker::new(config.expect("config"));
    let mut rng = synth::rng(11);
    let mut last = None;
    for k in 0..130_i64 {
        // The gun comes up: the image moves until frame 60.
        let dy = 300.0 * (1.0 - k as f64 / 60.0).max(0.0);
        let mut data = Vec::with_capacity((SIZE.0 * SIZE.1) as usize);
        for i in 0..SIZE.0 * SIZE.1 {
            let (x, y) = (f64::from(i % SIZE.0), f64::from(i / SIZE.0) + dy);
            let object = libm::hypot(x - 520.0, (y - 380.0) / 0.88) < 30.0;
            let (du, dv) = (x - AIM.0, y - AIM.1);
            let level = if object {
                40.0
            } else if libm::hypot(du, dv) < R {
                30.0
            } else if du.abs().max(dv.abs()) < 2.86 * R {
                120.0
            } else {
                100.0
            };
            data.push((level + 4.0 * synth::uniform(&mut rng, -1.732, 1.732)) as u8);
        }
        let frame = LumaFrame::packed(SIZE.0, SIZE.1, &data).expect("frame");
        let released = tracker.process(
            &frame,
            k * PERIOD,
            k as u64,
            &detector,
            Some(&search.with(&detector)),
        );
        if k == 20 {
            let held = released.held.expect("the object");
            assert!(held.u_px > 500.0, "{held:?}");
        }
        last = released.held;
    }
    let last = last.expect("the target");
    let error = libm::hypot(f64::from(last.u_px) - AIM.0, f64::from(last.v_px) - AIM.1);
    assert!(error < 1.0, "{last:?}");
    assert_eq!(tracker.counters().rival_changes, 1);
}
