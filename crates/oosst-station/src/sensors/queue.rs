//! The bounded queue of one sensor stream and its counters (FR-SEN-001,
//! A10).

use super::StreamSpec;
use crossbeam_queue::ArrayQueue;
use oosst_core::{
    sensor::clock::{ClockSegment, ClockStats, SensorClock, StreamClock},
    stream::{
        EcgRecord, HrBpmRecord, HrRrRecord, ImuRecord, RespRateRecord, RespRecord, StreamKind,
        Timed, TriggerForceRecord,
    },
};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicI64, AtomicU64, Ordering},
    Arc,
};

/// Batches of one stream that wait for the session actor.
pub const QUEUE_BATCHES: usize = 256;
/// The largest batch. A larger one goes in parts, so the queue has a limit
/// in bytes too.
pub const BATCH_SAMPLES: usize = 512;
/// A sample can be this much later than the arrival of its batch.
const FUTURE_US: i64 = 1_000_000;
/// The rate limit of a stream: this multiple of its nominal rate, and this
/// time of samples at once (for example after a stall of the link).
const RATE_FACTOR: f64 = 1.25;
const BURST_S: f64 = 5.0;
/// The rate limit of a kind without a nominal rate, records per second.
const EVENT_RATE_HZ: f64 = 20.0;
/// The time over which the station measures the rate.
const RATE_WINDOW_US: i64 = 2_000_000;

macro_rules! samples {
    ($($kind:ident($record:ty)),* $(,)?) => {
        /// Samples of one kind with their time on the sensor clock.
        #[derive(Clone, Debug, PartialEq)]
        pub enum Samples {
            $($kind(Vec<Timed<$record>>)),*
        }

        impl Samples {
            pub fn supports(kind: StreamKind) -> bool {
                matches!(kind, $(StreamKind::$kind)|*)
            }

            pub fn kind(&self) -> StreamKind {
                match self { $(Self::$kind(_) => StreamKind::$kind),* }
            }

            pub fn len(&self) -> usize {
                match self { $(Self::$kind(rows) => rows.len()),* }
            }

            /// The time of the first and of the last sample.
            pub fn span(&self) -> Option<(i64, i64)> {
                match self {
                    $(Self::$kind(rows) => Some((rows.first()?.t_us, rows.last()?.t_us))),*
                }
            }

            /// Changes the time of each sample.
            pub fn map_times(&mut self, map: impl Fn(i64) -> i64) {
                match self {
                    $(Self::$kind(rows) => rows.iter_mut().for_each(|row| row.t_us = map(row.t_us))),*
                }
            }

            /// Keeps the samples whose time `keep` accepts, with each
            /// value finite. Returns the number of the other samples.
            fn retain(&mut self, mut keep: impl FnMut(i64) -> bool) -> u64 {
                let before = self.len();
                match self {
                    $(Self::$kind(rows) => {
                        rows.retain(|row| row.record.is_finite() && keep(row.t_us));
                    }),*
                }
                (before - self.len()) as u64
            }

            /// Takes the samples from `at` on.
            fn split_off(&mut self, at: usize) -> Self {
                match self { $(Self::$kind(rows) => Self::$kind(rows.split_off(at))),* }
            }
        }
    };
}

samples!(
    HrBpm(HrBpmRecord),
    HrRr(HrRrRecord),
    Imu(ImuRecord),
    Resp(RespRecord),
    RespRate(RespRateRecord),
    TriggerForce(TriggerForceRecord),
    Ecg(EcgRecord),
);

/// A value that is not finite has no use in a lane or in a metric.
trait Finite {
    fn is_finite(&self) -> bool {
        true
    }
}
impl Finite for HrBpmRecord {}
impl Finite for ImuRecord {}
impl Finite for EcgRecord {}
impl Finite for HrRrRecord {
    fn is_finite(&self) -> bool {
        self.rr_ms.is_finite()
    }
}
impl Finite for RespRecord {
    fn is_finite(&self) -> bool {
        self.value.is_finite()
    }
}
impl Finite for RespRateRecord {
    fn is_finite(&self) -> bool {
        self.per_min.is_finite()
    }
}
impl Finite for TriggerForceRecord {
    fn is_finite(&self) -> bool {
        self.force_n.is_finite()
    }
}

