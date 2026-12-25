//! The simulated sensors (FR-SEN-008, docs/design/19 §4.6).
//!
//! Each sensor of the scenario object `sensors` is one device of the
//! transport `simulator`. It goes the way of a real sensor: the user selects
//! it, the sensor manager opens it on a thread of its own, and its samples
//! have times of a device clock with drift, latency and faults.
//!
//! The device sends a message for each interval of its scenario time. The
//! content of a message is a pure function of the scenario and the number of
//! the message (A15), so it does not depend on the thread.

use super::SimDevices;
use crate::sensors::{
    FoundSensor, OpenSensor, Samples, SensorAdapter, SensorInfo, SensorSink, StreamSpec,
};
use crate::sources::DeviceInfo;
use oosst_core::{
    sensor::clock::RoundTrip,
    simulator::{
        scenario::{in_fault, Event, FaultDevice},
        sensor_model::SensorModel,
        sensors::{sample_time_us, sensor_clock_jump_us, Sensors, SimSensor},
    },
    stream::{RespRecord, StreamKind, Timed, TriggerForceRecord},
};
use serde_json::json;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const SECOND_US: i64 = 1_000_000;
/// The longest wait before the next check for a disconnect fault.
const FAULT_CHECK: Duration = Duration::from_millis(50);
/// The first number of the time requests for `Sensors::latency_us`. The
/// messages never use a number of this size.
const TRIP_INDEX: u64 = 1 << 40;
/// Battery and signal of the sensors that have a radio, %.
const RADIO_HEALTH: (f64, f64) = (80.0, 70.0);

const DEVICES: [Device; 4] = [
    Device {
        sensor: SimSensor::Hr,
        id: "oosst-sim-hr",
        name: "Simulated heart rate sensor",
        message_us: SECOND_US,
        radio: true,
    },
    Device {
        sensor: SimSensor::Resp,
        id: "oosst-sim-resp",
        name: "Simulated respiration sensor",
        message_us: 200_000,
        radio: true,
    },
    Device {
        sensor: SimSensor::Imu,
        id: "oosst-sim-imu",
        name: "Simulated IMU",
        message_us: 10_000,
        radio: false,
    },
    Device {
        sensor: SimSensor::TriggerForce,
        id: "oosst-sim-trigger-force",
        name: "Simulated trigger force sensor",
        message_us: 10_000,
        radio: false,
    },
];

#[derive(Debug)]
struct Device {
    sensor: SimSensor,
    id: &'static str,
    name: &'static str,
    /// The time between two messages.
    message_us: i64,
    /// A radio link: battery and signal, and no answer to time requests, so
    /// the clock has the quality `coarse`. Else the link is a serial port.
    radio: bool,
}

impl Device {
    /// The streams, or `None` when the scenario does not have the sensor.
    fn streams(&self, sensors: &Sensors) -> Option<Vec<StreamSpec>> {
        let spec = |kind, rate_hz| StreamSpec {
            kind,
            rate_hz,
            meta: serde_json::Map::new(),
        };
        Some(match self.sensor {
            SimSensor::Hr => {
                let hr = sensors.hr.as_ref()?;
                let rr = hr.rr.then(|| spec(StreamKind::HrRr, None));
                std::iter::once(spec(StreamKind::HrBpm, None))
                    .chain(rr)
                    .collect()
            }
            SimSensor::Resp => vec![
                spec(StreamKind::Resp, Some(sensors.resp.as_ref()?.rate_hz)),
                spec(StreamKind::RespRate, None),
            ],
            SimSensor::Imu => {
                let imu = sensors.imu.as_ref()?;
                let mut spec = spec(StreamKind::Imu, Some(imu.rate_hz));
                for (key, value) in [
                    ("acc_lsb_per_g", imu.acc_lsb_per_g()),
                    ("gyro_lsb_per_dps", imu.gyro_lsb_per_dps()),
                ] {
                    spec.meta.insert(key.to_owned(), json!(value));
                }
                vec![spec]
            }
            SimSensor::TriggerForce => {
                let force = sensors.trigger_force.as_ref()?;
                vec![spec(StreamKind::TriggerForce, Some(force.rate_hz))]
            }
        })
    }
}

/// One message: the samples of each stream of the device, with scenario
/// times, and the time of the last sample.
#[derive(Debug, PartialEq)]
struct Message {
    streams: Vec<Samples>,
    last_us: i64,
}

fn timed<R>(t_us: i64, record: R) -> Timed<R> {
    Timed { t_us, record }
}

/// The samples of a uniform stream in `[from_us, to_us)`.
fn uniform<R>(
    rate_hz: f64,
    (from_us, to_us): (i64, i64),
    sample: impl Fn(u64) -> Option<(i64, R)>,
) -> Vec<Timed<R>> {
    let near = libm::floor(from_us.max(0) as f64 * rate_hz / 1e6) as u64;
    (near.saturating_sub(1)..)
        .skip_while(|index| sample_time_us(rate_hz, *index) < from_us)
        .take_while(|index| sample_time_us(rate_hz, *index) < to_us)
        .map_while(sample)
        .map(|(t_us, record)| timed(t_us, record))
        .collect()
}

