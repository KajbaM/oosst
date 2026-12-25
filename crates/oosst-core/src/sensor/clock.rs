//! Clock model of a sensor (FR-SEN-003, docs/18 §3).
//!
//! [`SensorClock`] maps the time of a device clock to the session clock
//! from (device time, session time) pairs. The method depends on the pairs:
//!
//! - `round_trip`: the device answers time requests of the station.
//! - `arrival_envelope`: only the arrival of the frames is known. The
//!   smallest delay of the link stays as an unknown constant.
//! - `arrival`: the device has no clock. The time is the arrival time minus
//!   a constant ([`SensorClock::without_device_time`]).
//!
//! [`StreamClock`] gives the times of one stream, which never go back.
//! [`ClockLog`] keeps the segments for `stream.clock_json`.
//!
//! The work for a frame is constant. One time each second, or for each
//! answer, the model fits its line to at most [`MAX_PAIRS`] pairs. A station
//! that reads several frames at once gives all their arrivals to the clock
//! before it maps the first one: a burst then does no harm.
//!
//! Time is injected (A1, A7): the caller passes session times in µs.

mod fit;
mod stream;
#[cfg(test)]
mod tests;

pub use stream::{ClockLog, ClockSegment, StreamClock};

use fit::{Limit, Line};
use serde::Serialize;
use std::collections::VecDeque;

/// Length of the window of the fit.
pub const WINDOW_US: i64 = 60_000_000;
/// The newest pairs stay in the window when they are older than
/// [`WINDOW_US`]. So the drift stays known over a pause of the data.
const MIN_PAIRS: usize = 10;
/// Most pairs in a window: one for each second and some more at the start.
const MAX_PAIRS: usize = 64;
/// One pair for each second goes into the fit of the arrivals: the frame
/// with the smallest delay.
const BUCKET_US: i64 = 1_000_000;
/// A new line replaces the line in use when the times differ by more than
/// this, now or in [`AHEAD_US`]. Smaller changes are noise.
const TOLERANCE_US: i64 = 200;
const AHEAD_US: i64 = 10_000_000;
/// A frame that is more than this away from the line shows a jump of the
/// device clock.
const JUMP_US: i64 = 50_000;
/// Late frames show a jump only when their delay stays for this time.
const LATE_US: i64 = 1_000_000;
const LATE_FRAMES: u32 = 5;
/// A device clock that goes back by more than this started again. Frames of
/// two streams can go back by less.
const BACK_US: i64 = 2_000_000;
/// The device time wraps here when the firmware uses a 32-bit timer.
const WRAP_US: i64 = 1 << 32;
/// Largest delay of a frame after a wrap.
const WRAP_DELAY_US: i64 = 5_000_000;
/// A sample is not later than the arrival of its frame and this time. A
/// device can give the time of the last sample a little wrong, because it
/// calculates this time from the nominal rate.
const FUTURE_US: i64 = 10_000;
/// The arrivals do not correct a line from an answer that is newer than
/// this.
const ANSWER_VALID_US: i64 = 3_000_000;
/// An answer that needs more time has no value for the offset.
const MAX_ROUND_TRIP_US: i64 = 1_000_000;

/// How the model gets the offset between the clocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockMethod {
    RoundTrip,
    ArrivalEnvelope,
    #[default]
    Arrival,
}

/// Quality class of the times. An analyzer declares the class that it needs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockQuality {
    /// The residual and the error of the offset are 2 ms or less.
    Fine,
    /// The residual and the error of the offset are 10 ms or less.
    Medium,
    #[default]
    Coarse,
}

impl ClockQuality {
    /// A value near a limit must not change the class each second, so a
    /// better class needs a value of 80 % of its limit.
    fn of(residual_us: Option<i64>, error_us: Option<i64>, before: Self) -> Self {
        let (Some(residual), Some(error)) = (residual_us, error_us) else {
            return Self::Coarse;
        };
        let worst = residual.max(error);
        let limit = |class: Self, us: i64| if class < before { us * 4 / 5 } else { us };
        if worst <= limit(Self::Fine, 2_000) {
            Self::Fine
        } else if worst <= limit(Self::Medium, 10_000) {
            Self::Medium
        } else {
            Self::Coarse
        }
    }
}

