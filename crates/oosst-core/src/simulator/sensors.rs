//! Object `sensors` of a scenario: the simulated sensors (FR-SEN-008,
//! docs/design/19 §4.6).
//!
//! A sensor exists when its key is in the object. The values come from
//! [`super::sensor_model::SensorModel`]. The simulated devices of the
//! station read the link values: the clock and the delay of each sensor.

use super::scenario::{check_range, Event};
use super::trajectory::uniform;
use rand_chacha::ChaCha8Rng;
use rand_core::SeedableRng;
use serde::{Deserialize, Serialize};

/// First ChaCha8 stream of the simulated sensors. The cycles of the shooter
/// model use the streams from `1 << 32`, one for each shot.
pub(super) const SENSOR_STREAM: u64 = 2 << 32;
/// ChaCha8 words that one sample can use.
const WORDS_PER_SAMPLE: u128 = 32;
/// Time of a simulated device when the scenario starts, µs.
const DEVICE_START_US: f64 = 3.6e9;

/// One simulated sensor device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SimSensor {
    /// Heart rate and beat intervals.
    Hr,
    /// Respiration signal and rate.
    Resp,
    Imu,
    TriggerForce,
}

impl SimSensor {
    /// Generator for sample `index`: a pure function of its arguments, so
    /// the samples do not depend on the order of the calls (A15).
    pub(super) fn rng(self, seed: u64, index: u64) -> ChaCha8Rng {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        rng.set_stream(SENSOR_STREAM + self as u64);
        rng.set_word_pos(u128::from(index) * WORDS_PER_SAMPLE);
        rng
    }
}

/// Heart rate sensor: `hr.bpm.v1` once each second and `hr.rr.v1`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HrSensor {
    /// The sensor sends the beat intervals.
    pub rr: bool,
}

impl Default for HrSensor {
    fn default() -> Self {
        Self { rr: true }
    }
}

/// Respiration sensor: `resp.v1` and `resp.rate.v1`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RespSensor {
    pub rate_hz: f64,
    /// Signal at the top of a full breath.
    pub amplitude: f64,
    /// Standard deviation of the noise, in the unit of the signal.
    pub noise: f64,
}

impl Default for RespSensor {
    fn default() -> Self {
        Self {
            rate_hz: 25.0,
            amplitude: 1.0,
            noise: 0.01,
        }
    }
}

/// IMU on the gun: `imu.v1`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImuSensor {
    pub rate_hz: f64,
    /// Distance from the gun to the target, m. It changes mm of aim into
    /// an angle.
    pub distance_m: f64,
    /// Range of the accelerometer, g.
    pub acc_g: f64,
    /// Range of the gyroscope, °/s.
    pub gyro_dps: f64,
    /// Standard deviation of the noise of one sample.
    pub acc_noise_g: f64,
    pub gyro_noise_dps: f64,
    /// Roll of the gun, degrees, clockwise positive for the shooter.
    pub cant_deg: f64,
    /// Amplitude of the shock of the release, g.
    pub shock_g: f64,
}

impl Default for ImuSensor {
    fn default() -> Self {
        Self {
            rate_hz: 1000.0,
            distance_m: 10.0,
            acc_g: 4.0,
            gyro_dps: 250.0,
            acc_noise_g: 0.002,
            gyro_noise_dps: 0.05,
            cant_deg: 0.0,
            shock_g: 0.5,
        }
    }
}

impl ImuSensor {
    /// Meta key `acc_lsb_per_g` of the stream.
    pub fn acc_lsb_per_g(&self) -> f64 {
        32_768.0 / self.acc_g
    }

    /// Meta key `gyro_lsb_per_dps` of the stream.
    pub fn gyro_lsb_per_dps(&self) -> f64 {
        32_768.0 / self.gyro_dps
    }
}

/// Trigger force sensor: `trigger.force.v1`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TriggerForceSensor {
    pub rate_hz: f64,
    /// Force at the end of the first stage, N.
    pub first_stage_n: f64,
    /// Force at the shot, N.
    pub break_n: f64,
    /// Standard deviation of the noise, N.
    pub noise_n: f64,
}

impl Default for TriggerForceSensor {
    fn default() -> Self {
        Self {
            rate_hz: 1000.0,
            first_stage_n: 3.5,
            break_n: 5.0,
            noise_n: 0.02,
        }
    }
}

