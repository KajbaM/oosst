//! FR-SEN-003: the clock model with synthetic device clocks. The test knows
//! the true time of each sample.

use super::*;
use proptest::prelude::*;
use rand_chacha::ChaCha8Rng;
use rand_core::{Rng, SeedableRng};

const S: i64 = 1_000_000;

fn random(rng: &mut ChaCha8Rng, from_us: i64, to_us: i64) -> i64 {
    let part = f64::from(rng.next_u32()) / f64::from(u32::MAX);
    from_us + (part * (to_us - from_us) as f64) as i64
}

/// A device clock: 0 at the session time `start_us`.
#[derive(Clone, Copy)]
struct Device {
    start_us: i64,
    drift_ppm: f64,
}

impl Device {
    fn at(self, t_us: i64) -> u64 {
        ((t_us - self.start_us) as f64 * (1.0 + self.drift_ppm * 1e-6)).round() as u64
    }
}

fn ask(
    clock: &mut SensorClock,
    rng: &mut ChaCha8Rng,
    device: Device,
    t_us: i64,
    delay: (i64, i64),
) {
    let received = t_us + random(rng, delay.0, delay.1);
    let sent = received + 40;
    clock.round_trip(RoundTrip {
        sent_us: t_us,
        dev_received_us: device.at(received),
        dev_sent_us: device.at(sent),
        received_us: sent + random(rng, delay.0, delay.1),
    });
}

/// One stream of a device with frames of 20 samples at 1000 Hz.
struct Link {
    clock: SensorClock,
    stream: StreamClock,
    log: ClockLog,
    last_us: i64,
}

impl Link {
    fn new() -> Self {
        Self {
            clock: SensorClock::new(),
            stream: StreamClock::default(),
            log: ClockLog::default(),
            last_us: i64::MIN,
        }
    }

    /// The frame that ends at `t_us`. Returns the largest and the smallest
    /// error of its samples.
    fn frame(&mut self, device: Device, t_us: i64, arrival_us: i64) -> (i64, i64) {
        let (first, last) = (device.at(t_us - 19_000), device.at(t_us));
        self.clock.arrival(last, arrival_us);
        let segment = self
            .stream
            .frame(&self.clock, first, last, arrival_us)
            .expect("segment");
        self.log.add(segment);
        let mut errors = (i64::MIN, i64::MAX);
        for k in 0..20 {
            let true_us = t_us - 19_000 + k * 1_000;
            let mapped = segment.time_us(self.clock.device_us(device.at(true_us)));
            assert!(
                mapped >= self.last_us,
                "{mapped} is before {}",
                self.last_us
            );
            self.last_us = mapped;
            errors = (
                errors.0.max(mapped - true_us),
                errors.1.min(mapped - true_us),
            );
        }
        errors
    }
}

#[test]
fn fr_sen_003_round_trip_over_a_serial_link() {
    for seed in 0..300 {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let device = Device {
            start_us: -7 * S,
            drift_ppm: 80.0,
        };
        let mut link = Link::new();
        for step in 0..6_000 {
            let t_us = step * 20_000;
            if step % 50 == 0 {
                ask(&mut link.clock, &mut rng, device, t_us, (300, 2_000));
            }
            let (high, low) = link.frame(
                device,
                t_us + 15_000,
                t_us + 15_000 + random(&mut rng, 300, 2_000),
            );
            if t_us >= 10 * S {
                assert!(
                    high <= 1_500 && low >= -1_500,
                    "seed {seed}: {low} to {high} µs at {t_us}"
                );
            }
        }
        let stats = link.clock.stats();
        assert!((stats.drift_ppm - 80.0).abs() <= 20.0, "{stats:?}");
        assert_eq!(stats.method, ClockMethod::RoundTrip);
        assert_eq!(stats.quality, ClockQuality::Fine);
        assert_eq!((stats.restarts, stats.refused_answers), (0, 0));
        assert!(
            link.log.segments().len() < 60,
            "{}",
            link.log.segments().len()
        );
    }
}

#[test]
fn fr_sen_003_arrival_times_only() {
    for seed in 0..100 {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let device = Device {
            start_us: -7 * S,
            drift_ppm: 80.0,
        };
        let mut link = Link::new();
        let mut arrival = 0;
        for step in 0..9_000 {
            let t_us = step * 20_000;
            arrival = arrival.max(t_us + random(&mut rng, 5_000, 45_000));
            let (high, low) = link.frame(device, t_us, arrival);
            if t_us >= 60 * S {
                assert!(
                    low >= 4_000 && high <= 8_000,
                    "seed {seed}: {low} to {high} µs at {t_us}"
                );
            }
        }
        let json = link.log.to_json(&link.clock.stats());
        assert_eq!(json["method"], "arrival_envelope");
        assert_eq!(json["offset_known"], false);
        assert_eq!(json["quality"], "coarse");
        assert_eq!(json["restarts"], 0);
    }
}

