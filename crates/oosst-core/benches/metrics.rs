//! Per-shot metric benchmark (docs/19 §2.7): `shot_metrics` on a 2 s trace
//! at 100 Hz, the size of one live update.
//! `cargo bench -p oosst-core --bench metrics`.
//!
//! The other benchmarks measure the long inputs: the live metrics that a
//! browser computes for each animation frame on a trace of 60 s, one shot
//! with a trace of 60 s, and the statistics of a session of 1000 shots.

mod common;

use common::*;
use criterion::{criterion_group, criterion_main, Criterion};
use oosst_core::analysis::AnalysisShot;
use oosst_core::live::live_metrics;
use oosst_core::metrics::{center_metrics, shot_metrics, MetricParams};
use oosst_core::session_stats::{session_statistics, MetricRow, SessionShot, SessionStatsOptions};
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

/// A trace of 60 s at 100 Hz with the sway of [`shot_metrics_2s`].
fn long_trace() -> Vec<TracePoint> {
    (0..=6000_i64)
        .map(|index| {
            let angle = core::f64::consts::TAU * 4.0 * index as f64 / 100.0;
            TracePoint {
                x_mm: 3.0 * libm::cos(angle),
                y_mm: libm::sin(angle),
                t_us: index * 10_000 + index % 7 * 100,
                seq: index as u64,
                break_before: index == 0,
                interpolated_join: false,
            }
        })
        .collect()
}

fn long_traces(c: &mut Criterion) {
    let target = air_rifle();
    let points = long_trace();
    let params = MetricParams::default();
    let shot = AnalysisShot {
        x_mm: 3.0,
        y_mm: 0.0,
        score_int: 10,
        score_tenths: 100,
        inner_ten: false,
        counted_int: None,
        counted_tenths: None,
    };
    c.bench_function("live_metrics_60s_100hz", |b| {
        b.iter(|| live_metrics(black_box(&points), &target, None, &[], (0.0, 0.0), &params))
    });
    c.bench_function("shot_metrics_60s_100hz", |b| {
        b.iter(|| {
            shot_metrics(
                black_box(&points),
                &target,
                &shot,
                59_000_000,
                None,
                (0.0, 0.0),
                &params,
            )
        })
    });
    // The kept samples of one earlier shot: the control interval only.
    let kept = &points[5900..=6000];
    c.bench_function("center_metrics_kept_100hz", |b| {
        b.iter(|| {
            center_metrics(
                black_box(kept),
                &target,
                &shot,
                60_000_000,
                None,
                (0.5, 0.0),
                &params,
            )
        })
    });
}

fn session_statistics_1000(c: &mut Criterion) {
    let target = air_rifle();
    let points = long_trace();
    let params = MetricParams::default();
    let shots: Vec<SessionShot> = (0..1000_u32)
        .map(|index| SessionShot {
            number: index + 1,
            x_mm: f64::from(index % 13) * 0.3 - 1.8,
            y_mm: f64::from(index % 17) * 0.2 - 1.6,
            score_int: 9,
            score_tenths: 90 + (index % 19) as u16,
            inner_ten: false,
            counted_int: None,
            counted_tenths: None,
            t_us: Some(i64::from(index) * 7_000_000),
            series_index: Some(index / 10 + 1),
            kind: None,
            run: Some(0),
            series_size: None,
        })
        .collect();
    let rows: Vec<MetricRow> = shots
        .iter()
        .map(|shot| {
            let metrics = shot_metrics(
                &points[..201],
                &target,
                &AnalysisShot {
                    x_mm: shot.x_mm,
                    y_mm: shot.y_mm,
                    score_int: shot.score_int,
                    score_tenths: shot.score_tenths,
                    inner_ten: false,
                    counted_int: None,
                    counted_tenths: None,
                },
                2_000_000,
                None,
                (0.0, 0.0),
                &params,
            );
            let row = serde_json::json!({ "number": shot.number, "metrics": metrics });
            serde_json::from_value(row).expect("a metric row")
        })
        .collect();
    let options = SessionStatsOptions::default();
    let mut group = c.benchmark_group("session");
    group.sample_size(20);
    group.bench_function("session_statistics_1000_shots", |b| {
        b.iter(|| session_statistics(black_box(&shots), &rows, &options))
    });
    group.finish();
}

criterion_group!(
    benches,
    shot_metrics_2s,
    long_traces,
    session_statistics_1000
);
criterion_main!(benches);
