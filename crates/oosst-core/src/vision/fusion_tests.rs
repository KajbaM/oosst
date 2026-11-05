//! Fusion tests (FR-DET-005, FR-DET-006; docs/08 §5, docs/19 §2.3). They
//! use the real D2/D3 and small fakes; D1 is never required.

use super::*;
use crate::settings::{D2Settings, Settings};
use crate::vision::d2::D2;
use crate::vision::d3::D3;
use crate::vision::synth::{self, SynthParams};
use crate::vision::testutil::{self, Image};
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

/// A D2 stand-in that echoes its initial estimate shifted by +0.1 px in u.
struct EchoD2;

impl Detector for EchoD2 {
    fn method(&self) -> Method {
        Method::D2
    }
    fn detect(&self, _: &LumaFrame<'_>, _: &Roi, hints: &Hints) -> Vec<Candidate> {
        hints
            .initial
            .map(|c| Candidate {
                u: c.u + 0.1,
                method: Method::D2,
                confidence: 0.9,
                quality: Quality {
                    residual_px: Some(0.3),
                    inliers: Some(90),
                    ..Quality::default()
                },
                ..c
            })
            .into_iter()
            .collect()
    }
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

fn fixed(method: Method, candidates: Vec<Candidate>) -> Box<dyn Detector + Send> {
    Box::new(Fixed { method, candidates })
}

fn settings(fusion: Fusion) -> DetectorSettings {
    DetectorSettings {
        fusion,
        ..DetectorSettings::default()
    }
}

fn real_d2() -> Box<dyn Detector + Send> {
    Box::new(D2::new(D2Settings::default()))
}

fn real_d3() -> Box<dyn Detector + Send> {
    Box::new(D3::from_settings(&Settings::default()))
}

fn blank() -> Image {
    Image::render(&SynthParams {
        width: 32,
        height: 32,
        r: 0.0,
        ..SynthParams::default()
    })
}

#[test]
fn fr_det_005_cascade_d3_then_d2_reaches_0_03px_rms_without_d1() {
    // Cascade with D1 absent: D3 acquires, D2 refines (docs/08 §10 row 1).
    let fused = FusedDetector::new(settings(Fusion::Cascade), vec![real_d3(), real_d2()]);
    let mut errors = Vec::new();
    for seed in 0..20u64 {
        let mut rng = synth::rng(900 + seed);
        let p = SynthParams {
            width: 160,
            height: 160,
            u: 80.0 + synth::uniform(&mut rng, -3.0, 3.0),
            v: 80.0 + synth::uniform(&mut rng, -3.0, 3.0),
            seed: 40 + seed,
            ..SynthParams::default()
        };
        let image = Image::render(&p);
        let frame = image.frame();
        let out = fused.run(&frame, &frame.full_roi(), &Hints::default());
        assert_eq!(out.methods, Method::D3.bit() | Method::D2.bit());
        let c = out.fused.unwrap();
        assert_eq!(c.method, Method::D2);
        assert_eq!(c.quality.methods, out.methods);
        let methods: Vec<Method> = out.per_method.iter().map(|m| m.method).collect();
        assert_eq!(methods, vec![Method::D3, Method::D2]);
        errors.push((c.u - p.u, c.v - p.v));
    }
    let s = testutil::stats(&errors);
    eprintln!("cascade D3→D2: {s:?}");
    assert!(s.rms <= 0.03, "{s:?}");
}

#[test]
fn fr_det_005_cascade_prefers_d1_and_falls_back_to_d3() {
    let image = blank();
    let frame = image.frame();
    let roi = frame.full_roi();
    let d1 = candidate(Method::D1, 10.0, 11.0, 5.0, 0.9);
    let d3 = candidate(Method::D3, 12.0, 13.0, 5.0, 0.7);
    let with_d1 = FusedDetector::new(
        settings(Fusion::Cascade),
        vec![
            fixed(Method::D3, vec![d3]),
            Box::new(EchoD2),
            fixed(Method::D1, vec![d1]),
        ],
    );
    let out = with_d1.run(&frame, &roi, &Hints::default());
    assert_eq!(out.methods, Method::D1.bit() | Method::D2.bit());
    assert_eq!(out.fused.unwrap().u, 10.1);
    // D3 is not run when D1 succeeds.
    assert!(out.per_method.iter().all(|m| m.method != Method::D3));

    let d1_fails = FusedDetector::new(
        settings(Fusion::Cascade),
        vec![
            fixed(Method::D1, vec![]),
            fixed(Method::D3, vec![d3]),
            Box::new(EchoD2),
        ],
    );
    let out = d1_fails.run(&frame, &roi, &Hints::default());
    assert_eq!(out.methods, Method::D3.bit() | Method::D2.bit());
    assert_eq!(out.fused.unwrap().u, 12.1);
    assert_eq!(out.per_method.len(), 3);
}

#[test]
fn fr_det_005_cascade_outputs_the_initial_estimate_with_reduced_confidence_when_d2_fails() {
    let image = blank();
    let frame = image.frame();
    let d3 = candidate(Method::D3, 12.0, 13.0, 5.0, 0.8);
    let fused = FusedDetector::new(
        settings(Fusion::Cascade),
        vec![fixed(Method::D3, vec![d3]), fixed(Method::D2, vec![])],
    );
    let out = fused.run(&frame, &frame.full_roi(), &Hints::default());
    assert_eq!(out.methods, Method::D3.bit());
    let c = out.fused.unwrap();
    assert_eq!((c.u, c.v, c.method), (12.0, 13.0, Method::D3));
    assert!((c.confidence - 0.8 * CASCADE_FALLBACK_CONFIDENCE).abs() < 1e-12);
    // Real D2 on a blank frame is never valid either.
    let real = FusedDetector::new(
        settings(Fusion::Cascade),
        vec![fixed(Method::D3, vec![d3]), real_d2()],
    );
    let out = real.run(&frame, &frame.full_roi(), &Hints::default());
    assert_eq!(out.methods, Method::D3.bit());
    // Nothing at all: no output and an empty bitmask.
    let none = FusedDetector::new(
        settings(Fusion::Cascade),
        vec![fixed(Method::D1, vec![]), real_d3(), real_d2()],
    );
    let out = none.run(&frame, &frame.full_roi(), &Hints::default());
    assert_eq!((out.fused, out.methods), (None, 0));
}

#[test]
fn fr_det_005_consensus_discards_an_outlier_candidate() {
    let image = blank();
    let frame = image.frame();
    let r = 50.0;
    let d1 = candidate(Method::D1, 100.2, 100.0, r, 0.9);
    let d3 = candidate(Method::D3, 112.0, 100.0, r, 0.8); // 12 px away
    let d4 = candidate(Method::D4, 100.0, 100.4, r, 0.7);
    let mut s = settings(Fusion::Consensus);
    s.consensus_set = [
        DetectorId::D1,
        DetectorId::D2,
        DetectorId::D3,
        DetectorId::D4,
    ]
    .into();
    let fused = FusedDetector::new(
        s,
        vec![
            fixed(Method::D1, vec![d1]),
            Box::new(EchoD2),
            fixed(Method::D3, vec![d3]),
            fixed(Method::D4, vec![d4]),
        ],
    );
    let out = fused.run(&frame, &frame.full_roi(), &Hints::default());
    let c = out.fused.unwrap();
    assert_eq!(
        out.methods,
        Method::D1.bit() | Method::D2.bit() | Method::D4.bit()
    );
    // D2 refined the best non-D2 result (D1): u = 100.3.
    let d2 = out
        .per_method
        .iter()
        .find(|m| m.method == Method::D2)
        .unwrap();
    assert_eq!(d2.candidates[0].u, 100.2 + 0.1);
    // Inverse-variance weights from the docs/08 §5 table.
    let w1 = 1.0 / (0.25 / (2.0 * core::f64::consts::PI * r) + 0.01);
    let w2 = 1.0 / (0.3 * 0.3 / 90.0);
    let w4 = 1.0 / 0.25;
    let u = (w1 * 100.2 + w2 * 100.3 + w4 * 100.0) / (w1 + w2 + w4);
    let v = (w1 * 100.0 + w2 * 100.0 + w4 * 100.4) / (w1 + w2 + w4);
    assert!((c.u - u).abs() < 1e-9 && (c.v - v).abs() < 1e-9, "{c:?}");
    let conf = (w1 * 0.9 + w2 * 0.9 + w4 * 0.7) / (w1 + w2 + w4);
    assert!((c.confidence - conf).abs() < 1e-9);
    assert_eq!(c.method, Method::D2);
}

#[test]
fn fr_det_005_consensus_halves_confidence_when_fewer_than_two_agree() {
    let image = blank();
    let frame = image.frame();
    let d1 = candidate(Method::D1, 100.0, 100.0, 50.0, 0.9);
    let d3 = candidate(Method::D3, 120.0, 100.0, 50.0, 0.8);
    let mut s = settings(Fusion::Consensus);
    s.consensus_set = [DetectorId::D1, DetectorId::D3].into();
    let two_apart = FusedDetector::new(
        s.clone(),
        vec![fixed(Method::D1, vec![d1]), fixed(Method::D3, vec![d3])],
    );
    let out = two_apart.run(&frame, &frame.full_roi(), &Hints::default());
    // Neither is within τ of the midpoint: the more precise D1 is kept alone.
    let c = out.fused.unwrap();
    assert_eq!(out.methods, Method::D1.bit());
    assert!((c.u - 100.0).abs() < 1e-9);
    assert!((c.confidence - 0.45).abs() < 1e-12);

    let only_one = FusedDetector::new(
        s,
        vec![fixed(Method::D1, vec![]), fixed(Method::D3, vec![d3])],
    );
    let out = only_one.run(&frame, &frame.full_roi(), &Hints::default());
    assert_eq!(out.methods, Method::D3.bit());
    assert!((out.fused.unwrap().confidence - 0.4).abs() < 1e-12);
}

#[test]
fn fr_det_005_consensus_with_real_d2_and_d3_on_a_synthetic_frame() {
    let p = SynthParams {
        width: 200,
        height: 160,
        u: 97.3,
        v: 81.6,
        ..SynthParams::default()
    };
    let image = Image::render(&p);
    let frame = image.frame();
    let mut s = settings(Fusion::Consensus);
    s.consensus_set = [DetectorId::D1, DetectorId::D2, DetectorId::D3].into();
    // D1 is configured but not available: it is skipped.
    let fused = FusedDetector::new(s, vec![real_d3(), real_d2()]);
    let out = fused.run(&frame, &frame.full_roi(), &Hints::default());
    let c = out.fused.unwrap();
    assert_eq!(out.methods, Method::D2.bit() | Method::D3.bit());
    // D2's variance is tiny, so the fused centre is essentially D2's.
    assert!(libm::hypot(c.u - p.u, c.v - p.v) < 0.05, "{c:?}");
}

#[test]
fn fr_det_005_single_runs_only_the_primary() {
    let image = blank();
    let frame = image.frame();
    let d3 = candidate(Method::D3, 12.0, 13.0, 5.0, 0.8);
    let mut s = settings(Fusion::Single);
    s.primary = DetectorId::D3;
    let fused = FusedDetector::new(
        s.clone(),
        vec![fixed(Method::D3, vec![d3]), Box::new(EchoD2)],
    );
    let out = fused.run(&frame, &frame.full_roi(), &Hints::default());
    assert_eq!((out.methods, out.per_method.len()), (Method::D3.bit(), 1));
    assert_eq!(fused.method(), Method::D3);
    let mut tagged = d3;
    tagged.quality.methods = Method::D3.bit();
    assert_eq!(
        fused.detect(&frame, &frame.full_roi(), &Hints::default()),
        vec![tagged]
    );
    // D2 alone refines the previous result passed as the initial estimate.
    s.primary = DetectorId::D2;
    let d2_only = FusedDetector::new(s, vec![fixed(Method::D3, vec![d3]), Box::new(EchoD2)]);
    assert!(d2_only
        .run(&frame, &frame.full_roi(), &Hints::default())
        .fused
        .is_none());
    let previous = testutil::initial(30.0, 31.0, 5.0, Method::D2);
    let out = d2_only.run(&frame, &frame.full_roi(), &previous);
    assert_eq!(
        (out.methods, out.fused.unwrap().u),
        (Method::D2.bit(), 30.1)
    );
}

#[test]
fn fr_det_006_selection_prefers_size_and_proximity_to_the_prediction() {
    let image = blank();
    let frame = image.frame();
    let far = candidate(Method::D3, 300.0, 300.0, 50.0, 0.9);
    let near = candidate(Method::D3, 105.0, 98.0, 50.0, 0.7);
    let small = candidate(Method::D3, 101.0, 100.0, 20.0, 0.9);
    let mut s = settings(Fusion::Single);
    s.primary = DetectorId::D3;
    let fused = FusedDetector::new(s, vec![fixed(Method::D3, vec![far, small, near])]);
    let hints = Hints {
        r_expected: Some(50.0),
        predicted: Some((100.0, 100.0)),
        ..Hints::default()
    };
    let out = fused.run(&frame, &frame.full_roi(), &hints);
    assert_eq!(
        (out.fused.unwrap().u, out.fused.unwrap().v),
        (near.u, near.v)
    );
    // Without hints the confidence decides (size 1, proximity 0.5 for all).
    let out = fused.run(&frame, &frame.full_roi(), &Hints::default());
    assert_eq!((out.fused.unwrap().u, out.fused.unwrap().v), (far.u, far.v));
    assert!((select::selection_score(&far, &Hints::default()) - (0.36 + 0.3 + 0.15)).abs() < 1e-12);
}