impl Device {
    /// Message `number`: the samples of `[number, number + 1) × message_us`.
    /// `None` for an interval without a sample.
    fn message(&self, model: &SensorModel, number: i64) -> Option<Message> {
        let from_us = number * self.message_us;
        let to_us = from_us + self.message_us;
        let sensors = model.sensors();
        let streams = match self.sensor {
            SimSensor::Hr => {
                // The device sends its value at the end of the interval.
                let last_us = to_us - 1;
                let bpm = Samples::HrBpm(vec![timed(last_us, model.bpm_record(last_us))]);
                let rr = sensors.hr.as_ref()?.rr.then(|| {
                    let beats = model.beats(from_us, to_us);
                    let rows = beats.iter().map(|beat| timed(beat.t_us, beat.record()));
                    Samples::HrRr(rows.collect())
                });
                std::iter::once(bpm).chain(rr).collect()
            }
            SimSensor::Resp => {
                let rate_hz = sensors.resp.as_ref()?.rate_hz;
                let signal = uniform(rate_hz, (from_us, to_us), |index| {
                    let (t_us, value) = model.resp_sample(index)?;
                    Some((t_us, RespRecord { value }))
                });
                let last_us = to_us - 1;
                let rate = (to_us % SECOND_US == 0)
                    .then(|| timed(last_us, model.resp_rate_record(last_us)));
                vec![
                    Samples::Resp(signal),
                    Samples::RespRate(rate.into_iter().collect()),
                ]
            }
            SimSensor::Imu => {
                let rate_hz = sensors.imu.as_ref()?.rate_hz;
                let sample = |index| model.imu_sample(index);
                vec![Samples::Imu(uniform(rate_hz, (from_us, to_us), sample))]
            }
            SimSensor::TriggerForce => {
                let rate_hz = sensors.trigger_force.as_ref()?.rate_hz;
                vec![Samples::TriggerForce(uniform(
                    rate_hz,
                    (from_us, to_us),
                    |index| {
                        let (t_us, force_n) = model.force_sample(index)?;
                        Some((t_us, TriggerForceRecord { force_n }))
                    },
                ))]
            }
        };
        let last_us = streams
            .iter()
            .filter_map(Samples::span)
            .map(|s| s.1)
            .max()?;
        Some(Message { streams, last_us })
    }
}

/// The adapter of the simulated sensors, or none for a scenario without the
/// object `sensors`.
pub fn adapters(simulator: Option<&Arc<SimDevices>>) -> Vec<Arc<dyn SensorAdapter>> {
    simulator
        .filter(|simulator| simulator.scenario.sensors.is_some())
        .map(|simulator| Arc::new(SimSensors(Arc::clone(simulator))) as Arc<dyn SensorAdapter>)
        .into_iter()
        .collect()
}

struct SimSensors(Arc<SimDevices>);

impl SimSensors {
    /// The devices of the scenario with their streams.
    fn devices(&self) -> impl Iterator<Item = (&'static Device, Vec<StreamSpec>)> + '_ {
        let sensors = self.0.scenario.sensors.as_ref();
        DEVICES
            .iter()
            .filter_map(move |device| Some((device, device.streams(sensors?)?)))
    }
}

impl SensorAdapter for SimSensors {
    fn transport(&self) -> &'static str {
        "simulator"
    }

    fn discover(&self) -> Result<Vec<FoundSensor>, String> {
        let found = self.devices().map(|(device, streams)| FoundSensor {
            device: DeviceInfo {
                id: device.id.to_owned(),
                name: device.name.to_owned(),
                transport: "simulator",
                available: !self.0.sensor_fault(FaultDevice::SensorLink(device.sensor)),
                capabilities: Vec::new(),
            },
            streams,
        });
        Ok(found.collect())
    }

    fn open(&self, id: &str) -> Result<Box<dyn OpenSensor>, String> {
        let (device, streams) = self
            .devices()
            .find(|(device, _)| device.id == id)
            .ok_or("The scenario does not have this sensor")?;
        if self.0.sensor_fault(FaultDevice::SensorLink(device.sensor)) {
            return Err(DISCONNECTED.to_owned());
        }
        Ok(Box::new(Open {
            simulator: Arc::clone(&self.0),
            device,
            streams,
        }))
    }
}

const DISCONNECTED: &str = "Sensor lost: the simulated sensor is disconnected (scenario fault)";

impl SimDevices {
    /// True while a fault window of `device` is open.
    fn sensor_fault(&self, device: FaultDevice) -> bool {
        in_fault(&self.events(), self.now_us(), device)
    }
}

