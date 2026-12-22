//! Selectable fusion configurations and their work counters (FR-DET-005,
//! FR-SET-004; docs/08 §5). Real D1/D2/D3 on synthetic frames plus small
//! fakes.

use super::*;
use crate::settings::Settings;
use crate::vision::d2::D2;
use crate::vision::d3::D3;
use crate::vision::live_d1::LiveD1;
use crate::vision::synth::SynthParams;
use crate::vision::testutil::Image;
use crate::vision::types::Quality;

/// A detector that always reports the same candidates.
struct Fixed {
    method: Method,
    candidates: Vec<Candidate>,
}

impl Detector for Fixed {
    fn method(&self) -> Method {
        self.method
    }
    fn detect(&self, _: &LumaFrame<'_>, _: &Roi, _: &Hints) -> Vec<Candidate> {
        self.candidates.clone()
    }
}

fn fixed(method: Method, candidates: Vec<Candidate>) -> Box<dyn Detector + Send> {
    Box::new(Fixed { method, candidates })
}

fn candidate(method: Method, u: f64, v: f64, r: f64, confidence: f64) -> Candidate {
    Candidate {
        u,
        v,
        r,
        confidence,
        method,
        quality: Quality::default(),
    }
}

fn settings(fusion: Fusion) -> DetectorSettings {
    DetectorSettings {
        fusion,
        ..DetectorSettings::default()
    }
}

/// Real D1/D2/D3 as the station builds them.
fn real_set() -> Vec<Box<dyn Detector + Send>> {
    let settings = Settings::default();
    vec![
        Box::new(LiveD1::new(settings.d1.clone(), None)),
        Box::new(D2::from_settings(&settings)),
        Box::new(D3::from_settings(&settings)),
    ]
}

/// A test clock that advances 10 µs on every reading.
fn ticking_clock() -> Clock {
    let now = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    Box::new(move || now.fetch_add(10, std::sync::atomic::Ordering::Relaxed))
}

fn blank() -> Image {
    Image::render(&SynthParams {
        width: 32,
        height: 32,
        r: 0.0,
        ..SynthParams::default()
    })
}

fn ran(out: &FusionOutput) -> Vec<Method> {
    out.per_method.iter().map(|m| m.method).collect()
}

const ALL: [Method; 3] = [Method::D1, Method::D2, Method::D3];

#[test]
fn fr_det_005_old_documents_default_to_the_full_cascade() {
    let s: DetectorSettings = serde_json::from_value(serde_json::json!({
        "fusion": "cascade", "primary": "D1", "consensus_set": ["D1", "D2", "D3"]
    }))
    .unwrap();
    assert!(s.cascade_refine && s.cascade_fallback);
    assert_eq!(s, DetectorSettings::default());
}

#[test]
fn fr_det_005_cascade_refine_off_skips_d2_and_keeps_full_confidence() {
    let image = blank();
    let frame = image.frame();
    let d1 = candidate(Method::D1, 10.0, 11.0, 5.0, 0.9);
    let d2 = candidate(Method::D2, 10.2, 11.0, 5.0, 0.95);
    let mut s = settings(Fusion::Cascade);
    s.cascade_refine = false;
    let fused = FusedDetector::new(
        s,
        vec![fixed(Method::D1, vec![d1]), fixed(Method::D2, vec![d2])],
    );
    let out = fused.run(&frame, &frame.full_roi(), &Hints::default());
    assert_eq!(ran(&out), vec![Method::D1]);
    assert_eq!(out.methods, Method::D1.bit());
    let c = out.fused.unwrap();
    // Nothing failed, so the confidence is not cut.
    assert_eq!((c.u, c.confidence), (10.0, 0.9));
    let stats = fused.stats();
    assert_eq!((stats.d2.runs, stats.d2.unavailable), (0, 0));
}

#[test]
fn fr_det_005_cascade_fallback_off_never_runs_d3() {
    let image = blank();
    let frame = image.frame();
    let d3 = candidate(Method::D3, 12.0, 13.0, 5.0, 0.7);
    let mut s = settings(Fusion::Cascade);
    s.cascade_fallback = false;
    let fused = FusedDetector::new(
        s,
        vec![
            fixed(Method::D1, vec![]),
            fixed(Method::D3, vec![d3]),
            fixed(Method::D2, vec![d3]),
        ],
    );
    let out = fused.run(&frame, &frame.full_roi(), &Hints::default());
    assert_eq!(ran(&out), vec![Method::D1]);
    assert_eq!((out.fused, out.methods), (None, 0));
    assert_eq!(fused.stats().d3.runs, 0);
}

