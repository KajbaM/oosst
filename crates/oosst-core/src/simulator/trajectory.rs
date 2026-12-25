//! Scenario aim trajectory (FR-SIM-001, docs/19 §4.2).
//!
//! The scenario time line is a list of shot cycles. Each cycle has:
//!
//! 1. off-target: the aim lifts off the previous hold and stays parked
//!    outside the camera frame (the target is not visible);
//! 2. approach from outside the frame onto the hold, fast at first and
//!    slowly settling;
//! 3. hold: the sum of a smooth Ornstein–Uhlenbeck drift, tremor, pulse,
//!    breathing that decreases during the breath hold, and step-like
//!    corrections;
//! 4. the shot, with an optional flinch (a smooth step over ±30 ms);
//! 5. follow-through, with an optional recoil flip and return.
//!
//! All random values are drawn when the trajectory is built, from ChaCha8
//! streams keyed by the scenario seed and the cycle index (A15). After that,
//! [`Trajectory::aim_at`] is a pure function of time: it is the ground truth
//! (FR-SIM-002) for every µs.

use super::scenario::{seconds_to_us, Scenario};
use super::script::Script;
use super::{ease_in, ease_out};
use crate::AimPosition;
use rand_chacha::ChaCha8Rng;
use rand_core::{Rng, SeedableRng};
use serde::Serialize;
use std::f64::consts::{PI, TAU};

/// OU mean-reversion rate θ (docs/19 §4.2), 1/s.
const OU_THETA: f64 = 0.8;
/// The OU drift is sampled at 20 Hz and interpolated with a cubic, so the
/// drift is smooth at the frame scale (real hold drift is not Brownian).
const OU_STEP_US: i64 = 50_000;
/// Lift from the hold to the park point at the start of the off-target time.
const LIFT_US: i64 = 600_000;
const FLINCH_HALF_US: i64 = 30_000;
const CORRECTION_US: i64 = 200_000;
/// No correction starts in the last 300 ms before the shot.
const CORRECTION_QUIET_US: i64 = 300_000;
pub(super) const BREATH_HZ: f64 = 0.25;
/// Decay time of the breathing amplitude during the breath hold, s.
pub(super) const BREATH_HOLD_TAU_S: f64 = 1.0;
/// Park point margin outside the frame, mm.
const PARK_MARGIN_MM: f64 = 20.0;
/// ChaCha8 stream of the scenario-wide draws; cycle `k` uses `CYCLE_STREAM + k`.
const GLOBAL_STREAM: u64 = 1;
const CYCLE_STREAM: u64 = 1 << 32;

pub(super) fn uniform(rng: &mut ChaCha8Rng) -> f64 {
    (rng.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
}

pub(super) fn between(rng: &mut ChaCha8Rng, span: [f64; 2]) -> f64 {
    span[0] + (span[1] - span[0]) * uniform(rng)
}

pub(super) fn normal(rng: &mut ChaCha8Rng) -> f64 {
    let radius = libm::sqrt(-2.0 * libm::log(1.0 - uniform(rng)));
    radius * libm::cos(TAU * uniform(rng))
}

/// Raised-cosine step 0→1 over u ∈ [0, 1].
pub(super) fn smooth_step(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    0.5 - 0.5 * libm::cos(PI * u)
}

/// Phase of the aim at a moment of scenario time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    OffTarget,
    Approach,
    Hold,
    FollowThrough,
    Lift,
}

/// Muzzle flip after a shot in recoil mode.
#[derive(Clone, Copy, Debug)]
struct Recoil {
    peak_mm: f64,
    lateral: f64,
    rise_us: i64,
    return_us: i64,
}

