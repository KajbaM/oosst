//! Sensor benchmarks (docs/19 §2.7, FR-SEN-003): one second of an IMU with
//! 1000 samples/s, with a full window of 60 s in the clock model.
//! `cargo bench -p oosst-core --bench sensor`.

use criterion::{criterion_group, criterion_main, Criterion};
use oosst_core::sensor::clock::{RoundTrip, SensorClock, StreamClock};
use oosst_core::simulator::scenario::Scenario;
use oosst_core::simulator::sensor_model::SensorModel;
use oosst_core::simulator::trajectory::Trajectory;
use std::hint::black_box;

/// Device time of a clock that is 80 ppm fast.
fn device(t_us: i64) -> u64 {
    (t_us + t_us * 80 / 1_000_000) as u64
}

/// The delay of frame `k`: 1 to 3 ms, always the same sequence.
fn delay(k: i64) -> i64 {
    1_000 + k * 7_919 % 2_000
}

fn second(clock: &mut SensorClock, stream: &mut StreamClock, second: i64, answers: bool) -> i64 {
    let mut last = 0;
    for k in 0..1_000 {
        let t_us = second * 1_000_000 + k * 1_000;
        if answers && k == 0 {
            clock.round_trip(RoundTrip {
                sent_us: t_us,
                dev_received_us: device(t_us + delay(second)),
                dev_sent_us: device(t_us + delay(second)),
                received_us: t_us + delay(second) + delay(second + 3),
            });
        }
        let arrival = t_us + delay(k);
        clock.arrival(device(t_us), arrival);
        if let Some(segment) = stream.frame(clock, device(t_us), device(t_us), arrival) {
            last = segment.time_us(clock.device_us(device(t_us)));
        }
    }
    last
}

fn clock(c: &mut Criterion) {
    // The worst case is one frame for each sample.
    for (name, answers) in [
        ("clock_1000_frames_round_trip", true),
        ("clock_1000_frames_arrival_envelope", false),
    ] {
        let mut model = SensorClock::new();
        let mut stream = StreamClock::default();
        for s in 0..70 {
            second(&mut model, &mut stream, s, answers);
        }
        c.bench_function(name, |b| {
            b.iter_batched(
                || (model.clone(), stream.clone()),
                |(mut model, mut stream)| black_box(second(&mut model, &mut stream, 70, answers)),
                criterion::BatchSize::SmallInput,
            )
        });
    }
}

/// One second of the simulated IMU (FR-SEN-008).
fn simulated_imu(c: &mut Criterion) {
    let json = include_str!("../../../testdata/scenarios/sensors_ap10.json");
    let scenario = Scenario::from_json(json).expect("scenario");
    let trajectory = Trajectory::new(&scenario, 59.5);
    let model = SensorModel::new(&scenario, &trajectory).expect("sensors");
    let first = trajectory.cycles()[0].hold_start_us as u64 / 1000;
    c.bench_function("simulated_imu_1000_samples", |b| {
        b.iter(|| {
            for index in first..first + 1000 {
                black_box(model.imu_sample(index));
            }
        })
    });
}

criterion_group!(benches, clock, simulated_imu);
criterion_main!(benches);