/// The clock model at one batch, for `stream.clock_json` (docs/16 §4.4).
/// Its session times are times of the sensor clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BatchClock {
    pub segment: ClockSegment,
    pub stats: ClockStats,
}

/// Some samples of one stream.
#[derive(Clone, Debug)]
pub struct SensorBatch {
    /// The number of the first sample in the stream. Lost, refused and
    /// dropped samples have numbers too, so a jump shows each loss.
    pub first: u64,
    pub samples: Arc<Samples>,
    pub clock: BatchClock,
}

/// One stream of an open device. The thread of the device puts batches in,
/// the session actor takes them.
pub struct SensorStream {
    /// The device id, for the stored stream. It goes in no log line.
    pub device: Arc<str>,
    pub device_name: String,
    /// The number of the device in the live frames.
    pub number: u64,
    /// The factor of each value to the unit of its channel.
    pub factors: Vec<f64>,
    pub firmware: Option<String>,
    pub transport: &'static str,
    pub spec: StreamSpec,
    queue: ArrayQueue<SensorBatch>,
    /// The number of the next sample and the time of the last one. They
    /// stay after a reconnect. Only the thread of the device writes them.
    next: AtomicU64,
    last_us: AtomicI64,
    received: AtomicU64,
    lost: AtomicU64,
    refused: AtomicU64,
    dropped_batches: AtomicU64,
    dropped_samples: AtomicU64,
    /// The measured rate in mHz; `u64::MAX` before the first window.
    rate_mhz: AtomicU64,
}

impl SensorStream {
    pub(super) fn new(
        device: Arc<str>,
        number: u64,
        transport: &'static str,
        info: &super::SensorInfo,
        spec: StreamSpec,
    ) -> Self {
        Self {
            device,
            device_name: info.name.clone(),
            number,
            // `StreamSpec::check` refused a stream without its scales.
            factors: super::live::factors(&spec).unwrap_or_default(),
            firmware: info.firmware.clone(),
            transport,
            spec,
            queue: ArrayQueue::new(QUEUE_BATCHES),
            next: AtomicU64::new(0),
            last_us: AtomicI64::new(i64::MIN),
            received: AtomicU64::new(0),
            lost: AtomicU64::new(0),
            refused: AtomicU64::new(0),
            dropped_batches: AtomicU64::new(0),
            dropped_samples: AtomicU64::new(0),
            rate_mhz: AtomicU64::new(u64::MAX),
        }
    }

    /// The oldest batch, for the session actor.
    pub fn pop(&self) -> Option<SensorBatch> {
        self.queue.pop()
    }

    /// The device is closed: it has no rate now.
    pub(super) fn closed(&self) {
        self.rate_mhz.store(u64::MAX, Ordering::Relaxed);
    }

    fn put(&self, batch: SensorBatch) {
        // A full queue drops its oldest batch (FR-SEN-001).
        if let Some(oldest) = self.queue.force_push(batch) {
            self.dropped_batches.fetch_add(1, Ordering::Relaxed);
            self.dropped_samples
                .fetch_add(oldest.samples.len() as u64, Ordering::Relaxed);
        }
    }

    /// The counters. The number of records of a physiological event kind
    /// is a measured value (RR intervals give the heart rate), so only the
    /// owner gets it (`all`, FR-SEN-040).
    pub fn counters(&self, all: bool) -> Value {
        let shown = all || !self.spec.kind.is_physiology();
        let rate = self.rate_mhz.load(Ordering::Relaxed);
        json!({
            "kind": self.spec.kind.id(),
            "received": shown.then(|| self.received.load(Ordering::Relaxed)),
            "lost": shown.then(|| self.lost.load(Ordering::Relaxed)),
            "refused": shown.then(|| self.refused.load(Ordering::Relaxed)),
            "dropped_batches": self.dropped_batches.load(Ordering::Relaxed),
            "dropped_samples": shown.then(|| self.dropped_samples.load(Ordering::Relaxed)),
            "measured_rate_hz": (shown && rate != u64::MAX).then_some(rate as f64 / 1e3),
        })
    }

    #[cfg(test)]
    pub fn waiting(&self) -> usize {
        self.queue.len()
    }
}