#[test]
fn fr_sen_003_device_restart() {
    for answers in [false, true] {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let mut link = Link::new();
        let mut device = Device {
            start_us: 0,
            drift_ppm: -30.0,
        };
        for step in 1..6_000 {
            let t_us = step * 20_000;
            if t_us == 90 * S {
                device.start_us = 90 * S - 19_000;
            }
            if answers && step % 50 == 10 {
                ask(&mut link.clock, &mut rng, device, t_us, (300, 2_000));
            }
            let (high, low) = link.frame(device, t_us, t_us + random(&mut rng, 1_000, 3_000));
            assert!(
                (-2_000..=3_000).contains(&low) && high <= 3_100,
                "{low} to {high} at {t_us}"
            );
        }
        assert_eq!(link.clock.stats().restarts, 1, "answers: {answers}");
        assert!(link.log.segments().len() >= 2);
    }
}

#[test]
fn fr_sen_003_clock_jump_starts_a_new_segment() {
    for (jump_us, answers) in [
        (500_000, false),
        (-500_000, false),
        (500_000, true),
        (-500_000, true),
    ] {
        let mut rng = ChaCha8Rng::seed_from_u64(2);
        let mut link = Link::new();
        let mut device = Device {
            start_us: -5 * S,
            drift_ppm: 20.0,
        };
        for step in 1..3_000 {
            let t_us = step * 20_000;
            if t_us == 30 * S {
                device.start_us -= jump_us;
            }
            if answers && step % 50 == 10 {
                ask(&mut link.clock, &mut rng, device, t_us, (300, 2_000));
            }
            let (high, low) = link.frame(device, t_us, t_us + random(&mut rng, 1_000, 3_000));
            // The model needs 1 s to see that a delay stays.
            if !(30 * S..31 * S + 300_000).contains(&t_us) {
                assert!(
                    low >= -2_000 && high <= 3_100,
                    "{jump_us} {answers}: {low} to {high} at {t_us}"
                );
            }
        }
        assert_eq!(link.clock.stats().restarts, 1, "{jump_us} {answers}");
    }
}

#[test]
fn fr_sen_003_late_frames_and_a_pause_do_not_change_the_clock() {
    let mut rng = ChaCha8Rng::seed_from_u64(3);
    let device = Device {
        start_us: -5 * S,
        drift_ppm: 80.0,
    };
    let mut link = Link::new();
    for step in 0..30_000 {
        let t_us = step * 20_000;
        // No data for 5 min, and lost frames after it.
        if (100 * S..400 * S).contains(&t_us) || (450 * S..451 * S).contains(&t_us) {
            continue;
        }
        let mut arrival = t_us + random(&mut rng, 1_000, 3_000);
        if (50 * S..53 * S).contains(&t_us) {
            // The station does not read for 3 s, then all frames come.
            arrival = 53 * S;
        } else if (60 * S..64 * S).contains(&t_us) {
            // The link is behind by 2 s and catches up in 4 s.
            arrival = 62 * S + (t_us - 60 * S) / 2 + 2_000;
        }
        let (high, low) = link.frame(device, t_us, arrival);
        if t_us > 20 * S {
            assert!(low >= 0 && high <= 2_500, "{low} to {high} µs at {t_us}");
        }
    }
    assert_eq!(link.clock.stats().restarts, 0);
}

#[test]
fn fr_sen_003_first_frames_in_a_burst() {
    let device = Device {
        start_us: -5 * S,
        drift_ppm: 0.0,
    };
    let mut link = Link::new();
    for step in 0..500 {
        let t_us = step * 20_000;
        // The first 2 s of data come together.
        let (high, _) = link.frame(device, t_us, t_us.max(2 * S) + 1_000);
        if t_us > 2 * S + 200_000 {
            assert!(high <= 1_200, "{high} µs at {t_us}");
        }
    }
    assert_eq!(link.clock.stats().restarts, 0);
}

