//! Scoring and stream-encoding benchmarks (docs/19 §2.7): scoring of 10⁶
//! shots and `aim.v1` chunk encoding/decoding.
//! `cargo bench -p oosst-core --bench scoring`.

mod common;

use common::*;
use criterion::{criterion_group, criterion_main, Criterion, Throughput};
use oosst_core::score_shot;
use oosst_core::stream::{decode_chunks, AimRecord};
use std::hint::black_box;

fn scoring(c: &mut Criterion) {
    let target = air_rifle();
    let shots = shot_positions(1_000_000);
    let mut group = c.benchmark_group("scoring");
    group.sample_size(10);
    group.throughput(Throughput::Elements(shots.len() as u64));
    group.bench_function("score_1e6_shots_air_rifle", |b| {
        b.iter(|| {
            shots
                .iter()
                .map(|&(x, y)| {
                    score_shot(&target, x, y, target.default_projectile_diameter_mm)
                        .map_or(0, |s| u64::from(s.score_tenths))
                })
                .sum::<u64>()
        })
    });
    group.finish();
}

fn streams(c: &mut Criterion) {
    // Ten seconds at 100 fps: ten 1 s chunks.
    let records = aim_records(1_000);
    let mut group = c.benchmark_group("stream_aim_v1");
    group.throughput(Throughput::Elements(records.len() as u64));
    group.bench_function("encode_1000_records", |b| {
        b.iter(|| encode_aim(black_box(&records)))
    });
    let chunks = encode_aim(&records);
    group.bench_function("decode_1000_records", |b| {
        b.iter(|| {
            decode_chunks::<AimRecord>(chunks.iter().map(|chunk| chunk.data.as_slice()))
                .expect("valid chunks")
                .len()
        })
    });
    group.finish();
}

criterion_group!(benches, scoring, streams);
criterion_main!(benches);