#[test]
fn fr_det_005_every_fusion_configuration_finds_a_synthetic_disk() {
    // docs/08 §10 base case (blur σ 1, noise σ 4), off-grid centre.
    let p = SynthParams {
        width: 320,
        height: 240,
        u: 151.37,
        v: 118.82,
        r: 40.0,
        seed: 77,
        ..SynthParams::default()
    };
    let image = Image::render(&p);
    let frame = image.frame();
    let ids = |list: &[DetectorId]| list.iter().copied().collect();
    let d1_d2 = Method::D1.bit() | Method::D2.bit();
    // (name, settings, methods run in order, expected bitmask or 0 to skip,
    // centre tolerance px)
    let cases: Vec<(&str, DetectorSettings, Vec<Method>, u8, f64)> = vec![
        (
            "single D1",
            settings(Fusion::Single),
            vec![Method::D1],
            Method::D1.bit(),
            0.15,
        ),
        (
            "single D3",
            DetectorSettings {
                primary: DetectorId::D3,
                ..settings(Fusion::Single)
            },
            vec![Method::D3],
            Method::D3.bit(),
            1.0,
        ),
        (
            "cascade",
            DetectorSettings::default(),
            vec![Method::D1, Method::D2],
            d1_d2,
            0.05,
        ),
        (
            "cascade without D2",
            DetectorSettings {
                cascade_refine: false,
                ..DetectorSettings::default()
            },
            vec![Method::D1],
            Method::D1.bit(),
            0.15,
        ),
        (
            "cascade without D3 fallback",
            DetectorSettings {
                cascade_fallback: false,
                ..DetectorSettings::default()
            },
            vec![Method::D1, Method::D2],
            d1_d2,
            0.05,
        ),
        (
            "consensus D1+D3",
            DetectorSettings {
                consensus_set: ids(&[DetectorId::D1, DetectorId::D3]),
                ..settings(Fusion::Consensus)
            },
            vec![Method::D1, Method::D3],
            0,
            0.5,
        ),
        (
            "consensus D1+D2+D3",
            settings(Fusion::Consensus),
            vec![Method::D1, Method::D3, Method::D2],
            0,
            0.1,
        ),
    ];
    for (name, s, expected_runs, expected_bits, tolerance) in cases {
        let fused = FusedDetector::new(s, real_set()).with_clock(ticking_clock());
        let out = fused.run(&frame, &frame.full_roi(), &Hints::default());
        assert_eq!(ran(&out), expected_runs, "{name}");
        if expected_bits != 0 {
            assert_eq!(out.methods, expected_bits, "{name}");
        }
        let c = out.fused.unwrap_or_else(|| panic!("{name}: no detection"));
        let error = libm::hypot(c.u - p.u, c.v - p.v);
        assert!(error <= tolerance, "{name}: error {error} px, {c:?}");
        // Only the methods that ran were timed and counted.
        let stats = fused.stats();
        assert_eq!((stats.calls, stats.fused), (1, 1), "{name}");
        for method in ALL {
            let m = stats.method(method);
            let did_run = expected_runs.contains(&method);
            assert_eq!(m.runs, u64::from(did_run), "{name} {method:?}");
            assert_eq!(m.busy_us, if did_run { 10 } else { 0 }, "{name} {method:?}");
            let used = u64::from(out.methods & method.bit() != 0);
            assert_eq!(m.used, used, "{name} {method:?}");
            assert_eq!(m.unavailable, 0, "{name} {method:?}");
        }
    }
}

#[test]
fn fr_det_005_fr_det_014_stats_count_runs_hits_and_time_and_reset() {
    let image = blank();
    let frame = image.frame();
    let d3 = candidate(Method::D3, 12.0, 13.0, 5.0, 0.7);
    let fused = FusedDetector::new(
        settings(Fusion::Cascade),
        vec![
            fixed(Method::D1, vec![]),
            fixed(Method::D3, vec![d3]),
            fixed(Method::D2, vec![]),
        ],
    )
    .with_clock(ticking_clock());
    for _ in 0..3 {
        fused.run(&frame, &frame.full_roi(), &Hints::default());
    }
    let stats = fused.stats();
    assert_eq!((stats.calls, stats.fused), (3, 3));
    // D1 ran but found nothing; D3 found and was used; D2 ran and failed.
    assert_eq!((stats.d1.runs, stats.d1.found, stats.d1.used), (3, 0, 0));
    assert_eq!((stats.d3.runs, stats.d3.found, stats.d3.used), (3, 3, 3));
    assert_eq!((stats.d2.runs, stats.d2.found, stats.d2.used), (3, 0, 0));
    // Each method spans one 10 µs tick between its two readings.
    assert_eq!((stats.d1.busy_us, stats.d1.mean_us()), (30, 10.0));
    assert!(stats.busy_us >= stats.d1.busy_us + stats.d2.busy_us + stats.d3.busy_us);
    // Detector::detect (the tracker's path) counts too.
    fused.detect(&frame, &frame.full_roi(), &Hints::default());
    assert_eq!(fused.stats().calls, 4);
    fused.reset_stats();
    assert_eq!(fused.stats(), FusionStats::default());
    fused.restore_stats(stats);
    assert_eq!(fused.stats(), stats);
    // Without a clock nothing is timed.
    let untimed = FusedDetector::new(settings(Fusion::Single), vec![fixed(Method::D1, vec![])]);
    untimed.run(&frame, &frame.full_roi(), &Hints::default());
    assert_eq!((untimed.stats().d1.runs, untimed.stats().busy_us), (1, 0));
}

