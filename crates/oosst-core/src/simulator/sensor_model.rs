//! Values of the simulated sensors (FR-SEN-008, docs/design/19 §4.6).
//!
//! The model reads the shooter model of the camera
//! ([`super::trajectory::Trajectory`]): the pulse, the breath and the shot
//! times are the same in the aim trace and in the sensors. Between two shot
//! cycles the aim is off the target and the shooter model has no pulse. There
//! the model connects the phase of one cycle with the phase of the next one,
//! so that each beat and each breath is complete.
//!
//! Each function is a pure function of the scenario and the time (A15).

use super::scenario::Scenario;
use super::sensors::{sample_time_us, ImuSensor, Sensors, SimSensor, SENSOR_STREAM};
use super::trajectory::{
    between, normal, smooth_step, uniform, Trajectory, BREATH_HOLD_TAU_S, BREATH_HZ,
};
use crate::stream::{HrBpmRecord, HrRrRecord, ImuRecord, RespRateRecord};
use rand_chacha::ChaCha8Rng;
use rand_core::SeedableRng;
use std::f64::consts::TAU;

/// Heart rate of a scripted scenario, which has no pulse, Hz.
const DEFAULT_PULSE_HZ: f64 = 1.2;
/// Beats in the mean of the heart rate value.
const BPM_BEATS: i64 = 8;
/// Time from the held breath back to a full breath, µs.
const BREATH_RETURN_US: i64 = 2_000_000;
/// ChaCha8 stream of the trigger pulls: one block of words for each shot.
const PULL_STREAM: u64 = SENSOR_STREAM + 16;
/// Shortest pull, for shots that follow each other very fast.
const MIN_PULL_US: f64 = 1000.0;
const RELEASE_DIP_US: i64 = 5_000;
const RELEASE_STOP_US: i64 = 40_000;
const FINGER_OFF_US: i64 = 150_000;
/// Frequency and decay time of the shock of the release.
const SHOCK_HZ: f64 = 200.0;
const SHOCK_TAU_S: f64 = 0.004;
/// Half of the time step of the angular rate, µs.
const RATE_HALF_STEP_US: i64 = 500;

/// A part of the time with a constant frequency. The phase counts periods.
#[derive(Clone, Copy, Debug)]
struct Span {
    from_us: i64,
    phase: f64,
    hz: f64,
}

/// A phase that increases without a step over the complete time.
#[derive(Clone, Debug)]
struct PhaseTrack(Vec<Span>);

impl PhaseTrack {
    /// `windows`: start, end, frequency and phase in periods at time 0.
    fn new(windows: impl Iterator<Item = (i64, i64, f64, f64)>, idle: (f64, f64)) -> Self {
        let mut spans: Vec<Span> = Vec::new();
        for (from_us, to_us, hz, offset) in windows {
            let start = hz * from_us as f64 / 1e6 + offset;
            let mut phase = start;
            if let Some(gap) = spans.last_mut() {
                // Whole periods are free. The gap gets the frequency that is
                // nearest to the mean, and always more than half of it.
                let gap_s = (from_us - gap.from_us) as f64 / 1e6;
                let wanted = gap_s * (gap.hz + hz) / 2.0;
                let part = start - gap.phase;
                let mut advance = part + libm::round(wanted - part);
                if advance < wanted / 2.0 {
                    advance += 1.0;
                }
                phase = gap.phase + advance;
                gap.hz = advance / gap_s;
            }
            spans.push(Span { from_us, phase, hz });
            let end = phase + hz * (to_us - from_us) as f64 / 1e6;
            // After the last window, its frequency continues.
            spans.push(Span {
                from_us: to_us,
                phase: end,
                hz,
            });
        }
        if spans.is_empty() {
            spans.push(Span {
                from_us: 0,
                phase: idle.1,
                hz: idle.0,
            });
        }
        Self(spans)
    }

    fn span(&self, after: usize) -> &Span {
        &self.0[after.saturating_sub(1)]
    }

    fn at(&self, t_us: i64) -> &Span {
        self.span(self.0.partition_point(|span| span.from_us <= t_us))
    }

