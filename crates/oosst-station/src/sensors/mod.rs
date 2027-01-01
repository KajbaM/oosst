//! External sensors (docs/18 §2, §7; FR-SEN-001, FR-SEN-002).
//!
//! A transport (the simulator, later a serial port or a radio) implements
//! [`SensorAdapter`]. The [`Sensors`] manager opens each device that the
//! user selected on a thread of its own, tries again each second after a
//! loss, and takes a panic of the driver as a loss. The driver gives its
//! samples to a [`SensorSink`]. The sink puts them into one bounded queue for
//! each stream, and the session actor empties the queues on its tick. So a
//! sensor never waits for the actor, and it uses no capacity of the camera,
//! the audio or the commands (A4).
//!
//! The station opens nothing while `sensors.enabled` is false. No log line
//! and no diagnostics value has a device id or a name: an id can be a
//! hardware address (FR-SEN-006).

mod listing;
mod live;
mod manager;
mod queue;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tests_live;

pub use listing::{diagnostics, forget, readiness, reload, select, sources, transports};
pub use live::{LiveFrame, LiveStream};
#[cfg(test)]
pub use manager::Link;
pub use manager::{Selection, Sensors};
pub use queue::{BatchClock, Samples, SensorBatch, SensorStream};

use crate::sources::DeviceInfo;
use oosst_core::{
    sensor::clock::{RoundTrip, SensorClock},
    stream::StreamKind,
};
use queue::Intake;
use std::{
    sync::{
        atomic::{AtomicI64, Ordering},
        Arc, Condvar, Mutex, PoisonError,
    },
    time::{Duration, Instant},
};

/// The fastest stream that the station takes, in Hz. A sensor that declares
/// more is refused.
pub const MAX_RATE_HZ: f64 = 4_000.0;

/// A stream that a device declares.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamSpec {
    pub kind: StreamKind,
    /// The nominal rate; `None` for a kind with a time in each record.
    pub rate_hz: Option<f64>,
    /// Scales, range and calibration for `stream.meta_json`
    /// (docs/16 §4.4).
    pub meta: serde_json::Map<String, serde_json::Value>,
}

impl StreamSpec {
    /// Refuses a stream that the station cannot store.
    fn check(&self) -> Result<(), String> {
        let id = self.kind.id();
        let uniform = self.kind.layout() == oosst_core::stream::Layout::Uniform;
        match (uniform, self.rate_hz) {
            _ if !Samples::supports(self.kind) => Err(format!("{id} is not a sensor stream")),
            (true, None) => Err(format!("{id} has no rate")),
            (_, Some(rate)) if !(rate > 0.0 && rate <= MAX_RATE_HZ) => Err(format!(
                "{id} has the rate {rate} Hz; the station takes up to {MAX_RATE_HZ} Hz"
            )),
            _ => live::factors(self)
                .map(|_| ())
                .map_err(|key| format!("{id} has no scale `{key}`")),
        }
    }
}

/// A device that a transport finds without an open.
#[derive(Clone, Debug, PartialEq)]
pub struct FoundSensor {
    pub device: DeviceInfo,
    /// Empty when only an open device tells its streams.
    pub streams: Vec<StreamSpec>,
}

/// What an open device tells about itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SensorInfo {
    pub name: String,
    pub firmware: Option<String>,
    pub streams: Vec<StreamSpec>,
}

/// One transport of sensors. `discover` sends nothing to a device: a blind
/// open can disturb other equipment (FR-SEN-002).
pub trait SensorAdapter: Send + Sync {
    /// `simulator`, later `serial` or `ble`.
    fn transport(&self) -> &'static str;
    fn discover(&self) -> Result<Vec<FoundSensor>, String>;
    /// Opens the device `id`. The call can block: it runs on the thread of
    /// the device. An error text has no hardware address.
    fn open(&self, id: &str) -> Result<Box<dyn OpenSensor>, String>;
}

/// An open device. A drop closes it.
pub trait OpenSensor {
    fn info(&self) -> SensorInfo;
    /// Reads the device until [`SensorSink::wait`] tells to stop. `Err`
    /// gives the reason of a loss. A driver checks the stop request at
    /// least every 0.5 s, so the station closes the device within 1 s.
    fn run(&mut self, sink: &mut SensorSink) -> Result<(), String>;
}