struct Open {
    simulator: Arc<SimDevices>,
    device: &'static Device,
    streams: Vec<StreamSpec>,
}

/// A time request that is on its way: scenario times of the host.
struct Trip {
    sent_us: i64,
    device_us: i64,
    received_us: i64,
}

impl Open {
    fn model(&self) -> Result<SensorModel, String> {
        SensorModel::new(&self.simulator.scenario, &self.simulator.trajectory())
            .ok_or_else(|| "The scenario has no sensors".to_owned())
    }

    /// Waits until scenario time `t_us`. `Ok(true)`: the driver must stop.
    fn wait(&self, sink: &SensorSink, t_us: i64) -> Result<bool, String> {
        let link = FaultDevice::SensorLink(self.device.sensor);
        loop {
            if self.simulator.sensor_fault(link) {
                return Err(DISCONNECTED.to_owned());
            }
            let due = self.simulator.instant_at(t_us);
            let left = due.saturating_duration_since(Instant::now());
            if sink.wait(left.min(FAULT_CHECK)) {
                return Ok(true);
            }
            if left <= FAULT_CHECK {
                return Ok(false);
            }
        }
    }

    /// The device time of scenario time `t_us`. A clock jump inside a
    /// message acts on the next message, because a real frame has the time
    /// of its first sample only.
    fn device_us(&self, sensors: &Sensors, events: &[Event], t_us: i64, from_us: i64) -> u64 {
        let jump_us = |t_us| sensor_clock_jump_us(events, self.device.sensor, t_us);
        sensors
            .device_us(events, self.device.sensor, t_us)
            .saturating_add_signed(jump_us(from_us) - jump_us(t_us))
    }
}

impl OpenSensor for Open {
    fn info(&self) -> SensorInfo {
        SensorInfo {
            name: self.device.name.to_owned(),
            firmware: Some("simulator".to_owned()),
            streams: self.streams.clone(),
        }
    }

    fn run(&mut self, sink: &mut SensorSink) -> Result<(), String> {
        let Device {
            sensor, message_us, ..
        } = *self.device;
        let seed = self.simulator.scenario.seed;
        let mut script = self.simulator.script_changes();
        let mut model = self.model()?;
        let sensors = model.sensors().clone();
        if self.device.radio {
            let (battery_pct, signal_pct) = RADIO_HEALTH;
            sink.health(Some(battery_pct), Some(signal_pct));
        }
        let opened_us = self.simulator.now_us();
        let mut arrival_us = i64::MIN;
        let mut trip: Option<Trip> = None;
        for number in opened_us.div_euclid(message_us) + 1.. {
            let from_us = number * message_us;
            // One time request at the start, then one each second.
            let ask = arrival_us == i64::MIN || from_us.rem_euclid(SECOND_US) < message_us;
            if !self.device.radio && trip.is_none() && ask {
                let index = TRIP_INDEX + 2 * number.unsigned_abs();
                let device_us = from_us + sensors.latency_us(seed, sensor, index);
                trip = Some(Trip {
                    sent_us: from_us,
                    device_us,
                    received_us: device_us + sensors.latency_us(seed, sensor, index + 1),
                });
            }
            if self.simulator.script_changes() != script {
                // The scripted shots moved to a new session.
                script = self.simulator.script_changes();
                model = self.model()?;
            }
            let Some(message) = self.device.message(&model, number) else {
                continue;
            };
            let latency_us = sensors.latency_us(seed, sensor, number.unsigned_abs());
            // The messages of one link keep their order.
            arrival_us = arrival_us.max(message.last_us + latency_us);
            if self.wait(sink, arrival_us)? {
                return Ok(());
            }
            let events = self.simulator.events();
            let device_us = |t_us| self.device_us(&sensors, &events, t_us, from_us);
            let host = |t_us| self.simulator.instant_at(t_us);
            if let Some(done) = trip.take_if(|trip| trip.received_us <= arrival_us) {
                let at_device = sensors.device_us(&events, sensor, done.device_us);
                sink.round_trip(RoundTrip {
                    sent_us: sink.time_us(host(done.sent_us)),
                    dev_received_us: at_device,
                    dev_sent_us: at_device,
                    received_us: sink.time_us(host(done.received_us)),
                });
            }
            let lost = in_fault(&events, message.last_us, FaultDevice::SensorSamples(sensor));
            if !lost {
                sink.arrival(device_us(message.last_us), host(arrival_us));
            }
            for (index, mut samples) in message.streams.into_iter().enumerate() {
                if lost {
                    sink.lost(index, samples.len() as u64);
                    continue;
                }
                samples.map_times(|t_us| i64::try_from(device_us(t_us)).unwrap_or(i64::MAX));
                sink.push(index, samples, host(arrival_us));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "sensors_tests.rs"]
mod tests;