    fn phase(&self, t_us: i64) -> f64 {
        let span = self.at(t_us);
        span.phase + span.hz * (t_us - span.from_us) as f64 / 1e6
    }

    /// The time at which the phase is `phase`.
    fn time_us(&self, phase: f64) -> i64 {
        let span = self.span(self.0.partition_point(|span| span.phase <= phase));
        span.from_us + libm::round((phase - span.phase) / span.hz * 1e6) as i64
    }
}

/// One heart beat: the start of the movement that the pulse gives the aim.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub t_us: i64,
    /// Time since the beat before.
    pub rr_ms: f64,
}

impl Beat {
    pub fn record(&self) -> HrRrRecord {
        HrRrRecord {
            rr_ms: self.rr_ms as f32,
        }
    }
}

/// The breath at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breath {
    /// Part of the breath in [0, 1). At 0 the chest is in its middle
    /// position and moves out.
    pub phase: f64,
    /// Depth of the breath: 1 for a full breath, near 0 for a held breath.
    pub depth: f64,
    /// Position of the chest in [−1, 1].
    pub position: f64,
}

/// One pull of the trigger.
#[derive(Clone, Copy, Debug)]
struct Pull {
    start_us: i64,
    first_stage_us: i64,
    shot_us: i64,
    off_us: i64,
    /// Force at the trigger stop, as a factor of the force at the shot.
    stop: f64,
}

/// The simulated sensors of one scenario.
#[derive(Clone, Debug)]
pub struct SensorModel {
    sensors: Sensors,
    seed: u64,
    trajectory: Trajectory,
    pulse: PhaseTrack,
    breath: PhaseTrack,
    pulls: Vec<Pull>,
}

impl SensorModel {
    /// The model of the object `sensors`. `None` when the scenario has none.
    pub fn new(scenario: &Scenario, trajectory: &Trajectory) -> Option<Self> {
        let sensors = scenario.sensors.clone()?;
        let mut rng = ChaCha8Rng::seed_from_u64(scenario.seed);
        rng.set_stream(PULL_STREAM);
        let idle = (uniform(&mut rng), uniform(&mut rng));
        let shooter = || trajectory.cycles().iter().filter(|c| c.pulse_hz > 0.0);
        let pulse = PhaseTrack::new(
            shooter().map(|c| {
                let phase = c.pulse_phase / TAU;
                (c.approach_start_us, c.lift_end_us, c.pulse_hz, phase)
            }),
            (DEFAULT_PULSE_HZ, idle.0),
        );
        let breath = PhaseTrack::new(
            shooter().map(|c| {
                let phase = c.breath_phase / TAU;
                (c.approach_start_us, c.lift_end_us, BREATH_HZ, phase)
            }),
            (BREATH_HZ, idle.1),
        );
        let mut pulls: Vec<Pull> = Vec::new();
        for cycle in trajectory.cycles() {
            let pull_us = between(&mut rng, [0.8e6, 2.0e6]);
            let first = between(&mut rng, [0.2, 0.35]);
            let stop = between(&mut rng, [1.0, 1.3]);
            let off_us = cycle.shot_us + between(&mut rng, [0.25e6, 0.5e6]) as i64;
            // The finger moves in the hold, and after the pull before.
            let mut free_us = (cycle.shot_us - cycle.hold_start_us) as f64 * 0.9;
            if free_us <= 0.0 {
                free_us = pull_us;
            }
            if let Some(before) = pulls.last_mut() {
                before.off_us = before.off_us.min((before.shot_us + cycle.shot_us) / 2);
                let gap_us = cycle.shot_us - before.off_us - FINGER_OFF_US;
                free_us = free_us.min(gap_us.max(1) as f64);
            }
            let pull_us = pull_us.min(free_us).max(MIN_PULL_US);
            pulls.push(Pull {
                start_us: cycle.shot_us - pull_us as i64,
                first_stage_us: cycle.shot_us - (pull_us * (1.0 - first)) as i64,
                shot_us: cycle.shot_us,
                off_us,
                stop,
            });
        }
        Some(Self {
            sensors,
            seed: scenario.seed,
            trajectory: trajectory.clone(),
            pulse,
            breath,
            pulls,
        })
    }