#[test]
fn fr_sen_003_a_32_bit_timer_wraps_without_a_new_start() {
    for answers in [false, true] {
        let mut rng = ChaCha8Rng::seed_from_u64(4);
        let device = Device {
            start_us: 40 * S - WRAP_US,
            drift_ppm: 50.0,
        };
        let raw = |t_us: i64| device.at(t_us) % (1 << 32);
        let mut clock = SensorClock::new();
        let mut stream = StreamClock::default();
        for step in 1..5_000 {
            let t_us = step * 20_000;
            if answers && step % 50 == 0 {
                clock.round_trip(RoundTrip {
                    sent_us: t_us - 500,
                    dev_received_us: raw(t_us),
                    dev_sent_us: raw(t_us),
                    received_us: t_us + 500,
                });
            }
            let arrival = t_us + random(&mut rng, 300, 900);
            clock.arrival(raw(t_us), arrival);
            let segment = stream
                .frame(&clock, raw(t_us - 19_000), raw(t_us), arrival)
                .expect("segment");
            for k in 0..20 {
                let t = t_us - k * 1_000;
                let error = segment.time_us(clock.device_us(raw(t))) - t;
                assert!((-700..=1_000).contains(&error), "{error} µs at {t}");
            }
        }
        assert_eq!(clock.stats().restarts, 0);
    }
}

#[test]
fn fr_sen_003_four_hours_with_the_largest_drift() {
    for drift_ppm in [-500.0, 500.0] {
        let mut rng = ChaCha8Rng::seed_from_u64(5);
        let device = Device {
            start_us: -3 * S,
            drift_ppm,
        };
        let mut link = Link::new();
        for step in 0..4 * 3_600 * 50 {
            let t_us = step * 20_000;
            if step % 50 == 0 {
                ask(&mut link.clock, &mut rng, device, t_us, (300, 2_000));
            }
            let (high, low) = link.frame(
                device,
                t_us + 15_000,
                t_us + 15_000 + random(&mut rng, 300, 2_000),
            );
            if t_us > 10 * S {
                assert!(
                    high <= 1_500 && low >= -1_500,
                    "{low} to {high} µs at {t_us}"
                );
            }
        }
        let stats = link.clock.stats();
        assert_eq!((stats.restarts, stats.quality), (0, ClockQuality::Fine));
        assert!((stats.drift_ppm - drift_ppm).abs() < 20.0, "{stats:?}");
        assert!(
            link.log.segments().len() < 600,
            "{}",
            link.log.segments().len()
        );
        assert!(link.clock.buckets.len() <= MAX_PAIRS && link.clock.exchanges.len() <= MAX_PAIRS);
    }
}

#[test]
fn fr_sen_003_a_drift_above_the_limit_is_counted() {
    let mut rng = ChaCha8Rng::seed_from_u64(6);
    for answers in [false, true] {
        let device = Device {
            start_us: -3 * S,
            drift_ppm: -3_000.0,
        };
        let mut link = Link::new();
        for step in 0..15_000 {
            let t_us = step * 20_000;
            if answers && step % 50 == 0 {
                ask(&mut link.clock, &mut rng, device, t_us, (300, 2_000));
            }
            let (high, low) = link.frame(
                device,
                t_us + 15_000,
                t_us + 15_000 + random(&mut rng, 300, 2_000),
            );
            assert!(
                high <= 10_000 && low >= -60_000,
                "{low} to {high} µs at {t_us}"
            );
        }
        assert!(link.clock.stats().restarts >= 5, "{:?}", link.clock.stats());
        assert!(link.log.segments().len() <= ClockLog::MAX_SEGMENTS);
    }
}

#[test]
fn fr_sen_003_without_answers_the_arrivals_give_the_clock_again() {
    let mut rng = ChaCha8Rng::seed_from_u64(7);
    let device = Device {
        start_us: 0,
        drift_ppm: 10.0,
    };
    let mut link = Link::new();
    for step in 1..7_500 {
        let t_us = step * 20_000;
        if step % 50 == 0 && t_us < 60 * S {
            ask(&mut link.clock, &mut rng, device, t_us, (300, 2_000));
        }
        link.frame(device, t_us, t_us + random(&mut rng, 300, 2_000));
        if t_us == 100 * S {
            assert_eq!(link.clock.stats().method, ClockMethod::RoundTrip);
        }
    }
    let stats = link.clock.stats();
    assert_eq!(stats.method, ClockMethod::ArrivalEnvelope);
    assert_eq!(
        (stats.quality, stats.offset_error_us),
        (ClockQuality::Coarse, None)
    );
}

