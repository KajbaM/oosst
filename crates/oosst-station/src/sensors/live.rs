//! The live frames of a sensor stream (FR-SEN-005, docs/17 §3.5.4).
//!
//! A frame has the values in the units of the channel table (docs/18 §1
//! X1). A stream that is faster than `sensors.live_max_hz` gives the
//! smallest and the largest value of each interval. The storage has all
//! samples (A9).

use super::{Samples, SensorBatch, SensorStream, StreamSpec};
use crate::protocol::{SENSOR_CHANNELS, SENSOR_HEADER_BYTES, SENSOR_VERSION};
use oosst_core::stream::{
    EcgRecord, HrBpmRecord, HrRrRecord, ImuRecord, RespRateRecord, RespRecord, Scale, StreamKind,
    TriggerForceRecord,
};

/// Most records in one frame.
const FRAME_RECORDS: usize = 512;
/// Most values in one record.
const VALUES: usize = 6;

/// The values of a record in the order of the channel table, as stored.
fn values(stored: &[f64]) -> [f64; VALUES] {
    let mut values = [0.0; VALUES];
    for (value, stored) in values.iter_mut().zip(stored) {
        *value = *stored;
    }
    values
}

trait Values {
    fn values(&self) -> [f64; VALUES];
}
impl Values for HrBpmRecord {
    fn values(&self) -> [f64; VALUES] {
        values(&[self.bpm.into(), self.flags.into()])
    }
}
impl Values for HrRrRecord {
    fn values(&self) -> [f64; VALUES] {
        values(&[self.rr_ms.into()])
    }
}
impl Values for ImuRecord {
    fn values(&self) -> [f64; VALUES] {
        let ([ax, ay, az], [gx, gy, gz]) = (self.acc, self.gyro);
        [ax, ay, az, gx, gy, gz].map(f64::from)
    }
}
impl Values for RespRecord {
    fn values(&self) -> [f64; VALUES] {
        values(&[self.value.into()])
    }
}
impl Values for RespRateRecord {
    fn values(&self) -> [f64; VALUES] {
        values(&[self.per_min.into(), self.flags.into()])
    }
}
impl Values for TriggerForceRecord {
    fn values(&self) -> [f64; VALUES] {
        values(&[self.force_n.into()])
    }
}
impl Values for EcgRecord {
    fn values(&self) -> [f64; VALUES] {
        values(&[self.microvolts.into()])
    }
}

fn each(samples: &Samples, mut take: impl FnMut(i64, [f64; VALUES])) {
    macro_rules! rows {
        ($($kind:ident),*) => {
            match samples {
                $(Samples::$kind(rows) => {
                    rows.iter().for_each(|row| take(row.t_us, row.record.values()));
                })*
            }
        };
    }
    rows!(HrBpm, HrRr, Imu, Resp, RespRate, TriggerForce, Ecg);
}

/// The factor of each value to its unit, or the missing key of
/// `meta_json`. The padding of a record is not a value.
pub(super) fn factors(spec: &StreamSpec) -> Result<Vec<f64>, &'static str> {
    let channels = spec.kind.channels().iter();
    let values = channels.filter(|channel| !channel.tags.contains(&"padding"));
    values
        .map(|channel| {
            let key = match channel.scale {
                Scale::PerMetaLsb { key } => key,
                Scale::Identity | Scale::Fixed { .. } => "",
            };
            let lsb = spec.meta.get(key).and_then(serde_json::Value::as_f64);
            channel.scale.apply(1.0, lsb).ok_or(key)
        })
        .collect()
}

/// One interval of the reduced view.
struct Interval {
    index: i64,
    min: [f32; VALUES],
    max: [f32; VALUES],
}

/// The live view of one stream.
#[derive(Default)]
pub struct LiveStream {
    interval: Option<Interval>,
    /// The length of the intervals, µs; 0 for a view with all samples.
    interval_us: i64,
    /// Samples that are lost since the last frame.
    lost: u64,
    records: Vec<u8>,
    count: u16,
    last_us: i64,
}