    pub fn sensors(&self) -> &Sensors {
        &self.sensors
    }

    /// The beats in `[from_us, to_us)`, in time order. The beats of two
    /// intervals that touch are the beats of both intervals together.
    pub fn beats(&self, from_us: i64, to_us: i64) -> Vec<Beat> {
        let first = libm::floor(self.pulse.phase(from_us)) as i64 - 1;
        (first..)
            .map(|number| self.beat(number))
            .skip_while(|beat| beat.t_us < from_us)
            .take_while(|beat| beat.t_us < to_us)
            .collect()
    }

    fn beat(&self, number: i64) -> Beat {
        let t_us = self.pulse.time_us(number as f64);
        let before_us = self.pulse.time_us((number - 1) as f64);
        Beat {
            t_us,
            rr_ms: (t_us - before_us) as f64 / 1000.0,
        }
    }

    /// The heart rate that the sensor shows at `t_us`: the mean of the last
    /// 8 beat intervals, in beats/min.
    pub fn bpm(&self, t_us: i64) -> f64 {
        let last = libm::floor(self.pulse.phase(t_us)) as i64;
        let span_us = self.beat(last).t_us - self.beat(last - BPM_BEATS).t_us;
        60e6 * BPM_BEATS as f64 / span_us.max(1) as f64
    }

    pub fn bpm_record(&self, t_us: i64) -> HrBpmRecord {
        HrBpmRecord {
            bpm: libm::round(self.bpm(t_us)) as u16,
            flags: 0,
        }
    }

    /// The true breath at `t_us`.
    pub fn breath(&self, t_us: i64) -> Breath {
        let phase = self.breath.phase(t_us);
        let depth = self.breath_depth(t_us);
        Breath {
            phase: (phase - libm::floor(phase)).clamp(0.0, 1.0 - f64::EPSILON),
            depth,
            position: depth * libm::sin(TAU * phase),
        }
    }

    fn breath_depth(&self, t_us: i64) -> f64 {
        let cycles = self.trajectory.cycles();
        let after = cycles.partition_point(|c| c.approach_start_us <= t_us);
        let Some(cycle) = after.checked_sub(1).map(|index| &cycles[index]) else {
            return 1.0;
        };
        // A scripted shot has no breath hold.
        if t_us < cycle.hold_start_us || cycle.pulse_hz <= 0.0 {
            return 1.0;
        }
        let held =
            |t_us: i64| libm::exp(-((t_us - cycle.hold_start_us) as f64 / 1e6) / BREATH_HOLD_TAU_S);
        if t_us < cycle.lift_end_us {
            return held(t_us);
        }
        let end = held(cycle.lift_end_us);
        let next_us = cycles.get(after).map_or(i64::MAX, |c| c.approach_start_us);
        let return_us = BREATH_RETURN_US.min(next_us - cycle.lift_end_us).max(1);
        let part = (t_us - cycle.lift_end_us) as f64 / return_us as f64;
        end + (1.0 - end) * smooth_step(part)
    }

    /// Sample `index` of `resp.v1`. `None` without this sensor.
    pub fn resp_sample(&self, index: u64) -> Option<(i64, f32)> {
        let resp = self.sensors.resp.as_ref()?;
        let t_us = sample_time_us(resp.rate_hz, index);
        let noise = resp.noise * normal(&mut SimSensor::Resp.rng(self.seed, index));
        let value = resp.amplitude * self.breath(t_us).position + noise;
        Some((t_us, value as f32))
    }

    /// The true respiration rate at `t_us`, breaths/min.
    pub fn resp_rate_record(&self, t_us: i64) -> RespRateRecord {
        RespRateRecord {
            per_min: (60.0 * self.breath.at(t_us).hz) as f32,
            flags: 0,
        }
    }