/// State of the model for the device card, the diagnostics and
/// `stream.clock_json`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct ClockStats {
    pub method: ClockMethod,
    pub quality: ClockQuality,
    /// Session time minus device time at the newest pair.
    pub offset_us: i64,
    /// A positive value is a fast device clock.
    pub drift_ppm: f64,
    /// Median absolute deviation of the pairs; `None` before 3 pairs.
    pub residual_us: Option<i64>,
    /// Largest error of the constant part of the offset: half of the
    /// smallest round trip. `None` when the method cannot know it.
    pub offset_error_us: Option<i64>,
    /// New starts of the model: the device started again, its clock jumped,
    /// or its drift is above 500 ppm.
    pub restarts: u64,
    /// Answers that the model did not use: the times are not possible or
    /// the round trip was longer than 1 s.
    pub refused_answers: u64,
}

/// One time request with its answer. The session times are the times before
/// the request goes out and after the answer is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoundTrip {
    pub sent_us: i64,
    pub dev_received_us: u64,
    pub dev_sent_us: u64,
    pub received_us: i64,
}

/// A device time (without wraps) and a session time.
#[derive(Clone, Copy, Debug)]
struct Pair {
    dev_us: i64,
    host_us: i64,
}

/// The arrivals of one second.
#[derive(Clone, Copy, Debug)]
struct Bucket {
    index: i64,
    /// The frame with the smallest delay.
    lowest: Pair,
    /// The first frame: a typical delay, for the residual.
    typical: Pair,
}

#[derive(Clone, Copy, Debug)]
struct Exchange {
    request: Pair,
    answer: Pair,
}

impl Exchange {
    fn error_us(&self) -> i64 {
        let device = self.answer.dev_us - self.request.dev_us;
        (self.answer.host_us - self.request.host_us - device) / 2
    }
}

/// Frames that are all later than the line permits.
#[derive(Clone, Copy, Debug)]
struct Late {
    since_us: i64,
    frames: u32,
    /// Delay of the first frame.
    first_us: i64,
    lowest: Pair,
    lowest_us: i64,
}

/// Clock model of one device (FR-SEN-003).
#[derive(Clone, Debug, Default)]
pub struct SensorClock {
    line: Option<ClockSegment>,
    version: u64,
    stats: ClockStats,
    has_device_time: bool,
    /// Newest device time and its session time.
    newest: Option<Pair>,
    wrapped_us: i64,
    /// First pair after the last start of the model.
    started_us: i64,
    buckets: VecDeque<Bucket>,
    exchanges: VecDeque<Exchange>,
    late: Option<Late>,
}

impl SensorClock {
    /// The clock of a device that sends its time.
    #[must_use]
    pub fn new() -> Self {
        Self {
            has_device_time: true,
            stats: ClockStats {
                method: ClockMethod::ArrivalEnvelope,
                ..ClockStats::default()
            },
            buckets: VecDeque::with_capacity(MAX_PAIRS + 1),
            exchanges: VecDeque::with_capacity(MAX_PAIRS + 1),
            ..Self::default()
        }
    }

    /// The clock of a device that does not send a time. Use the arrival
    /// time as the device time. `latency_us` is the setting
    /// `sensors.arrival_latency_ms`.
    #[must_use]
    pub fn without_device_time(latency_us: i64) -> Self {
        let offset_us = latency_us.saturating_neg();
        Self {
            line: Some(ClockSegment {
                t_dev_us: 0,
                t_us: offset_us,
                drift_ppm: 0.0,
                quality: ClockQuality::Coarse,
            }),
            stats: ClockStats {
                offset_us,
                ..ClockStats::default()
            },
            ..Self::default()
        }
    }

    #[must_use]
    pub fn stats(&self) -> ClockStats {
        self.stats
    }

    /// The line of the model, on the device time without wraps.
    fn line(&self) -> Option<&ClockSegment> {
        self.line.as_ref()
    }

    fn version(&self) -> u64 {
        self.version
    }