/// A frame without its sequence number, and the time of its last record.
pub struct LiveFrame {
    pub kind: StreamKind,
    pub channel: &'static str,
    pub t_us: i64,
    pub bytes: Vec<u8>,
}

impl LiveStream {
    /// Takes a batch and gives the frames that are full. `offset_us` gives
    /// session time, and `lost` is the loss before the batch.
    pub fn add(
        &mut self,
        stream: &SensorStream,
        batch: &SensorBatch,
        (offset_us, lost): (i64, u64),
        live_max_hz: u32,
        mut send: impl FnMut(LiveFrame),
    ) {
        self.lost += lost;
        let factors = &stream.factors;
        let limit = f64::from(live_max_hz.max(1));
        let reduced = stream.spec.rate_hz.is_some_and(|rate| rate > limit);
        let interval_us = if reduced { (1e6 / limit) as i64 } else { 0 };
        if interval_us != self.interval_us {
            // The setting changed: a frame has one mode.
            self.take(stream).into_iter().for_each(&mut send);
            self.interval = None;
            self.interval_us = interval_us;
        }
        each(&batch.samples, |t_us, stored| {
            let t_us = t_us - offset_us;
            let mut values = [0.0_f32; VALUES];
            for ((value, stored), factor) in values.iter_mut().zip(stored).zip(factors) {
                *value = (stored * factor) as f32;
            }
            if reduced {
                self.reduce(t_us, &values, factors.len());
            } else {
                self.put(t_us, &[&values[..factors.len()]]);
            }
            if usize::from(self.count) >= FRAME_RECORDS {
                self.take(stream).into_iter().for_each(&mut send);
            }
        });
    }

    fn reduce(&mut self, t_us: i64, values: &[f32; VALUES], len: usize) {
        let index = t_us.div_euclid(self.interval_us);
        match &mut self.interval {
            Some(open) if open.index == index => {
                for (k, value) in values.iter().enumerate() {
                    open.min[k] = open.min[k].min(*value);
                    open.max[k] = open.max[k].max(*value);
                }
            }
            open => {
                let done = open.replace(Interval {
                    index,
                    min: *values,
                    max: *values,
                });
                if let Some(done) = done {
                    let start_us = done.index * self.interval_us;
                    self.put(start_us, &[&done.min[..len], &done.max[..len]]);
                }
            }
        }
    }

    fn put(&mut self, t_us: i64, values: &[&[f32]]) {
        self.records.extend_from_slice(&t_us.to_le_bytes());
        for value in values.iter().copied().flatten() {
            self.records.extend_from_slice(&value.to_le_bytes());
        }
        self.count += 1;
        self.last_us = t_us;
    }

    /// The frame with the records that wait, if there are some.
    pub fn take(&mut self, stream: &SensorStream) -> Option<LiveFrame> {
        if self.count == 0 {
            return None;
        }
        let kind = stream.spec.kind;
        let (_, channel, code) = *SENSOR_CHANNELS.iter().find(|row| row.0 == kind)?;
        let mut bytes = Vec::with_capacity(SENSOR_HEADER_BYTES + self.records.len());
        bytes.extend_from_slice(&[code, SENSOR_VERSION]);
        bytes.extend_from_slice(&self.count.to_le_bytes());
        // The hub writes the sequence number.
        bytes.extend_from_slice(&[0; 8]);
        let source = u8::try_from(stream.number).unwrap_or(u8::MAX);
        bytes.extend_from_slice(&[u8::from(self.interval_us > 0), source, 0, 0]);
        let lost = u32::try_from(self.lost).unwrap_or(u32::MAX);
        bytes.extend_from_slice(&lost.to_le_bytes());
        bytes.append(&mut self.records);
        (self.count, self.lost) = (0, 0);
        Some(LiveFrame {
            kind,
            channel,
            t_us: self.last_us,
            bytes,
        })
    }

    /// A new session has a new clock.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
