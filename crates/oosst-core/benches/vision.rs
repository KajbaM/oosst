//! Vision benchmarks (docs/19 §2.7): luma extraction, D1, D2, D3, the
//! fusion modes and the tracker per frame at the docs/08 §9 resolution
//! (640×480). `cargo bench -p oosst-core --bench vision`. The budget gate
//! with percentiles is `benches/budgets.rs` (`cargo xtask bench`).

mod common;

use common::*;
use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use oosst_core::settings::{DetectorId, DetectorSettings, Fusion, Settings};
use oosst_core::vision::d1::{D1Scratch, D1};
use oosst_core::vision::d2::D2;
use oosst_core::vision::d3::D3;
use oosst_core::vision::live_d1::LiveD1;
use oosst_core::vision::luma::extract_luma_into;
use oosst_core::vision::Detector;
use std::hint::black_box;

fn luma_extraction(c: &mut Criterion) {
    let frame = base_frame();
    let mut group = c.benchmark_group("luma_640x480");
    let mut out = Vec::new();
    for image in raw_images(&frame) {
        group.bench_function(image.name, |b| {
            b.iter(|| extract_luma_into(black_box(&image.raw()), &mut out).expect("valid frame"))
        });
    }
    let mono = encode_mjpeg(&frame, MJPEG_QUALITY);
    group.bench_function("mjpeg_mono_q80", |b| {
        b.iter(|| decode_mjpeg(black_box(&mono)))
    });
    let colour = encode_mjpeg_colour(&frame, MJPEG_QUALITY);
    group.bench_function("mjpeg_yuv422_q80", |b| {
        b.iter(|| decode_mjpeg(black_box(&colour)))
    });
    group.finish();
}

fn detectors(c: &mut Criterion) {
    let settings = Settings::default();
    let params = base_params();
    let truth = (params.u, params.v);
    let data = base_frame();
    let frame = luma(&data);
    let full = frame.full_roi();
    let predicted = (truth.0 + 1.0, truth.1 - 1.0);
    let roi = track_roi(&settings, predicted);
    let mut group = c.benchmark_group("detector_640x480");

    let live = LiveD1::new(settings.d1.clone(), None);
    group.bench_function("d1_live_track_roi", |b| {
        b.iter(|| live.detect(&frame, &roi, &track_hints(predicted)))
    });
    group.bench_function("d1_live_full_frame", |b| {
        b.iter(|| live.detect(&frame, &full, &acquire_hints()))
    });
    let d1 = D1::new(settings.d1.clone());
    let mut scratch = D1Scratch::default();
    let mut out = Vec::new();
    group.bench_function("d1_scratch_full_frame_no_scale", |b| {
        b.iter(|| d1.detect_with(&frame, &full, &Default::default(), &mut scratch, &mut out))
    });

    let d2 = D2::from_settings(&settings);
    for (name, locked) in [("d2_track_roi_free", false), ("d2_track_roi_locked", true)] {
        let hints = d2_hints(truth, locked);
        group.bench_function(name, |b| b.iter(|| d2.detect(&frame, &roi, &hints)));
    }

    let d3 = D3::from_settings(&settings);
    group.bench_function("d3_full_frame_r_expected", |b| {
        b.iter(|| d3.detect(&frame, &full, &acquire_hints()))
    });
    group.bench_function("d3_full_frame_no_hints", |b| {
        b.iter(|| d3.detect(&frame, &full, &Default::default()))
    });
    group.finish();
}

fn fusion(c: &mut Criterion) {
    let settings = Settings::default();
    let params = base_params();
    let data = base_frame();
    let frame = luma(&data);
    let full = frame.full_roi();
    let predicted = (params.u + 1.0, params.v - 1.0);
    let roi = track_roi(&settings, predicted);
    let mut group = c.benchmark_group("fusion_640x480");

    let cascade = cascade(&settings);
    group.bench_function("cascade_track_roi", |b| {
        b.iter(|| cascade.run(&frame, &roi, &track_hints(predicted)))
    });
    group.bench_function("cascade_acquire_full_frame", |b| {
        b.iter(|| cascade.run(&frame, &full, &acquire_hints()))
    });
    // D1 finds nothing (fixed threshold below the black level), so the
    // cascade falls back to D3 and D2 refines its estimate.
    let blind = d1_blind_settings();
    let fallback = cascade_of(&blind);
    group.bench_function("cascade_d3_fallback_full_frame", |b| {
        b.iter(|| fallback.run(&frame, &full, &acquire_hints()))
    });

    let modes = [
        (
            "single_d1",
            DetectorSettings {
                fusion: Fusion::Single,
                ..settings.detector.clone()
            },
        ),
        (
            "single_d3",
            DetectorSettings {
                fusion: Fusion::Single,
                primary: DetectorId::D3,
                ..settings.detector.clone()
            },
        ),
        (
            "consensus_d1_d2_d3",
            DetectorSettings {
                fusion: Fusion::Consensus,
                ..settings.detector.clone()
            },
        ),
    ];
    for (name, detector) in modes {
        let fused = fused(&settings, detector);
        group.bench_with_input(BenchmarkId::new(name, "track_roi"), &roi, |b, roi| {
            b.iter(|| fused.run(&frame, roi, &track_hints(predicted)))
        });
        group.bench_with_input(BenchmarkId::new(name, "full_frame"), &full, |b, roi| {
            b.iter(|| fused.run(&frame, roi, &acquire_hints()))
        });
    }
    group.finish();
}

fn tracker(c: &mut Criterion) {
    let settings = Settings::default();
    let frames = sequence_frames();
    let mut group = c.benchmark_group("tracker_640x480");

    let cascade = cascade(&settings);
    let mut clock = FrameClock { frame: 0 };
    let mut tracker = warmed_tracker(&settings, &cascade, &frames, &mut clock);
    group.bench_function("track_frame_cascade", |b| {
        b.iter(|| {
            let (t, seq, k) = clock.tick();
            tracker.process(&luma(&frames[k]), t, seq, &cascade, None)
        })
    });

    let jpegs: Vec<Vec<u8>> = frames
        .iter()
        .map(|f| encode_mjpeg(f, MJPEG_QUALITY))
        .collect();
    group.bench_function("mjpeg_decode_plus_track_frame", |b| {
        b.iter(|| {
            let (t, seq, k) = clock.tick();
            let decoded = decode_mjpeg(&jpegs[k]);
            tracker.process(&luma(&decoded), t, seq, &cascade, None)
        })
    });

    let stub = StubDetector::new();
    let mut stub_clock = FrameClock { frame: 0 };
    let mut overhead = warmed_tracker(&settings, &stub, &frames, &mut stub_clock);
    group.bench_function("gating_prediction_transform", |b| {
        b.iter(|| {
            let (t, seq, k) = stub_clock.tick();
            stub.next.set(candidate_at(sequence_centre(k)));
            overhead.process(&luma(&frames[k]), t, seq, &stub, None)
        })
    });
    group.finish();
}

criterion_group!(benches, luma_extraction, detectors, fusion, tracker);
criterion_main!(benches);
