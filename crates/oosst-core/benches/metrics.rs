//! Per-shot metric benchmark (docs/19 §2.7): `shot_metrics` on a 2 s trace
//! at 100 Hz, the size of one live update.
//! `cargo bench -p oosst-core --bench metrics`.

mod common;

use common::*;
use criterion::{criterion_group, criterion_main, Criterion};
use oosst_core::analysis::AnalysisShot;
use oosst_core::metrics::{shot_metrics, MetricParams};
use oosst_core::trace::TracePoint;
use std::hint::black_box;

fn shot_metrics_2s(c: &mut Criterion) {
    let target = air_rifle();
    // A 4 Hz elliptic sway, as in the docs/11 §7 vector MV10.
    let points: Vec<TracePoint> = (0..=200_i64)
        .map(|index| {
            let angle = core::f64::consts::TAU * 4.0 * index as f64 / 100.0;
            TracePoint {
                x_mm: 3.0 * libm::cos(angle),
                y_mm: libm::sin(angle),
                t_us: index * 10_000,
                seq: index as u64,
                break_before: index == 0,
                interpolated_join: false,
            }
        })
        .collect();
    let shot = AnalysisShot {
        x_mm: 3.0,
        y_mm: 0.0,
        score_int: 10,
        score_tenths: 100,
        inner_ten: false,
        counted_int: None,
        counted_tenths: None,
    };
    let full = MetricParams::default();
    // The live trace metrics skip the extended metrics (docs/11 §3).
    let basic = MetricParams {
        extended: false,
        ..full
    };
    for (name, params) in [
        ("shot_metrics_2s_100hz", full),
        ("shot_metrics_basic_2s_100hz", basic),
    ] {
        c.bench_function(name, |b| {
            b.iter(|| {
                shot_metrics(
                    black_box(&points),
                    &target,
                    &shot,
                    2_000_000,
                    None,
                    (0.0, 0.0),
                    &params,
                )
            })
        });
    }
}

criterion_group!(benches, shot_metrics_2s);
criterion_main!(benches);