/// Object `sensors` of the scenario file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sensors {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hr: Option<HrSensor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resp: Option<RespSensor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imu: Option<ImuSensor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trigger_force: Option<TriggerForceSensor>,
    /// Shortest delay from the last sample of a message to its arrival, ms.
    pub latency_ms: f64,
    /// Largest additional delay of a message, ms.
    pub latency_jitter_ms: f64,
    /// Error of the clock of each device against the host clock, ppm.
    pub drift_ppm: f64,
}

impl Default for Sensors {
    fn default() -> Self {
        Self {
            hr: None,
            resp: None,
            imu: None,
            trigger_force: None,
            latency_ms: 2.0,
            latency_jitter_ms: 8.0,
            drift_ppm: 20.0,
        }
    }
}

impl Sensors {
    pub(super) fn validate(&self) -> Result<(), String> {
        if let Some(resp) = &self.resp {
            check_range("sensors.resp.rate_hz", resp.rate_hz, 1.0, 1000.0)?;
            check_range("sensors.resp.amplitude", resp.amplitude, 0.0, 1000.0)?;
            check_range("sensors.resp.noise", resp.noise, 0.0, 1000.0)?;
        }
        if let Some(imu) = &self.imu {
            check_range("sensors.imu.rate_hz", imu.rate_hz, 1.0, 4000.0)?;
            check_range("sensors.imu.distance_m", imu.distance_m, 1.0, 1000.0)?;
            check_range("sensors.imu.acc_g", imu.acc_g, 1.0, 100.0)?;
            check_range("sensors.imu.gyro_dps", imu.gyro_dps, 10.0, 4000.0)?;
            check_range("sensors.imu.acc_noise_g", imu.acc_noise_g, 0.0, 1.0)?;
            check_range("sensors.imu.gyro_noise_dps", imu.gyro_noise_dps, 0.0, 10.0)?;
            check_range("sensors.imu.cant_deg", imu.cant_deg, -45.0, 45.0)?;
            check_range("sensors.imu.shock_g", imu.shock_g, 0.0, 100.0)?;
        }
        if let Some(force) = &self.trigger_force {
            check_range("sensors.trigger_force.rate_hz", force.rate_hz, 1.0, 4000.0)?;
            check_range("sensors.trigger_force.break_n", force.break_n, 0.1, 100.0)?;
            check_range(
                "sensors.trigger_force.first_stage_n",
                force.first_stage_n,
                0.0,
                force.break_n,
            )?;
            check_range("sensors.trigger_force.noise_n", force.noise_n, 0.0, 10.0)?;
        }
        check_range("sensors.latency_ms", self.latency_ms, 0.0, 2000.0)?;
        check_range(
            "sensors.latency_jitter_ms",
            self.latency_jitter_ms,
            0.0,
            2000.0,
        )?;
        check_range("sensors.drift_ppm", self.drift_ppm, -500.0, 500.0)
    }

    /// Time of the device clock of `sensor` at scenario time `t_us`, with
    /// the drift and the clock jumps of `events`.
    pub fn device_us(&self, events: &[Event], sensor: SimSensor, t_us: i64) -> u64 {
        let time = DEVICE_START_US + t_us as f64 * (1.0 + self.drift_ppm * 1e-6);
        (libm::round(time) as i64 + sensor_clock_jump_us(events, sensor, t_us)).max(0) as u64
    }

    /// Delay of message `index` of `sensor`, µs.
    pub fn latency_us(&self, seed: u64, sensor: SimSensor, index: u64) -> i64 {
        // The samples never use an index of this size.
        let mut rng = sensor.rng(seed, (1 << 60) + index);
        libm::round((self.latency_ms + self.latency_jitter_ms * uniform(&mut rng)) * 1000.0) as i64
    }
}

/// Time of sample `index` of a uniform stream, µs of scenario time
/// (docs/design/16 §5.2).
pub fn sample_time_us(rate_hz: f64, index: u64) -> i64 {
    libm::round(index as f64 * 1e6 / rate_hz) as i64
}

/// Sum of the `sensor_clock_jump` events of `sensor` at or before `t_us`, µs.
pub fn sensor_clock_jump_us(events: &[Event], sensor: SimSensor, t_us: i64) -> i64 {
    events
        .iter()
        .filter_map(|event| match event {
            Event::SensorClockJump {
                jump_ms,
                sensor: only,
                ..
            } if event.t_us() <= t_us && only.is_none_or(|only| only == sensor) => {
                Some(libm::round(jump_ms * 1000.0) as i64)
            }
            _ => None,
        })
        .sum()
}
