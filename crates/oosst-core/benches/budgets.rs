//! docs/08 §9 budget gate (NFR-PERF-002, docs/19 §2.7).
//!
//! Times every docs/08 §9 stage per call with `Instant` and reports p50/p95
//! together with a fixed CPU calibration kernel, as JSON. `cargo xtask
//! bench` runs this in release, scales the budgets by the calibration factor
//! and fails when a stage is over budget. Run directly with
//! `cargo bench -p oosst-core --bench budgets -- [--out PATH] [--rounds N]`
//! (the report path defaults to `target/oosst-bench/budgets.json`).
//!
//! Rounds interleave the stages and the calibration kernel, so a burst of
//! background load or a frequency change hits all of them alike. The first
//! round is a discarded warm-up. Bench code only: the core never reads a
//! clock (A1).

mod common;

use common::*;
use oosst_core::settings::Settings;
use oosst_core::vision::luma::extract_luma_into;
use oosst_core::vision::Detector;
use serde_json::{json, Value};
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

/// A docs/08 §9 stage with its reference-laptop budget (µs).
struct Stage {
    id: &'static str,
    label: &'static str,
    budget_p50_us: f64,
    budget_p95_us: f64,
    /// Samples per round (slow stages take fewer).
    per_round: usize,
    samples: Vec<f64>,
}

impl Stage {
    fn new(id: &'static str, label: &'static str, budget_ms: (f64, f64), per_round: usize) -> Self {
        Self {
            id,
            label,
            budget_p50_us: budget_ms.0 * 1_000.0,
            budget_p95_us: budget_ms.1 * 1_000.0,
            per_round,
            samples: Vec::new(),
        }
    }

    fn time(&mut self, keep: bool, mut f: impl FnMut()) {
        for _ in 0..self.per_round {
            let start = Instant::now();
            f();
            let elapsed = start.elapsed().as_secs_f64() * 1e6;
            if keep {
                self.samples.push(elapsed);
            }
        }
    }
}

/// Nearest-rank percentile of sorted samples.
fn percentile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let rank = (q * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

struct Args {
    out: PathBuf,
    rounds: usize,
}

fn args() -> Args {
    let mut out = std::env::var_os("OOSST_BENCH_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/oosst-bench/budgets.json")
        });
    let mut rounds = 10;
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--out" => out = it.next().map(PathBuf::from).expect("--out PATH"),
            "--rounds" => {
                rounds = it.next().and_then(|n| n.parse().ok()).expect("--rounds N");
            }
            // `cargo bench` passes `--bench`; filters are not supported.
            _ => {}
        }
    }
    Args {
        out,
        rounds: rounds.max(1),
    }
}

fn cpu_model() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|info| {
            info.lines()
                .find(|line| line.starts_with("model name"))
                .and_then(|line| line.split(':').nth(1))
                .map(|name| name.trim().to_owned())
        })
        .unwrap_or_else(|| "unknown".to_owned())
}