    /// The device time without the wraps of a 32-bit timer.
    #[must_use]
    pub fn device_us(&self, t_dev_us: u64) -> i64 {
        // Far below the end of i64, so a difference does not overflow.
        let time = i64::try_from(t_dev_us)
            .unwrap_or(i64::MAX)
            .min(i64::MAX / 4)
            + self.wrapped_us;
        match self.newest {
            // A sample from before the wrap in a frame that came after it.
            Some(newest) if self.wrapped_us > 0 && time - newest.dev_us > WRAP_US / 2 => {
                time - WRAP_US
            }
            _ => time,
        }
    }

    /// Adds the arrival of a frame. `last_dev_us` is the device time of the
    /// **last** sample of the frame, because the device sends the frame
    /// after this sample.
    pub fn arrival(&mut self, last_dev_us: u64, arrival_us: i64) {
        if !self.has_device_time {
            return;
        }
        let pair = Pair {
            dev_us: self.unwrap(last_dev_us, arrival_us),
            host_us: arrival_us,
        };
        let Some(line) = self.line else {
            self.start(pair);
            return;
        };
        let delay_us = delay(&line, pair);
        let answered = self.exchanges.back().is_some_and(|exchange| {
            arrival_us.saturating_sub(exchange.answer.host_us) <= ANSWER_VALID_US
        });
        let back = self
            .newest
            .is_some_and(|newest| pair.dev_us < newest.dev_us.saturating_sub(BACK_US));
        let running_us = arrival_us.saturating_sub(self.started_us);
        // In the first seconds the line comes from few frames that can all
        // be late, so an early frame is not a jump.
        let early = if answered {
            delay_us < -BACK_US
        } else {
            delay_us < -JUMP_US && running_us >= MIN_PAIRS as i64 * BUCKET_US
        };
        if back || early {
            self.restart(pair);
            return;
        }
        self.see(pair);
        if answered {
            self.late = None;
        } else if let Some(lowest) = self.late_for_long(pair, delay_us) {
            self.restart(lowest);
            return;
        }
        self.add_to_bucket(pair);
        if let (true, Some(mut line)) = (self.exchanges.is_empty(), self.line) {
            // The line must be below each arrival.
            let delay_us = delay(&line, pair);
            if delay_us < -TOLERANCE_US {
                line.t_us = line.t_us.saturating_add(delay_us);
                self.set_line(line);
            }
        }
    }

    /// Adds a time request with its answer.
    pub fn round_trip(&mut self, trip: RoundTrip) {
        if !self.has_device_time {
            return;
        }
        let answer = Pair {
            dev_us: self.unwrap(trip.dev_sent_us, trip.received_us),
            host_us: trip.received_us,
        };
        let request = Pair {
            dev_us: self.device_us(trip.dev_received_us),
            host_us: trip.sent_us,
        };
        let device_us = answer.dev_us - request.dev_us;
        let trip_us = answer.host_us.saturating_sub(request.host_us);
        // The clocks differ by 500 ppm or less, so the device cannot need
        // more time than the round trip.
        if device_us < 0 || !(device_us..=device_us + MAX_ROUND_TRIP_US).contains(&trip_us) {
            self.stats.refused_answers += 1;
            return;
        }
        if self.line.is_none() {
            self.started_us = answer.host_us;
        }
        let exchange = Exchange { request, answer };
        let old = |e: &Exchange| answer.host_us.saturating_sub(e.answer.host_us) > WINDOW_US;
        while self.exchanges.len() >= MAX_PAIRS
            || (self.exchanges.len() >= MIN_PAIRS && self.exchanges.front().is_some_and(old))
        {
            self.exchanges.pop_front();
        }
        self.exchanges.push_back(exchange);
        // Keep the newest answers that one line can explain.
        let mut dropped = false;
        let fit = loop {
            if let Some(fit) = self.fit_exchanges(answer.dev_us) {
                break fit;
            }
            if self.exchanges.pop_front().is_none() {
                return;
            }
            dropped = true;
        };
        if dropped {
            self.stats.restarts += 1;
            self.buckets.clear();
            self.started_us = answer.host_us;
            self.newest = Some(answer);
        } else {
            self.see(answer);
        }
        self.late = None;
        self.stats.method = ClockMethod::RoundTrip;
        self.stats.offset_error_us = self.exchanges.iter().map(Exchange::error_us).min();
        self.use_fit(fit, answer, |clock, line| {
            clock
                .exchanges
                .iter()
                .map(|e| (delay(line, e.request) + delay(line, e.answer)) / 2)
                .collect()
        });
    }