/// One shot cycle, with every random draw made.
#[derive(Clone, Debug)]
pub struct Cycle {
    pub index: u32,
    pub start_us: i64,
    pub approach_start_us: i64,
    pub hold_start_us: i64,
    pub shot_us: i64,
    pub follow_end_us: i64,
    pub lift_end_us: i64,
    ou_from_us: i64,
    ou: Vec<(f64, f64)>,
    tremor_hz: (f64, f64),
    tremor_phase: (f64, f64),
    pub(super) pulse_hz: f64,
    pub(super) pulse_phase: f64,
    pub(super) breath_phase: f64,
    corrections: Vec<(i64, f64, f64)>,
    flinch: (f64, f64),
    recoil: Option<Recoil>,
}

/// The scenario's aim path and planned shots.
#[derive(Clone, Debug)]
pub struct Trajectory {
    cycles: Vec<Cycle>,
    park: (f64, f64),
    mpi: (f64, f64),
    hold_sigma_mm: f64,
    tremor_mm: f64,
    pulse_mm: f64,
    pulse_dir: (f64, f64),
    breath_mm: f64,
    /// A scripted path replaces the shooter model.
    script: Option<Script>,
    /// Scenario time of script time 0, µs (docs/19 §4.5).
    script_origin_us: i64,
}

impl Trajectory {
    /// Plans every cycle that has its shot inside the scenario duration.
    /// `black_diameter_mm` places the park point outside the frame.
    pub fn new(scenario: &Scenario, black_diameter_mm: f64) -> Self {
        let shooter = &scenario.shooter;
        let mut global = ChaCha8Rng::seed_from_u64(scenario.seed);
        global.set_stream(GLOBAL_STREAM);
        let direction = TAU * uniform(&mut global);
        let [width, height] = scenario.resolution;
        let half_frame_mm = f64::from(width.max(height)) / 2.0 / scenario.px_per_mm;
        let park_y = half_frame_mm + black_diameter_mm / 2.0 + PARK_MARGIN_MM;
        let mut trajectory = Self {
            cycles: Vec::new(),
            park: (0.0, park_y),
            mpi: (shooter.mpi_mm[0], shooter.mpi_mm[1]),
            hold_sigma_mm: shooter.hold_sigma_mm,
            tremor_mm: shooter.tremor_mm,
            pulse_mm: shooter.pulse_mm,
            pulse_dir: (libm::cos(direction), libm::sin(direction)),
            breath_mm: shooter.breath_mm,
            script: scenario.script.clone(),
            script_origin_us: 0,
        };
        if scenario.script.is_some() {
            return trajectory.with_script_origin(0);
        }
        let duration_us = scenario.duration_us();
        let mut start_us = 0;
        for index in 0..scenario.shots.count {
            let cycle = trajectory.plan(scenario, index, start_us);
            if cycle.shot_us > duration_us {
                break;
            }
            start_us = cycle.follow_end_us;
            trajectory.cycles.push(cycle);
        }
        trajectory
    }