#[test]
fn fr_sen_003_impossible_and_slow_answers_are_refused() {
    let mut clock = SensorClock::new();
    let trip = RoundTrip {
        sent_us: 1_000,
        dev_received_us: 5_000,
        dev_sent_us: 5_100,
        received_us: 2_000,
    };
    for wrong in [
        RoundTrip {
            dev_sent_us: 4_999,
            ..trip
        },
        RoundTrip {
            dev_sent_us: 7_000,
            ..trip
        },
        RoundTrip {
            received_us: 999,
            ..trip
        },
        RoundTrip {
            received_us: 1_100_000,
            ..trip
        },
    ] {
        clock.round_trip(wrong);
    }
    assert_eq!(clock.stats().refused_answers, 4);
    assert!(StreamClock::default().frame(&clock, 0, 0, 0).is_none());
    clock.round_trip(trip);
    // Half of the round trip of 900 µs.
    assert_eq!(clock.stats().offset_error_us, Some(450));
    assert_eq!(
        clock.stats().quality,
        ClockQuality::Coarse,
        "one answer has no residual"
    );
}

#[test]
fn fr_sen_003_a_device_without_a_time_gets_the_arrival_minus_the_latency() {
    let mut clock = SensorClock::without_device_time(30_000);
    let mut stream = StreamClock::default();
    let mut log = ClockLog::default();
    let times: Vec<i64> = [1_000_000_i64, 2_010_000, 2_010_000, 2_015_000]
        .into_iter()
        .map(|t| {
            clock.arrival(t as u64, t);
            let segment = stream
                .frame(&clock, t as u64, t as u64, t)
                .expect("segment");
            log.add(segment);
            segment.time_us(t)
        })
        .collect();
    assert_eq!(times, [970_000, 1_980_000, 1_980_000, 1_985_000]);
    let json = log.to_json(&clock.stats());
    assert_eq!(json["method"], "arrival");
    assert_eq!(json["quality"], "coarse");
    assert_eq!(json["offset_us"], -30_000);
    assert_eq!(json["segments"].as_array().map(Vec::len), Some(1));
}

#[test]
fn fr_sen_003_the_device_time_of_a_stored_sample_can_be_calculated() {
    let segment = ClockSegment {
        t_dev_us: 5_000_000,
        t_us: 9_000_000,
        drift_ppm: 80.0,
        quality: ClockQuality::Fine,
    };
    for dev in [5_000_000, 5_000_001, 60_000_000_000] {
        assert!((segment.device_us(segment.time_us(dev)) - dev).abs() <= 1);
    }
}

#[test]
fn fr_sen_003_the_segment_record_has_a_limit_and_keeps_the_lowest_quality() {
    let mut log = ClockLog::default();
    for k in 0..5_000 {
        log.add(ClockSegment {
            t_dev_us: k * S,
            // Two large steps; all others are small.
            t_us: k * S + k * 10 + i64::from(k > 1_000) * S + i64::from(k > 4_900) * S,
            drift_ppm: 0.0,
            quality: if k == 10 {
                ClockQuality::Medium
            } else {
                ClockQuality::Fine
            },
        });
    }
    assert_eq!(log.segments().len(), ClockLog::MAX_SEGMENTS);
    for start in [1_001 * S, 4_901 * S] {
        assert!(log.segments().iter().any(|s| s.t_dev_us == start));
    }
    let json = log.to_json(&ClockStats::default());
    assert_eq!(
        json["segments_joined"],
        5_000 - ClockLog::MAX_SEGMENTS as u64
    );
    assert_eq!(json["quality"], "medium");
}

proptest! {
    /// Any order of any values: no panic, a bounded memory, and the times of
    /// a stream never go back.
    #[test]
    fn fr_sen_003_any_input_keeps_the_time_order(
        steps in prop::collection::vec(
            (any::<bool>(), prop_oneof![0_u64..10_000_000, any::<u64>()], 0_u64..200_000, 0_i64..3_000_000),
            1..300,
        ),
    ) {
        let mut clock = SensorClock::new();
        let mut stream = StreamClock::default();
        let (mut now, mut last_t) = (0_i64, i64::MIN);
        for (answer, dev, length, passed) in steps {
            now += passed;
            let end = dev.saturating_add(length);
            if answer {
                clock.round_trip(RoundTrip {
                    sent_us: now - passed / 2,
                    dev_received_us: dev,
                    dev_sent_us: end,
                    received_us: now,
                });
            } else {
                clock.arrival(end, now);
                let segment = stream.frame(&clock, dev, end, now).expect("segment");
                for t_dev in [dev, dev.saturating_add(length / 2), end] {
                    let t = segment.time_us(clock.device_us(t_dev));
                    prop_assert!(t >= last_t, "{} is before {}", t, last_t);
                    prop_assert!(t <= now + FUTURE_US + 1_000, "{} is after {}", t, now);
                    last_t = t;
                }
                prop_assert!(serde_json::to_value(segment).unwrap()["drift_ppm"].is_number());
            }
            prop_assert!(clock.buckets.len() <= MAX_PAIRS && clock.exchanges.len() <= MAX_PAIRS);
        }
    }
}