#[test]
fn fr_det_005_unavailable_methods_are_counted_not_silent() {
    let image = blank();
    let frame = image.frame();
    let mut s = settings(Fusion::Single);
    // A set without a D3 detector makes the selected method unavailable.
    s.primary = DetectorId::D3;
    let fused = FusedDetector::new(s, vec![fixed(Method::D1, vec![])]);
    assert!(!fused.has(Method::D3) && fused.has(Method::D1));
    let out = fused.run(&frame, &frame.full_roi(), &Hints::default());
    assert_eq!((out.fused, out.per_method.len()), (None, 0));
    assert_eq!(fused.stats().d3.unavailable, 1);
    // A cascade without a D2 detector counts the missing refinement.
    let d1 = candidate(Method::D1, 10.0, 11.0, 5.0, 0.9);
    let no_d2 = FusedDetector::new(settings(Fusion::Cascade), vec![fixed(Method::D1, vec![d1])]);
    no_d2.run(&frame, &frame.full_roi(), &Hints::default());
    assert_eq!(no_d2.stats().d2.unavailable, 1);
}

/// A detector that finds its candidate only in its first calls.
struct FirstCalls {
    method: Method,
    candidate: Candidate,
    left: std::cell::Cell<u32>,
}

impl Detector for FirstCalls {
    fn method(&self) -> Method {
        self.method
    }
    fn detect(&self, _: &LumaFrame<'_>, _: &Roi, _: &Hints) -> Vec<Candidate> {
        let left = self.left.get();
        self.left.set(left.saturating_sub(1));
        (left > 0).then_some(self.candidate).into_iter().collect()
    }
}

/// FR-DET-014: each method keeps its newest result and tells how old it is.
#[test]
fn fr_det_014_the_newest_run_of_each_method_is_reported() {
    let image = blank();
    let frame = image.frame();
    let d1 = candidate(Method::D1, 10.0, 11.0, 5.0, 0.9);
    let d2 = candidate(Method::D2, 10.2, 11.1, 5.1, 0.95);
    let d3 = candidate(Method::D3, 12.0, 13.0, 5.0, 0.7);
    let fused = FusedDetector::new(
        settings(Fusion::Cascade),
        vec![
            Box::new(FirstCalls {
                method: Method::D1,
                candidate: d1,
                left: std::cell::Cell::new(2),
            }),
            fixed(Method::D2, vec![d2]),
            Box::new(FirstCalls {
                method: Method::D3,
                candidate: d3,
                left: std::cell::Cell::new(1),
            }),
        ],
    );
    let run = || {
        fused.run(&frame, &frame.full_roi(), &Hints::default());
        ALL.map(|method| {
            fused
                .last_run(method)
                .map(|last| (last.calls_ago, last.best))
        })
    };
    assert_eq!(ALL.map(|method| fused.last_run(method)), [None; 3]);
    // D1 finds the disc in two calls, so D3 does not run.
    let found = [Some((0, Some(d1))), Some((0, Some(d2))), None];
    assert_eq!([run(), run()], [found, found]);
    // D1 finds nothing: D3 gives the estimate, D2 refines it.
    assert_eq!(
        run(),
        [Some((0, None)), Some((0, Some(d2))), Some((0, Some(d3)))]
    );
    // D3 finds nothing: D2 does not run, and its result is one call old.
    assert_eq!(
        run(),
        [Some((0, None)), Some((1, Some(d2))), Some((0, None))]
    );
    fused.reset_stats();
    assert_eq!(ALL.map(|method| fused.last_run(method)), [None; 3]);
}
