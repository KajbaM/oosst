//! Shooter-like simulated aim (FR-SIM-001, docs/19 §4).
//!
//! The simulated aim is a pure function of session time, so manual shots,
//! automatic shots and replays all read the same trajectory. Time is cut into
//! fixed [`SIMULATOR_CYCLE_US`] cycles. Every cycle is one shot attempt:
//!
//! 1. parked above the target, outside the trace canvas;
//! 2. approach: the aim is lowered onto a per-cycle hold centre, fast at
//!    first and slowly settling at the end;
//! 3. hold: wobble (a sum of incommensurate sinusoids whose slowest terms act
//!    as drift) with an amplitude that decays while the shooter settles;
//! 4. the planned shot, inside the hold;
//! 5. follow-through: a small upward recoil kick that settles back;
//! 6. lift: the aim rises off the target and stays outside the canvas for
//!    longer than the default re-arm time (`trace.outside_hold_ms`).
//!
//! Per-cycle variation (timing, skill, hold offset, wobble phases, kick) is
//! drawn from a ChaCha8 stream keyed by the cycle index (A15), so the motion
//! is deterministic and needs no state. Offsets and wobble scale with the ring
//! width `w` (10-ring to 9-ring radius step) and the approach scales with the
//! outer ring radius, so the same model fits pistol, rifle and 25/50 m cards.
//!
//! The scenario-driven simulator devices (docs/19 §4.1–4.3) use the
//! submodules: [`scenario`] (the file format), [`trajectory`] (the shooter
//! model), [`render`] (camera frames), [`sound`] (microphone PCM) and
//! [`truth`] (the ground-truth export).

use crate::{AimPosition, Target};
use rand_chacha::ChaCha8Rng;
use rand_core::{Rng, SeedableRng};
use std::f64::consts::{PI, TAU};

/// Length of one simulated shot cycle.
pub const SIMULATOR_CYCLE_US: i64 = 11_000_000;

const SEED: u64 = 0x0057_5EED_0051_0001;
/// Session time 0 lies inside cycle 0's approach, with the aim already on the
/// canvas, so a manual shot right after start has an on-target trace.
const START_OFFSET_US: i64 = 660_000;
const FIRST_APPROACH_US: i64 = 2_200_000;
/// Time on target after the shot; longer than `trace.post_shot_ms`.
const FOLLOW_THROUGH_US: i64 = 1_600_000;
/// Park point height in outer-ring radii; the trace canvas half extent is
/// 800/520 ≈ 1.54 outer radii (`LiveTrace::configure_target`).
const PARK_HEIGHT_RADII: f64 = 1.75;
/// Hold-centre offset and wobble standard deviations per axis, in ring
/// widths, for an average-skill cycle.
const HOLD_OFFSET_SIGMA_W: f64 = 0.6;
const WOBBLE_SIGMA_W: f64 = 0.65;
const KICK_TIME_S: f64 = 0.1;
const WOBBLE_HZ_X: [f64; 5] = [0.17, 0.37, 0.71, 1.9, 6.1];
const WOBBLE_HZ_Y: [f64; 5] = [0.13, 0.43, 0.83, 2.3, 5.3];
const WOBBLE_WEIGHT: [f64; 5] = [1.0, 0.75, 0.4, 0.12, 0.03];

/// Planned timeline of one simulated cycle, in session microseconds.
/// `start_us` of cycle 0 is negative (see the start offset above).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimulatorCycle {
    pub index: u64,
    pub start_us: i64,
    pub approach_start_us: i64,
    pub hold_start_us: i64,
    pub shot_us: i64,
    pub lift_start_us: i64,
    pub parked_us: i64,
    pub end_us: i64,
}

/// Per-cycle shape parameters (units noted per field).
struct Shape {
    /// Hold centre, ring widths.
    hold: (f64, f64),
    /// Wobble standard deviation per axis, ring widths.
    wobble: f64,
    /// Extra wobble factor at the start of the hold and its decay time (s).
    settle_gain: f64,
    settle_s: f64,
    phase_x: [f64; 5],
    phase_y: [f64; 5],
    /// Lateral bow of the approach and lift paths, outer radii.
    bow_in: f64,
    bow_out: f64,
    /// Recoil kick peak, ring widths, and its unit direction.
    kick: f64,
    kick_dir: (f64, f64),
}

