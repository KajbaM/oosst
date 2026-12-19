//! Release-build timing probes for the docs/08 §9 budgets (NFR-PERF-002).
//! Ignored by default; run with
//! `cargo test --release -p oosst-core timing -- --ignored --nocapture`.
//! Test code only: the core itself never reads a clock (A1).

use super::d2::D2;
use super::d3::D3;
use super::fusion::FusedDetector;
use super::synth::SynthParams;
use super::testutil::{self, Image};
use super::types::{Detector, Hints, LumaFrame, Method, Roi};
use crate::settings::{DetectorSettings, Settings};
use std::time::Instant;

fn percentiles(mut micros: Vec<f64>) -> (f64, f64) {
    micros.sort_by(f64::total_cmp);
    let at = |q: f64| micros[((micros.len() - 1) as f64 * q) as usize];
    (at(0.5), at(0.95))
}

fn time(label: &str, runs: usize, mut f: impl FnMut() -> usize) {
    let mut samples = Vec::with_capacity(runs);
    let mut found = 0;
    for _ in 0..runs {
        let t = Instant::now();
        found += f();
        samples.push(t.elapsed().as_secs_f64() * 1e6);
    }
    let (p50, p95) = percentiles(samples);
    eprintln!("{label}: p50 {p50:.1} µs, p95 {p95:.1} µs ({found}/{runs} found)");
}

#[test]
#[ignore = "timing probe; run in release"]
fn nfr_perf_002_timing_d2_track_and_d3_acquire() {
    let settings = Settings::default();
    let params = SynthParams {
        u: 321.37,
        v: 238.81,
        ..SynthParams::default()
    };
    let image = Image::render(&params);
    let frame: LumaFrame<'_> = image.frame();
    let roi = Roi::around(params.u + 1.0, params.v - 1.0, 2.0 * params.r, 640, 480);
    let d2 = D2::from_settings(&settings);
    let free = testutil::initial(params.u + 1.0, params.v - 1.0, 51.0, Method::D1);
    time("D2 track ROI, free radius", 2000, || {
        d2.detect(&frame, &roi, &free).len()
    });
    let mut locked = free;
    locked.r_expected = Some(params.r);
    locked.radius_locked = true;
    time("D2 track ROI, locked radius", 2000, || {
        d2.detect(&frame, &roi, &locked).len()
    });
    let d3 = D3::from_settings(&settings);
    let full = frame.full_roi();
    time("D3 full 640x480, ds 2, no hints", 300, || {
        d3.detect(&frame, &full, &Hints::default()).len()
    });
    let scaled = Hints {
        r_expected: Some(params.r),
        ..Hints::default()
    };
    time("D3 full 640x480, ds 2, r_expected", 300, || {
        d3.detect(&frame, &full, &scaled).len()
    });
    // The former bounds 10 px to 300 px of the 640 px frame.
    let d3_full_res = D3::new(settings.d3.clone(), 10.0 / 6.4, 300.0 / 6.4, 1);
    time("D3 full 640x480, ds 1, no hints", 100, || {
        d3_full_res.detect(&frame, &full, &Hints::default()).len()
    });
    let cascade = FusedDetector::new(
        DetectorSettings::default(),
        vec![
            Box::new(D3::from_settings(&settings)),
            Box::new(D2::from_settings(&settings)),
        ],
    );
    time("cascade D3→D2 full frame, no hints", 300, || {
        cascade.detect(&frame, &full, &Hints::default()).len()
    });
}