    /// The true force of the finger at `t_us`, N. 0 without this sensor.
    pub fn force_n(&self, t_us: i64) -> f64 {
        let Some(force) = &self.sensors.trigger_force else {
            return 0.0;
        };
        let after = self.pulls.partition_point(|pull| pull.start_us <= t_us);
        let Some(pull) = after.checked_sub(1).map(|index| self.pulls[index]) else {
            return 0.0;
        };
        let part = |from_us: i64, to_us: i64| {
            ((t_us - from_us) as f64 / (to_us - from_us).max(1) as f64).clamp(0.0, 1.0)
        };
        if t_us < pull.first_stage_us {
            return force.first_stage_n * smooth_step(part(pull.start_us, pull.first_stage_us));
        }
        if t_us <= pull.shot_us {
            let u = part(pull.first_stage_us, pull.shot_us);
            return force.first_stage_n + (force.break_n - force.first_stage_n) * u * u;
        }
        // The trigger gives way, comes to its stop, and the finger goes off.
        let dip_us = pull.shot_us + RELEASE_DIP_US;
        let dip = 1.0 - 0.3 * smooth_step(part(pull.shot_us, dip_us));
        let stop = (pull.stop - 0.7) * smooth_step(part(dip_us, dip_us + RELEASE_STOP_US));
        let off = 1.0 - smooth_step(part(pull.off_us, pull.off_us + FINGER_OFF_US));
        force.break_n * (dip + stop) * off
    }

    /// Sample `index` of `trigger.force.v1`. `None` without this sensor.
    pub fn force_sample(&self, index: u64) -> Option<(i64, f32)> {
        let force = self.sensors.trigger_force.as_ref()?;
        let t_us = sample_time_us(force.rate_hz, index);
        let noise = force.noise_n * normal(&mut SimSensor::TriggerForce.rng(self.seed, index));
        Some((t_us, (self.force_n(t_us) + noise) as f32))
    }

    /// The true acceleration (g) and angular rate (°/s) in gun axes: x to the
    /// target, y to the left, z up. An aim that moves up has a negative rate
    /// about y, and an aim that moves right has a negative rate about z.
    fn motion(&self, imu: &ImuSensor, t_us: i64) -> ([f64; 3], [f64; 3]) {
        let distance_mm = imu.distance_m * 1000.0;
        let before = self.trajectory.aim_at(t_us - RATE_HALF_STEP_US);
        let after = self.trajectory.aim_at(t_us + RATE_HALF_STEP_US);
        let step_s = 2.0 * RATE_HALF_STEP_US as f64 / 1e6;
        let rate_dps = |from: f64, to: f64| ((to - from) / distance_mm / step_s).to_degrees();
        let right = rate_dps(before.x_mm, after.x_mm);
        let up = rate_dps(before.y_mm, after.y_mm);
        let pitch = (before.y_mm + after.y_mm) / 2.0 / distance_mm;
        let cant = imu.cant_deg.to_radians();
        let (sin, cos) = (libm::sin(cant), libm::cos(cant));
        let level = libm::cos(pitch);
        let mut acc = [libm::sin(pitch), level * sin, level * cos];
        let shots = self.pulls.partition_point(|pull| pull.shot_us <= t_us);
        if let Some(pull) = shots.checked_sub(1).map(|index| self.pulls[index]) {
            let since_s = (t_us - pull.shot_us) as f64 / 1e6;
            acc[0] += imu.shock_g
                * libm::exp(-since_s / SHOCK_TAU_S)
                * libm::sin(TAU * SHOCK_HZ * since_s);
        }
        (acc, [0.0, -up * cos - right * sin, up * sin - right * cos])
    }

    /// Sample `index` of `imu.v1`. `None` without this sensor. A value
    /// outside the range is the end of the range.
    pub fn imu_sample(&self, index: u64) -> Option<(i64, ImuRecord)> {
        let imu = self.sensors.imu.as_ref()?;
        let t_us = sample_time_us(imu.rate_hz, index);
        let (acc, gyro) = self.motion(imu, t_us);
        let mut rng = SimSensor::Imu.rng(self.seed, index);
        let mut counts = |values: [f64; 3], sigma: f64, lsb: f64| {
            values.map(|value| {
                let value = (value + sigma * normal(&mut rng)) * lsb;
                libm::round(value).clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
            })
        };
        Some((
            t_us,
            ImuRecord {
                acc: counts(acc, imu.acc_noise_g, imu.acc_lsb_per_g()),
                gyro: counts(gyro, imu.gyro_noise_dps, imu.gyro_lsb_per_dps()),
            },
        ))
    }
}