    fn plan(&self, scenario: &Scenario, index: u32, start_us: i64) -> Cycle {
        let shooter = &scenario.shooter;
        let mut rng = ChaCha8Rng::seed_from_u64(scenario.seed);
        rng.set_stream(CYCLE_STREAM + u64::from(index));
        let approach_start_us = start_us + seconds_to_us(between(&mut rng, shooter.off_target_s));
        let hold_start_us =
            approach_start_us + seconds_to_us(between(&mut rng, shooter.approach_s));
        let shot_us = hold_start_us + seconds_to_us(between(&mut rng, shooter.aim_time_s));
        let follow_end_us = shot_us + seconds_to_us(shooter.follow_through_s);
        let lift_end_us = follow_end_us + LIFT_US;
        // Exact OU discretisation at OU_STEP_US, started in its stationary
        // distribution; one guard point on each side for the cubic.
        let ou_from_us = approach_start_us - OU_STEP_US;
        let steps = ((lift_end_us - ou_from_us) / OU_STEP_US + 3) as usize;
        let decay = libm::exp(-OU_THETA * OU_STEP_US as f64 / 1e6);
        let spread = self.hold_sigma_mm * libm::sqrt(1.0 - decay * decay);
        let mut point = (
            self.hold_sigma_mm * normal(&mut rng),
            self.hold_sigma_mm * normal(&mut rng),
        );
        let mut ou = Vec::with_capacity(steps);
        for _ in 0..steps {
            ou.push(point);
            point = (
                decay * point.0 + spread * normal(&mut rng),
                decay * point.1 + spread * normal(&mut rng),
            );
        }
        let tremor_hz = (
            shooter.tremor_hz + between(&mut rng, [-1.0, 1.0]),
            shooter.tremor_hz + between(&mut rng, [-1.0, 1.0]),
        );
        let tremor_phase = (TAU * uniform(&mut rng), TAU * uniform(&mut rng));
        let pulse_hz = between(&mut rng, [60.0, 90.0]) / 60.0;
        let pulse_phase = TAU * uniform(&mut rng);
        let breath_phase = TAU * uniform(&mut rng);
        let flinch_angle = TAU * uniform(&mut rng);
        let flinch = (
            shooter.flinch_mm * libm::cos(flinch_angle),
            shooter.flinch_mm * libm::sin(flinch_angle),
        );
        let recoil = scenario.shots.recoil.then(|| Recoil {
            peak_mm: between(&mut rng, [300.0, 1500.0]),
            lateral: between(&mut rng, [-0.15, 0.15]),
            rise_us: seconds_to_us(between(&mut rng, [0.020, 0.040])),
            return_us: seconds_to_us(between(&mut rng, [0.300, 0.600])),
        });
        let mut cycle = Cycle {
            index,
            start_us,
            approach_start_us,
            hold_start_us,
            shot_us,
            follow_end_us,
            lift_end_us,
            ou_from_us,
            ou,
            tremor_hz,
            tremor_phase,
            pulse_hz,
            pulse_phase,
            breath_phase,
            corrections: Vec::new(),
            flinch,
            recoil,
        };
        // Step-like corrections pull the drift half way back to the centre.
        if shooter.corrections_per_s > 0.0 {
            let mut t_us = hold_start_us;
            loop {
                let gap_s = -libm::log(1.0 - uniform(&mut rng)) / shooter.corrections_per_s;
                t_us += seconds_to_us(gap_s);
                if t_us + CORRECTION_US > shot_us - CORRECTION_QUIET_US {
                    break;
                }
                let (dx, dy) = cycle.drift(t_us);
                let (cx, cy) = cycle
                    .corrections
                    .iter()
                    .fold((0.0, 0.0), |(x, y), c| (x + c.1, y + c.2));
                cycle
                    .corrections
                    .push((t_us, -0.5 * (dx + cx), -0.5 * (dy + cy)));
            }
        }
        cycle
    }

    /// The same trajectory with script time 0 at scenario time
    /// `origin_us`. The scripted path and the scripted shots move together.
    /// Before the origin, the aim holds the first waypoint. A trajectory
    /// without a script does not change.
    pub fn with_script_origin(&self, origin_us: i64) -> Self {
        let Some(script) = &self.script else {
            return self.clone();
        };
        Self {
            cycles: script
                .shot_times_us()
                .into_iter()
                .zip(0..)
                .map(|(shot_us, index)| Cycle::scripted(index, shot_us + origin_us))
                .collect(),
            script_origin_us: origin_us,
            ..self.clone()
        }
    }

    /// The planned cycles (one per shot), in time order.
    pub fn cycles(&self) -> &[Cycle] {
        &self.cycles
    }

