//! The clock of one stream of a sensor, and the record of its segments
//! (FR-SEN-003, docs/18 §3).

use super::{ClockQuality, ClockStats, SensorClock, FUTURE_US};
use serde::Serialize;

/// One part of the clock model of a stream. The part starts at the sample
/// with the device time `t_dev_us` and the session time `t_us`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ClockSegment {
    pub t_dev_us: i64,
    pub t_us: i64,
    /// Rate of the device clock in this part, ppm. A positive value is a
    /// fast device clock.
    pub drift_ppm: f64,
    pub quality: ClockQuality,
}

impl ClockSegment {
    /// The session time of the device time `t_dev_us`.
    #[must_use]
    pub fn time_us(&self, t_dev_us: i64) -> i64 {
        let device = t_dev_us.saturating_sub(self.t_dev_us) as f64;
        self.t_us
            .saturating_add(libm::round(device / (1.0 + self.drift_ppm * 1e-6)) as i64)
    }

    /// The device time of the session time `t_us` (A9).
    #[must_use]
    pub fn device_us(&self, t_us: i64) -> i64 {
        let session = t_us.saturating_sub(self.t_us) as f64;
        self.t_dev_us
            .saturating_add(libm::round(session * (1.0 + self.drift_ppm * 1e-6)) as i64)
    }
}

/// While the clock model corrects a time that was too late, the stream
/// runs with this rate until it is on the line again. So its times never go
/// back, and each time still has one device time.
const SLOW_RATE: f64 = 0.9;
/// Smallest rate in a frame. A frame that comes in a burst has less time
/// than its samples need.
const MIN_RATE: f64 = 1e-3;

/// The times of one stream of a sensor. A sensor has one [`SensorClock`],
/// and one `StreamClock` for each stream.
#[derive(Clone, Debug, Default)]
pub struct StreamClock {
    segment: Option<ClockSegment>,
    /// The version of the clock line that `segment` is on.
    on_line: Option<u64>,
    /// Device time and session time of the last sample.
    last: Option<(i64, i64)>,
}

impl StreamClock {
    /// The segment for the samples of one frame. `first_dev_us` and
    /// `last_dev_us` are the device times of its first and its last sample.
    /// Call [`SensorClock::arrival`] with the frame first. `None` before
    /// the first pair of the clock.
    ///
    /// The time of a sample is `segment.time_us(clock.device_us(t_dev))`. It
    /// is never before the time of a sample of an earlier call.
    pub fn frame(
        &mut self,
        clock: &SensorClock,
        first_dev_us: u64,
        last_dev_us: u64,
        arrival_us: i64,
    ) -> Option<ClockSegment> {
        let line = clock.line()?;
        let first = clock.device_us(first_dev_us);
        let last = clock.device_us(last_dev_us).max(first);
        let latest = arrival_us.saturating_add(FUTURE_US);
        let (want_first, want_last) = (line.time_us(first), line.time_us(last));
        let mut t_first = want_first;
        let mut t_last = want_last;
        if let Some((dev, t)) = self.last {
            let passed = first.saturating_sub(dev).max(0) as f64;
            t_first = t_first.max(t.saturating_add((passed * SLOW_RATE) as i64));
            let length = (last - first) as f64;
            t_last = t_last.max(t_first.saturating_add((length * SLOW_RATE) as i64));
            t_last = t_last.min(latest.max(t));
            t_first = t_first.min(t_last);
        } else {
            t_last = t_last.min(latest);
            t_first = t_first.min(t_last);
        }
        let on_line = (t_first, t_last) == (want_first, want_last);
        let segment = match self.segment {
            Some(segment) if on_line && self.on_line == Some(clock.version()) => segment,
            _ => ClockSegment {
                t_dev_us: first,
                t_us: t_first,
                drift_ppm: if on_line || last == first {
                    line.drift_ppm
                } else {
                    let length = (last - first) as f64;
                    let time = ((t_last - t_first) as f64).max(length * MIN_RATE);
                    (length / time - 1.0) * 1e6
                },
                quality: line.quality,
            },
        };
        self.on_line = on_line.then(|| clock.version());
        self.segment = Some(segment);
        // Two roundings can differ by 1 µs.
        let end = segment.time_us(last);
        self.last = Some((last, self.last.map_or(end, |(_, t)| end.max(t))));
        Some(segment)
    }
}

/// The clock segments of one recorded stream, for `stream.clock_json`
/// (docs/16 §4.4).
#[derive(Clone, Debug, Default)]
pub struct ClockLog {
    segments: Vec<ClockSegment>,
    merged: u64,
}

impl ClockLog {
    /// Most segments in the record. A clock that needs more is not usable
    /// for a precise metric; the record must not grow without a limit.
    pub const MAX_SEGMENTS: usize = 1024;

    /// Adds the segment of a frame. The same segment as before changes
    /// nothing. Returns true when the record changed.
    pub fn add(&mut self, segment: ClockSegment) -> bool {
        if self.segments.last() == Some(&segment) {
            return false;
        }
        if self.segments.len() == Self::MAX_SEGMENTS {
            // Join the part that starts nearest to the line before it.
            let step = |k: &usize| {
                let (before, part) = (&self.segments[k - 1], &self.segments[*k]);
                before
                    .time_us(part.t_dev_us)
                    .saturating_sub(part.t_us)
                    .saturating_abs()
            };
            if let Some(k) = (1..self.segments.len()).min_by_key(step) {
                let joined = self.segments.remove(k);
                let before = &mut self.segments[k - 1];
                before.quality = before.quality.max(joined.quality);
                self.merged += 1;
            }
        }
        self.segments.push(segment);
        true
    }

    #[must_use]
    pub fn segments(&self) -> &[ClockSegment] {
        &self.segments
    }

    /// The value of `stream.clock_json`. `quality` is the lowest class of
    /// all segments, so no part of the stream is worse. `segments_joined`
    /// counts the segments that the size limit removed.
    #[must_use]
    pub fn to_json(&self, stats: &ClockStats) -> serde_json::Value {
        let quality = self.segments.iter().map(|segment| segment.quality).max();
        serde_json::json!({
            "method": stats.method,
            "offset_us": stats.offset_us,
            "drift_ppm": stats.drift_ppm,
            "residual_us": stats.residual_us,
            "offset_known": stats.offset_error_us.is_some(),
            "offset_error_us": stats.offset_error_us,
            "quality": quality.unwrap_or(stats.quality),
            "restarts": stats.restarts,
            "segments": self.segments,
            "segments_joined": self.merged,
        })
    }
}