/// The stop request of one device thread.
#[derive(Default)]
pub(crate) struct Stop {
    stopped: Mutex<bool>,
    changed: Condvar,
}

impl Stop {
    fn request(&self) {
        *self.stopped.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.changed.notify_all();
    }

    /// Waits up to `time`; true when the device must close.
    fn wait(&self, time: Duration) -> bool {
        let stopped = self.stopped.lock().unwrap_or_else(PoisonError::into_inner);
        *self
            .changed
            .wait_timeout_while(stopped, time, |stopped| !*stopped)
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }
}

/// The station side of an open device. Only the thread of the device uses
/// it.
pub struct SensorSink {
    stop: Arc<Stop>,
    origin: Instant,
    clock: SensorClock,
    /// The latency in µs that `clock` uses, for a device without a clock.
    latency_us: Option<i64>,
    /// `sensors.arrival_latency_ms` in µs, live.
    set_latency_us: Arc<AtomicI64>,
    streams: Vec<Intake>,
    device: Arc<manager::DeviceState>,
}

impl SensorSink {
    /// Waits up to `time`; true when the driver must stop.
    pub fn wait(&self, time: Duration) -> bool {
        self.stop.wait(time)
    }

    /// The sensor clock: µs since the start of the sensor manager. The
    /// session actor changes it to session time.
    pub fn time_us(&self, at: Instant) -> i64 {
        time_us(self.origin, at)
    }

    /// Tells that the device sends no time. The driver then uses
    /// [`SensorSink::time_us`] of the arrival as the device time, and the
    /// station subtracts `sensors.arrival_latency_ms` (FR-SEN-003).
    pub fn without_device_time(&mut self) {
        let latency_us = self.set_latency_us.load(Ordering::Relaxed);
        if self.latency_us != Some(latency_us) {
            self.latency_us = Some(latency_us);
            self.clock = SensorClock::without_device_time(latency_us);
            self.streams.iter_mut().for_each(Intake::new_clock);
        }
    }

    /// Gives the arrival of a frame to the clock model. `last_dev_us` is
    /// the device time of the last sample. After a read of more than one
    /// frame, call it for each frame before the first
    /// [`SensorSink::push`].
    pub fn arrival(&mut self, last_dev_us: u64, at: Instant) {
        self.clock.arrival(last_dev_us, self.time_us(at));
    }

    /// Gives a time request with its answer to the clock model. The session
    /// times of `trip` are times of [`SensorSink::time_us`].
    pub fn round_trip(&mut self, trip: RoundTrip) {
        self.clock.round_trip(trip);
    }

    /// Gives the samples of one frame of the stream `index` (the order of
    /// [`SensorInfo::streams`]) to the session actor. Their times are times
    /// of the device clock. Never blocks.
    pub fn push(&mut self, index: usize, samples: Samples, at: Instant) {
        if self.latency_us.is_some() {
            self.without_device_time();
        }
        let (now_us, arrival_us) = (self.time_us(Instant::now()), self.time_us(at));
        if let Some(intake) = self.streams.get_mut(index) {
            intake.push_frame(samples, &self.clock, arrival_us, now_us);
            self.device.set_clock(self.clock.stats());
        }
    }

    /// `count` samples of the stream `index` did not reach the station.
    pub fn lost(&mut self, index: usize, count: u64) {
        if let Some(intake) = self.streams.get_mut(index) {
            intake.lost(count);
        }
    }

    /// Battery and signal in %; `None` when the device gives none.
    pub fn health(&self, battery_pct: Option<f64>, signal_pct: Option<f64>) {
        self.device.set_health(battery_pct, signal_pct);
    }
}

/// `at` in µs since `origin`; negative before it.
pub fn time_us(origin: Instant, at: Instant) -> i64 {
    let us = |time: Duration| i64::try_from(time.as_micros()).unwrap_or(i64::MAX);
    match at.checked_duration_since(origin) {
        Some(after) => us(after),
        None => -us(origin.saturating_duration_since(at)),
    }
}