    fn fit_exchanges(&self, now_us: i64) -> Option<Line> {
        let base = self.exchanges.back()?.answer;
        let base = Pair {
            dev_us: now_us,
            host_us: base.host_us,
        };
        let limits = |pair: fn(&Exchange) -> Pair| -> Vec<Limit> {
            self.exchanges
                .iter()
                .map(|exchange| limit(pair(exchange), base))
                .collect()
        };
        fit::between(&limits(|e| e.request), &limits(|e| e.answer))
    }

    /// The device time without wraps. A 32-bit timer wrapped when the time
    /// fell by more than half of its range and the line expects the wrap.
    fn unwrap(&mut self, raw: u64, host_us: i64) -> i64 {
        let time = self.device_us(raw);
        if let (Some(newest), Some(line)) = (self.newest, self.line) {
            let dev_us = time + WRAP_US;
            let delay_us = delay(&line, Pair { dev_us, host_us });
            if newest.dev_us - time > WRAP_US / 2 && (-JUMP_US..=WRAP_DELAY_US).contains(&delay_us)
            {
                self.wrapped_us += WRAP_US;
                return dev_us;
            }
        }
        time
    }

    fn see(&mut self, pair: Pair) {
        if self.newest.is_none_or(|newest| pair.dev_us > newest.dev_us) {
            self.newest = Some(pair);
        }
    }

    /// True when frames came for a full window and the device gave no
    /// answer. The arrivals then give the line. A pause without frames does
    /// not count.
    fn answers_stopped(&self, now_us: i64) -> bool {
        match (self.exchanges.back(), self.buckets.front()) {
            (Some(exchange), Some(first)) => {
                first.lowest.host_us > exchange.answer.host_us
                    && now_us.saturating_sub(first.lowest.host_us) >= WINDOW_US * 9 / 10
            }
            _ => false,
        }
    }

    /// The pair with the smallest delay of a run of late frames, when the
    /// run is long enough for a jump. A queue that empties has a delay that
    /// falls, so the run starts again.
    fn late_for_long(&mut self, pair: Pair, delay_us: i64) -> Option<Pair> {
        if delay_us <= JUMP_US {
            self.late = None;
            return None;
        }
        match &mut self.late {
            Some(late) if delay_us >= late.first_us - JUMP_US / 2 => {
                late.frames = late.frames.saturating_add(1);
                if delay_us < late.lowest_us {
                    late.lowest_us = delay_us;
                    late.lowest = pair;
                }
                (late.frames >= LATE_FRAMES
                    && pair.host_us.saturating_sub(late.since_us) >= LATE_US)
                    .then_some(late.lowest)
            }
            late => {
                *late = Some(Late {
                    since_us: pair.host_us,
                    frames: 1,
                    first_us: delay_us,
                    lowest: pair,
                    lowest_us: delay_us,
                });
                None
            }
        }
    }

    fn restart(&mut self, pair: Pair) {
        self.stats.restarts += 1;
        // A device that started again also starts its 32-bit timer again.
        let wrapped_us = std::mem::take(&mut self.wrapped_us);
        self.start(Pair {
            dev_us: if pair.dev_us >= wrapped_us {
                pair.dev_us - wrapped_us
            } else {
                pair.dev_us
            },
            ..pair
        });
    }

    fn start(&mut self, pair: Pair) {
        self.buckets.clear();
        self.exchanges.clear();
        self.late = None;
        self.newest = Some(pair);
        self.started_us = pair.host_us;
        self.stats.method = ClockMethod::ArrivalEnvelope;
        self.stats.residual_us = None;
        self.stats.offset_error_us = None;
        self.set_line(ClockSegment {
            t_dev_us: pair.dev_us,
            t_us: pair.host_us,
            // The crystal of the device is the same as before.
            drift_ppm: self.line.map_or(0.0, |line| line.drift_ppm),
            quality: ClockQuality::Coarse,
        });
        self.add_to_bucket(pair);
    }