    /// The frame index whose frame the camera delivers at `index` when
    /// `camera.frame_loop` is `frames` (`soak-frame-loop`). In the hold
    /// and the follow-through of each shot, the camera plays the `frames`
    /// frames from the first frame at or after the hold start of the first
    /// shot in a loop, from the hold start of that shot. In the other
    /// phases it delivers frame 0, which is before the first approach, so
    /// the target is not in the frame. A scripted path or a scenario
    /// without shots plays frames 0 to `frames` − 1 in a loop. With
    /// `frames` 0 each index is its own frame.
    pub fn loop_frame_index(&self, fps: f64, frames: u64, index: u64) -> u64 {
        if frames == 0 {
            return index;
        }
        let first_frame = |t_us: i64| libm::ceil(t_us.max(0) as f64 * fps / 1e6) as u64;
        let in_loop = |from: u64| (index.saturating_sub(from)) % frames;
        let Some(first) = self.cycles.first().filter(|_| self.script.is_none()) else {
            return index % frames;
        };
        let t_us = libm::round(index as f64 * 1e6 / fps) as i64;
        match (self.phase_at(t_us), self.active(t_us)) {
            (Phase::Hold | Phase::FollowThrough, Some(cycle)) => {
                first_frame(first.hold_start_us) + in_loop(first_frame(cycle.hold_start_us))
            }
            _ => 0,
        }
    }

    /// The frame indices that [`Self::loop_frame_index`] gives for
    /// `frames` loop frames, in increasing order. The simulated camera
    /// renders them before its first frame (`thread-priority` design D5).
    /// Empty when `frames` is 0.
    pub fn loop_frame_sources(&self, fps: f64, frames: u64) -> Vec<u64> {
        if frames == 0 {
            return Vec::new();
        }
        let Some(first) = self.cycles.first().filter(|_| self.script.is_none()) else {
            return (0..frames).collect();
        };
        let anchor = libm::ceil(first.hold_start_us.max(0) as f64 * fps / 1e6) as u64;
        let mut sources: Vec<u64> = std::iter::once(0).chain(anchor..anchor + frames).collect();
        sources.dedup();
        sources
    }

    /// Aim position far outside the frame, mm.
    pub fn park(&self) -> AimPosition {
        AimPosition {
            x_mm: self.park.0,
            y_mm: self.park.1,
        }
    }

    fn active(&self, t_us: i64) -> Option<&Cycle> {
        let after = self
            .cycles
            .partition_point(|cycle| cycle.approach_start_us <= t_us);
        let cycle = self.cycles.get(after.checked_sub(1)?)?;
        (t_us < cycle.lift_end_us).then_some(cycle)
    }

    /// The phase at scenario time `t_us`. A scripted path is always held.
    pub fn phase_at(&self, t_us: i64) -> Phase {
        if self.script.is_some() {
            return Phase::Hold;
        }
        match self.active(t_us) {
            None => Phase::OffTarget,
            Some(c) if t_us < c.hold_start_us => Phase::Approach,
            Some(c) if t_us <= c.shot_us => Phase::Hold,
            Some(c) if t_us < c.follow_end_us => Phase::FollowThrough,
            Some(_) => Phase::Lift,
        }
    }