fn uniform(rng: &mut ChaCha8Rng) -> f64 {
    (rng.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
}

/// Standard normal draw (Box–Muller), clipped to ±3σ.
fn gaussian(rng: &mut ChaCha8Rng) -> f64 {
    let radius = libm::sqrt(-2.0 * libm::log(1.0 - uniform(rng)));
    (radius * libm::cos(TAU * uniform(rng))).clamp(-3.0, 3.0)
}

fn seconds_us(seconds: f64) -> i64 {
    libm::round(seconds * 1_000_000.0) as i64
}

fn plan(index: u64) -> (SimulatorCycle, Shape) {
    let mut rng = ChaCha8Rng::seed_from_u64(SEED);
    rng.set_stream(index);
    let start_us = (index as i64)
        .saturating_mul(SIMULATOR_CYCLE_US)
        .saturating_sub(START_OFFSET_US);
    let park_us = seconds_us(0.4 * uniform(&mut rng));
    let approach_us = seconds_us(2.1 + 0.4 * uniform(&mut rng));
    let (park_us, approach_us) = if index == 0 {
        (0, FIRST_APPROACH_US)
    } else {
        (park_us, approach_us)
    };
    let hold_us = seconds_us(1.4 + 1.4 * uniform(&mut rng));
    let lift_us = seconds_us(1.8 + 0.4 * uniform(&mut rng));
    let approach_start_us = start_us + park_us;
    let hold_start_us = approach_start_us + approach_us;
    let shot_us = hold_start_us + hold_us;
    let lift_start_us = shot_us + FOLLOW_THROUGH_US;
    let cycle = SimulatorCycle {
        index,
        start_us,
        approach_start_us,
        hold_start_us,
        shot_us,
        lift_start_us,
        parked_us: lift_start_us + lift_us,
        end_us: start_us + SIMULATOR_CYCLE_US,
    };

    let skill = 0.65 + 0.7 * uniform(&mut rng);
    let hold = (
        skill * HOLD_OFFSET_SIGMA_W * gaussian(&mut rng),
        skill * HOLD_OFFSET_SIGMA_W * gaussian(&mut rng),
    );
    let settle_gain = 0.8 + 0.8 * uniform(&mut rng);
    let settle_s = 0.5 + 0.4 * uniform(&mut rng);
    let mut phase_x = [0.0; 5];
    let mut phase_y = [0.0; 5];
    for (x, y) in phase_x.iter_mut().zip(&mut phase_y) {
        *x = TAU * uniform(&mut rng);
        *y = TAU * uniform(&mut rng);
    }
    let bow_in = 0.4 * (uniform(&mut rng) - 0.5);
    let bow_out = 0.4 * (uniform(&mut rng) - 0.5);
    let kick = 0.6 * (0.7 + 0.6 * uniform(&mut rng));
    let lateral = 0.5 * (uniform(&mut rng) - 0.3);
    let norm = libm::sqrt(1.0 + lateral * lateral);
    let shape = Shape {
        hold,
        wobble: skill * WOBBLE_SIGMA_W,
        settle_gain,
        settle_s,
        phase_x,
        phase_y,
        bow_in,
        bow_out,
        kick,
        kick_dir: (lateral / norm, 1.0 / norm),
    };
    (cycle, shape)
}

/// Index of the cycle that contains session time `elapsed_us`.
pub fn simulator_cycle_index(elapsed_us: i64) -> u64 {
    (elapsed_us.max(0).saturating_add(START_OFFSET_US) / SIMULATOR_CYCLE_US) as u64
}

/// Planned timeline of cycle `index` (FR-SIM-001).
pub fn simulator_cycle(index: u64) -> SimulatorCycle {
    plan(index).0
}

/// The latest planned automatic shot time in `(after_us, until_us]`, if any.
/// The station fires its automatic shot at exactly this time.
pub fn simulator_shot_due(after_us: i64, until_us: i64) -> Option<i64> {
    if until_us <= after_us || until_us < 0 {
        return None;
    }
    let first = simulator_cycle_index(after_us);
    let last = simulator_cycle_index(until_us);
    (first..=last)
        .rev()
        .map(|index| simulator_cycle(index).shot_us)
        .find(|shot| *shot > after_us && *shot <= until_us)
}

/// Fast-then-settling ease, 0→1 with zero slope at both ends.
pub(crate) fn ease_in(u: f64) -> f64 {
    let rest = 1.0 - u;
    1.0 - rest * rest * rest * (1.0 + 3.0 * u)
}

/// Slow-then-fast ease (mirror of [`ease_in`]), for lifting off the target.
pub(crate) fn ease_out(u: f64) -> f64 {
    1.0 - ease_in(1.0 - u)
}

fn wobble(hz: &[f64; 5], phase: &[f64; 5], t_s: f64) -> f64 {
    let mut sum = 0.0;
    let mut power = 0.0;
    for ((frequency, phase), weight) in hz.iter().zip(phase).zip(WOBBLE_WEIGHT) {
        sum += weight * libm::sin(TAU * frequency * t_s + phase);
        power += weight * weight / 2.0;
    }
    sum / libm::sqrt(power)
}

/// Outer ring radius and ring width `w`, in millimetres.
fn scale(target: &Target) -> (f64, f64) {
    let mut radii: Vec<f64> = target
        .rings
        .iter()
        .map(|ring| ring.diameter_mm / 2.0)
        .filter(|radius| radius.is_finite() && *radius > 0.0)
        .collect();
    radii.sort_by(f64::total_cmp);
    let outer = radii.last().copied().unwrap_or(1.0);
    let width = match radii.as_slice() {
        [inner, next, ..] if next > inner => next - inner,
        _ => outer / 10.0,
    };
    (outer, width)
}

/// Simulated aim point at session time `elapsed_us` (FR-SIM-001).
pub fn simulator_aim(target: &Target, elapsed_us: i64) -> AimPosition {
    let (outer, width) = scale(target);
    let t_us = elapsed_us.max(0);
    let (cycle, shape) = plan(simulator_cycle_index(t_us));
    let since = |mark_us: i64| (t_us - mark_us) as f64 / 1_000_000.0;
    let park = (0.0, PARK_HEIGHT_RADII * outer);
    let hold = (shape.hold.0 * width, shape.hold.1 * width);
    let blend = |from: (f64, f64), to: (f64, f64), e: f64, bow: f64| {
        (
            from.0 + (to.0 - from.0) * e + bow * outer * libm::sin(PI * e),
            from.1 + (to.1 - from.1) * e,
        )
    };
    // Base path and the envelope that fades wobble and kick in and out.
    let (base, envelope) = if t_us < cycle.approach_start_us || t_us >= cycle.parked_us {
        return AimPosition {
            x_mm: park.0,
            y_mm: park.1,
        };
    } else if t_us < cycle.hold_start_us {
        let u = (t_us - cycle.approach_start_us) as f64
            / (cycle.hold_start_us - cycle.approach_start_us) as f64;
        let e = ease_in(u);
        (blend(park, hold, e, shape.bow_in), e)
    } else if t_us < cycle.lift_start_us {
        (hold, 1.0)
    } else {
        let u =
            (t_us - cycle.lift_start_us) as f64 / (cycle.parked_us - cycle.lift_start_us) as f64;
        let e = ease_out(u);
        (blend(hold, park, e, shape.bow_out), 1.0 - e)
    };
    let settle =
        1.0 + shape.settle_gain * libm::exp(-since(cycle.hold_start_us).max(0.0) / shape.settle_s);
    let amplitude = shape.wobble * width * settle;
    let local_s = since(cycle.start_us);
    let mut x = amplitude * wobble(&WOBBLE_HZ_X, &shape.phase_x, local_s);
    let mut y = amplitude * wobble(&WOBBLE_HZ_Y, &shape.phase_y, local_s);
    if t_us > cycle.shot_us {
        let k = since(cycle.shot_us) / KICK_TIME_S;
        let kick = shape.kick * width * k * k * libm::exp(2.0 - 2.0 * k);
        x += kick * shape.kick_dir.0;
        y += kick * shape.kick_dir.1;
    }
    AimPosition {
        x_mm: base.0 + envelope * x,
        y_mm: base.1 + envelope * y,
    }
}

mod disk;
pub mod render;
pub mod scenario;
pub mod script;
pub mod sensor_model;
pub mod sensors;
pub mod sound;
pub mod trajectory;
pub mod truth;

#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod scenario_tests;
#[cfg(test)]
mod sensor_tests;
#[cfg(test)]
mod tests;