    fn add_to_bucket(&mut self, pair: Pair) {
        let index = pair.host_us.div_euclid(BUCKET_US);
        if let (Some(bucket), Some(line)) = (self.buckets.back_mut(), &self.line) {
            if index <= bucket.index {
                if delay(line, pair) < delay(line, bucket.lowest) {
                    bucket.lowest = pair;
                }
                return;
            }
            if self.answers_stopped(pair.host_us) {
                self.exchanges.clear();
                self.stats.method = ClockMethod::ArrivalEnvelope;
                self.stats.offset_error_us = None;
            }
            if self.exchanges.is_empty() {
                self.fit_arrivals(pair);
            }
        }
        let oldest = index.saturating_sub(WINDOW_US / BUCKET_US);
        while self.buckets.len() >= MAX_PAIRS
            || (self.buckets.len() > MIN_PAIRS
                && self.buckets.front().is_some_and(|b| b.index < oldest))
        {
            self.buckets.pop_front();
        }
        self.buckets.push_back(Bucket {
            index,
            lowest: pair,
            typical: pair,
        });
    }

    fn fit_arrivals(&mut self, now: Pair) {
        let limits: Vec<Limit> = self.buckets.iter().map(|b| limit(b.lowest, now)).collect();
        if let Some(fit) = fit::below(&limits) {
            self.use_fit(fit, now, |clock, line| {
                clock
                    .buckets
                    .iter()
                    .map(|b| delay(line, b.typical))
                    .collect()
            });
        }
    }

    /// Takes over a new fit at the pair `now`. The stored times do not
    /// change: [`StreamClock`] uses the line for the next frames only.
    fn use_fit(&mut self, fit: Line, now: Pair, delays: impl Fn(&Self, &ClockSegment) -> Vec<i64>) {
        let mut line = ClockSegment {
            t_dev_us: now.dev_us,
            t_us: now
                .host_us
                .saturating_add(libm::round(fit.offset_us) as i64),
            drift_ppm: (1.0 / (1.0 + fit.slope * 1e-6) - 1.0) * 1e6,
            quality: ClockQuality::Coarse,
        };
        self.stats.offset_us = line.t_us.saturating_sub(now.dev_us);
        self.stats.drift_ppm = line.drift_ppm;
        self.stats.residual_us = median_deviation(delays(self, &line));
        let before = self.line.map_or(ClockQuality::Coarse, |line| line.quality);
        line.quality = ClockQuality::of(self.stats.residual_us, self.stats.offset_error_us, before);
        self.stats.quality = line.quality;
        // The noise of the fit grows with the noise of the link.
        let tolerance = TOLERANCE_US.max(self.stats.residual_us.unwrap_or(0) / 20);
        let same = self.line.is_some_and(|old| {
            old.quality == line.quality
                && [now.dev_us, now.dev_us.saturating_add(AHEAD_US)]
                    .iter()
                    .all(|&dev_us| {
                        let step = old.time_us(dev_us).saturating_sub(line.time_us(dev_us));
                        step.saturating_abs() <= tolerance
                    })
        });
        if !same {
            self.set_line(line);
        }
    }

    fn set_line(&mut self, line: ClockSegment) {
        self.stats.quality = line.quality;
        if let Some(newest) = self.newest {
            self.stats.offset_us = line.time_us(newest.dev_us).saturating_sub(newest.dev_us);
        }
        self.stats.drift_ppm = line.drift_ppm;
        self.line = Some(line);
        self.version += 1;
    }
}

/// Session time of the pair minus the time that the line gives.
fn delay(line: &ClockSegment, pair: Pair) -> i64 {
    pair.host_us.saturating_sub(line.time_us(pair.dev_us))
}

fn limit(pair: Pair, base: Pair) -> Limit {
    let dev_us = pair.dev_us.saturating_sub(base.dev_us);
    Limit {
        x_s: dev_us as f64 * 1e-6,
        y_us: pair
            .host_us
            .saturating_sub(base.host_us)
            .saturating_sub(dev_us) as f64,
    }
}

fn median_deviation(mut values: Vec<i64>) -> Option<i64> {
    if values.len() < 3 {
        return None;
    }
    let median = |values: &mut Vec<i64>| {
        values.sort_unstable();
        values[values.len() / 2]
    };
    let middle = median(&mut values);
    for value in &mut values {
        *value = value.saturating_sub(middle).saturating_abs();
    }
    Some(median(&mut values))
}