    /// The true aim point at scenario time `t_us` (ground truth).
    pub fn aim_at(&self, t_us: i64) -> AimPosition {
        if let Some(script) = &self.script {
            return script.aim_at(t_us - self.script_origin_us);
        }
        let Some(cycle) = self.active(t_us) else {
            return self.park();
        };
        let fraction = |from: i64, to: i64| (t_us - from) as f64 / (to - from).max(1) as f64;
        let envelope = if t_us < cycle.hold_start_us {
            ease_in(fraction(cycle.approach_start_us, cycle.hold_start_us))
        } else if t_us < cycle.follow_end_us {
            1.0
        } else {
            1.0 - ease_out(fraction(cycle.follow_end_us, cycle.lift_end_us))
        };
        let t_s = t_us as f64 / 1e6;
        let (drift_x, drift_y) = cycle.drift(t_us);
        let (mut x, mut y) = (drift_x, drift_y);
        for &(start, dx, dy) in &cycle.corrections {
            let step = smooth_step(fraction(start, start + CORRECTION_US));
            x += dx * step;
            y += dy * step;
        }
        x += self.tremor_mm * libm::sin(TAU * cycle.tremor_hz.0 * t_s + cycle.tremor_phase.0);
        y += self.tremor_mm * libm::sin(TAU * cycle.tremor_hz.1 * t_s + cycle.tremor_phase.1);
        let pulse = self.pulse_mm * libm::sin(TAU * cycle.pulse_hz * t_s + cycle.pulse_phase);
        x += pulse * self.pulse_dir.0;
        y += pulse * self.pulse_dir.1;
        let breath_gain = if t_us < cycle.hold_start_us {
            1.0
        } else {
            libm::exp(-((t_us - cycle.hold_start_us) as f64 / 1e6) / BREATH_HOLD_TAU_S)
        };
        y += self.breath_mm * breath_gain * libm::sin(TAU * BREATH_HZ * t_s + cycle.breath_phase);
        let flinch = smooth_step(fraction(
            cycle.shot_us - FLINCH_HALF_US,
            cycle.shot_us + FLINCH_HALF_US,
        ));
        x += cycle.flinch.0 * flinch;
        y += cycle.flinch.1 * flinch;
        let base = (
            self.park.0 + (self.mpi.0 - self.park.0) * envelope,
            self.park.1 + (self.mpi.1 - self.park.1) * envelope,
        );
        let mut aim = (base.0 + envelope * x, base.1 + envelope * y);
        if let Some(recoil) = cycle.recoil {
            let flip = recoil.offset_mm(t_us - cycle.shot_us);
            aim.0 += flip * recoil.lateral;
            aim.1 += flip;
        }
        AimPosition {
            x_mm: aim.0,
            y_mm: aim.1,
        }
    }
}

impl Recoil {
    /// Upward muzzle offset `after_us` after the shot, mm.
    fn offset_mm(&self, after_us: i64) -> f64 {
        if after_us <= 0 {
            0.0
        } else if after_us < self.rise_us {
            self.peak_mm * smooth_step(after_us as f64 / self.rise_us as f64)
        } else if after_us < self.rise_us + self.return_us {
            let u = (after_us - self.rise_us) as f64 / self.return_us as f64;
            self.peak_mm * (1.0 - smooth_step(u))
        } else {
            0.0
        }
    }
}

impl Cycle {
    /// A scripted shot: every phase boundary is the shot time.
    fn scripted(index: u32, shot_us: i64) -> Self {
        Self {
            index,
            start_us: shot_us,
            approach_start_us: shot_us,
            hold_start_us: shot_us,
            shot_us,
            follow_end_us: shot_us,
            lift_end_us: shot_us,
            ou_from_us: shot_us,
            ou: Vec::new(),
            tremor_hz: (0.0, 0.0),
            tremor_phase: (0.0, 0.0),
            pulse_hz: 0.0,
            pulse_phase: 0.0,
            breath_phase: 0.0,
            corrections: Vec::new(),
            flinch: (0.0, 0.0),
            recoil: None,
        }
    }

    /// The OU drift at `t_us`: Catmull–Rom interpolation of the 20 Hz
    /// samples (C1 continuous).
    fn drift(&self, t_us: i64) -> (f64, f64) {
        let last = self.ou.len().saturating_sub(1);
        if last == 0 {
            return self.ou.first().copied().unwrap_or((0.0, 0.0));
        }
        let offset = (t_us - self.ou_from_us).max(0);
        let index = ((offset / OU_STEP_US) as usize).min(last);
        let u = ((offset - index as i64 * OU_STEP_US) as f64 / OU_STEP_US as f64).clamp(0.0, 1.0);
        let at = |i: isize| self.ou[i.clamp(0, last as isize) as usize];
        let i = index as isize;
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        let cubic = |a: f64, b: f64, c: f64, d: f64| {
            let (u2, u3) = (u * u, u * u * u);
            0.5 * (2.0 * b
                + (c - a) * u
                + (2.0 * a - 5.0 * b + 4.0 * c - d) * u2
                + (3.0 * b - a - 3.0 * c + d) * u3)
        };
        (cubic(p0.0, p1.0, p2.0, p3.0), cubic(p0.1, p1.1, p2.1, p3.1))
    }
}