fn main() {
    let args = args();
    let settings = Settings::default();
    eprintln!("budgets: rendering {SEQUENCE_LEN} synthetic 640×480 frames…");
    let frames = sequence_frames();
    let jpegs: Vec<Vec<u8>> = frames
        .iter()
        .map(|f| encode_mjpeg(f, MJPEG_QUALITY))
        .collect();
    let raw = raw_images(&frames[0]);
    let calib_image = calibration_image();
    let mut calib_scratch = Vec::new();
    let mut mjpeg_out = Vec::new();

    let mut luma_mjpeg = Stage::new(
        "luma_mjpeg",
        "Luma extraction (MJPEG q80 decode, 640×480)",
        (0.8, 1.5),
        200,
    );
    let mut luma_raw = Stage::new(
        "luma_uncompressed",
        "Luma extraction (uncompressed formats, 640×480)",
        (0.8, 1.5),
        300,
    );
    let mut track = Stage::new(
        "track_detection",
        "Track-mode detection (cascade D1+D2, ROI)",
        (0.5, 1.0),
        200,
    );
    let mut acquire = Stage::new(
        "acquire_detection",
        "Acquire-mode detection (cascade, full frame)",
        (2.5, 6.0),
        60,
    );
    let mut acquire_d3 = Stage::new(
        "acquire_detection_d3_fallback",
        "Acquire-mode detection (D1 fails → D3 → D2, full frame)",
        (2.5, 6.0),
        30,
    );
    let mut overhead = Stage::new(
        "gating_prediction_transform",
        "Gating, prediction, transform (tracker with a stub detector)",
        (0.05, 0.1),
        1_000,
    );
    let mut end_to_end = Stage::new(
        "end_to_end_track",
        "End-to-end vision per frame (MJPEG decode + tracker, track)",
        (1.5, 2.5),
        200,
    );
    let mut calibration = Vec::new();

    let cascade = cascade(&settings);
    // The track stage's own cascade carries a clock, so the report can say
    // which method dominates (`FusionStats`, FR-SET-004).
    let epoch = Instant::now();
    let track_cascade = common::cascade(&settings).with_clock(Box::new(move || {
        u64::try_from(epoch.elapsed().as_micros()).unwrap_or(u64::MAX)
    }));
    let blind = cascade_of(&d1_blind_settings());
    let mut clock = FrameClock { frame: 0 };
    let mut tracker = warmed_tracker(&settings, &cascade, &frames, &mut clock);
    let stub = StubDetector::new();
    let mut stub_clock = FrameClock { frame: 0 };
    let mut stub_tracker = warmed_tracker(&settings, &stub, &frames, &mut stub_clock);
    let mut luma_out = Vec::new();
    let mut k = 0usize;
    let mut next = || {
        k = (k + 1) % SEQUENCE_LEN;
        k
    };

    // Round 0 is warm-up.
    for round in 0..=args.rounds {
        let keep = round > 0;
        if round == 1 {
            track_cascade.reset_stats();
        }
        eprintln!("budgets: round {round}/{}", args.rounds);
        for _ in 0..20 {
            let start = Instant::now();
            black_box(calibration_kernel(
                black_box(&calib_image),
                &mut calib_scratch,
            ));
            if keep {
                calibration.push(start.elapsed().as_secs_f64() * 1e6);
            }
        }
        luma_mjpeg.time(keep, || {
            decode_mjpeg_into(black_box(&jpegs[next()]), &mut mjpeg_out);
            black_box(&mjpeg_out);
        });
        let mut format = 0;
        luma_raw.time(keep, || {
            format = (format + 1) % raw.len();
            extract_luma_into(black_box(&raw[format].raw()), &mut luma_out).expect("valid frame");
        });
        track.time(keep, || {
            let i = next();
            let (u, v) = sequence_centre(i);
            let predicted = (u + 0.7, v - 0.5);
            let roi = track_roi(&settings, predicted);
            black_box(track_cascade.run(&luma(&frames[i]), &roi, &track_hints(predicted)));
        });
        acquire.time(keep, || {
            let frame = luma(&frames[next()]);
            black_box(cascade.run(&frame, &frame.full_roi(), &acquire_hints()));
        });
        acquire_d3.time(keep, || {
            let frame = luma(&frames[next()]);
            black_box(blind.run(&frame, &frame.full_roi(), &acquire_hints()));
        });
        overhead.time(keep, || {
            let (t, seq, i) = stub_clock.tick();
            stub.next.set(candidate_at(sequence_centre(i)));
            black_box(stub_tracker.process(
                &luma(&frames[i]),
                t,
                seq,
                &stub as &dyn Detector,
                None,
            ));
        });
        end_to_end.time(keep, || {
            let (t, seq, i) = clock.tick();
            let decoded = decode_mjpeg(&jpegs[i]);
            black_box(tracker.process(&luma(&decoded), t, seq, &cascade, None));
        });
    }

    // The tracker must have stayed locked, or the stage timed acquire mode.
    let counters = *tracker.counters();
    let acquire_share = counters.acquire_frames as f64 / counters.processed.max(1) as f64;
    assert!(
        acquire_share < 0.05,
        "tracker lost the disk: {counters:?} (acquire share {acquire_share:.3})"
    );

    let track_stats = track_cascade.stats();
    calibration.sort_by(f64::total_cmp);
    let calibration_us = percentile(&calibration, 0.5);
    let stages: Vec<Value> = [
        luma_mjpeg, luma_raw, track, acquire, acquire_d3, overhead, end_to_end,
    ]
    .into_iter()
    .map(|mut stage| {
        stage.samples.sort_by(f64::total_cmp);
        let s = &stage.samples;
        json!({
            "id": stage.id,
            "label": stage.label,
            "budget_p50_us": stage.budget_p50_us,
            "budget_p95_us": stage.budget_p95_us,
            "samples": s.len(),
            "p50_us": percentile(s, 0.5),
            "p95_us": percentile(s, 0.95),
            "max_us": s.last().copied().unwrap_or(f64::NAN),
        })
    })
    .collect();
    let report = json!({
        "schema": "oosst.bench.budgets.v1",
        "cpu": cpu_model(),
        "rounds": args.rounds,
        "resolution": [WIDTH, HEIGHT],
        "calibration": {
            "kernel": "box3x3+histogram+sqrt over a fixed 640×480 LCG image",
            "samples": calibration.len(),
            "p50_us": calibration_us,
            "p95_us": percentile(&calibration, 0.95),
        },
        "tracker": {
            "processed": counters.processed,
            "valid": counters.valid,
            "acquire_frames": counters.acquire_frames,
        },
        "track_breakdown_mean_us": {
            "d1": track_stats.d1.mean_us(),
            "d2": track_stats.d2.mean_us(),
            "d3": track_stats.d3.mean_us(),
            "d3_runs": track_stats.d3.runs,
            "fusion_total": track_stats.busy_us as f64 / track_stats.calls.max(1) as f64,
        },
        "stages": stages,
    });
    if let Some(parent) = args.out.parent() {
        std::fs::create_dir_all(parent).expect("create report directory");
    }
    let text = serde_json::to_string_pretty(&report).expect("serialise report");
    std::fs::write(&args.out, &text).expect("write report");
    eprintln!("budgets: report written to {}", args.out.display());
}