/// The side of the device thread: checks the samples, numbers them and
/// limits their rate.
pub(super) struct Intake {
    pub stream: Arc<SensorStream>,
    clock: StreamClock,
    /// Samples that the rate limit permits now, and the time of its last
    /// update.
    budget: f64,
    budget_at_us: i64,
    window: (i64, u64),
}

impl Intake {
    pub fn new(stream: Arc<SensorStream>) -> Self {
        let budget = Self::limit(&stream) * BURST_S;
        Self {
            stream,
            clock: StreamClock::default(),
            budget,
            budget_at_us: i64::MIN,
            window: (i64::MIN, 0),
        }
    }

    fn limit(stream: &SensorStream) -> f64 {
        stream.spec.rate_hz.unwrap_or(EVENT_RATE_HZ) * RATE_FACTOR
    }

    pub fn lost(&mut self, count: u64) {
        self.stream.next.fetch_add(count, Ordering::Relaxed);
        self.stream.lost.fetch_add(count, Ordering::Relaxed);
    }

    /// The device has a new clock model.
    pub fn new_clock(&mut self) {
        self.clock = StreamClock::default();
    }

    /// Takes the samples of one frame with times of the device clock.
    pub fn push_frame(
        &mut self,
        mut samples: Samples,
        clock: &SensorClock,
        arrival_us: i64,
        now_us: i64,
    ) {
        let Some((first, last)) = samples.span() else {
            return;
        };
        let device = |t_us: i64| u64::try_from(t_us).unwrap_or(0);
        let segment = self
            .clock
            .frame(clock, device(first), device(last), arrival_us);
        let Some(segment) = segment else {
            // The driver did not give the arrival of the frame.
            return self.refuse(samples.len() as u64);
        };
        samples.map_times(|t_us| segment.time_us(clock.device_us(device(t_us))));
        let stats = clock.stats();
        self.push(samples, BatchClock { segment, stats }, now_us);
    }

    fn refuse(&self, count: u64) {
        self.stream.refused.fetch_add(count, Ordering::Relaxed);
        self.stream.next.fetch_add(count, Ordering::Relaxed);
    }

    /// Takes samples with times of the sensor clock.
    pub fn push(&mut self, mut samples: Samples, clock: BatchClock, now_us: i64) {
        let stream = Arc::clone(&self.stream);
        let limit = Self::limit(&stream);
        let since_s = now_us.saturating_sub(self.budget_at_us).max(0) as f64 / 1e6;
        self.budget_at_us = now_us;
        self.budget = (self.budget + since_s * limit).min(limit * BURST_S);
        let wrong_kind = samples.kind() != stream.spec.kind;
        let (mut last_us, mut budget) = (stream.last_us.load(Ordering::Relaxed), self.budget);
        let refused = samples.retain(|t_us| {
            // The times of a stream never go back (FR-SEN-003).
            let good =
                !wrong_kind && t_us >= last_us && t_us <= now_us + FUTURE_US && budget >= 1.0;
            if good {
                last_us = t_us;
                budget -= 1.0;
            }
            good
        });
        stream.last_us.store(last_us, Ordering::Relaxed);
        self.budget = budget;
        let count = samples.len() as u64;
        stream.received.fetch_add(count, Ordering::Relaxed);
        self.measure(now_us, count);
        if refused > 0 {
            // The refused samples can be anywhere in the batch: the jump
            // of the numbers comes before it.
            self.refuse(refused);
        }
        let mut rest = (count > 0).then_some(samples);
        while let Some(mut part) = rest.take() {
            if part.len() > BATCH_SAMPLES {
                rest = Some(part.split_off(BATCH_SAMPLES));
            }
            let first = stream.next.fetch_add(part.len() as u64, Ordering::Relaxed);
            stream.put(SensorBatch {
                first,
                samples: Arc::new(part),
                clock,
            });
        }
    }

    fn measure(&mut self, now_us: i64, count: u64) {
        let (start_us, sum) = self.window;
        if start_us == i64::MIN {
            self.window = (now_us, 0);
            return;
        }
        let (sum, span) = (sum + count, now_us - start_us);
        if span < RATE_WINDOW_US {
            self.window.1 = sum;
            return;
        }
        let rate = sum as f64 * 1e9 / span as f64;
        self.stream.rate_mhz.store(rate as u64, Ordering::Relaxed);
        self.window = (now_us, 0);
    }
}
