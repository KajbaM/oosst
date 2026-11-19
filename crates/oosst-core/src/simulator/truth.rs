//! Ground-truth export of a scenario (FR-SIM-002, docs/19 §3.2, §4.2).
//!
//! Tests compare the station output with these values: the true shot time
//! and position of every planned shot, the true sound onsets, the events
//! and faults, and the true aim path sampled at a fixed step.

use super::scenario::{Event, Orientation, Scenario, TRUTH_SCHEMA};
use super::sound::SoundEvent;
use super::trajectory::{Phase, Trajectory};
use crate::{score_shot, Target};
use serde::Serialize;

/// The truth of one planned shot.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TruthShot {
    /// 1-based shot number in the scenario.
    pub number: u32,
    /// True shot time, µs of scenario time.
    pub t_us: i64,
    /// True onset of the shot sound, µs of scenario time.
    pub onset_us: i64,
    pub x_mm: f64,
    pub y_mm: f64,
    /// Score of the true position with the target's default projectile.
    pub score_int: Option<u8>,
    pub score_tenths: Option<u16>,
}

/// The true aim path at a fixed step.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TruthPath {
    pub from_us: i64,
    pub step_us: i64,
    pub x_mm: Vec<f64>,
    pub y_mm: Vec<f64>,
    pub phase: Vec<Phase>,
}

/// The ground-truth document (`oosst.sim.truth.v1`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GroundTruth {
    pub schema: &'static str,
    pub name: String,
    pub seed: u64,
    pub target_id: String,
    pub px_per_mm: f64,
    /// Camera mounting orientation (docs/10 §3).
    pub orientation: Orientation,
    /// Camera roll φ, degrees (docs/10 §4.5).
    pub roll_deg: f64,
    pub av_offset_us: i64,
    pub shots: Vec<TruthShot>,
    pub sounds: Vec<SoundEvent>,
    pub events: Vec<Event>,
    pub path: Option<TruthPath>,
}

/// Most samples in one path export.
pub const MAX_PATH_SAMPLES: i64 = 200_000;

/// Builds the ground truth. `path` is `(from_us, to_us, step_us)`; the
/// sample count is limited to [`MAX_PATH_SAMPLES`].
pub fn ground_truth(
    scenario: &Scenario,
    trajectory: &Trajectory,
    target: &Target,
    sounds: &[SoundEvent],
    events: &[Event],
    path: Option<(i64, i64, i64)>,
) -> GroundTruth {
    let av_offset_us = libm::round(scenario.audio.av_offset_ms * 1000.0) as i64;
    let shots = trajectory
        .cycles()
        .iter()
        .map(|cycle| {
            let aim = trajectory.aim_at(cycle.shot_us);
            let score = score_shot(
                target,
                aim.x_mm,
                aim.y_mm,
                target.default_projectile_diameter_mm,
            )
            .ok();
            TruthShot {
                number: cycle.index + 1,
                t_us: cycle.shot_us,
                onset_us: cycle.shot_us - av_offset_us,
                x_mm: aim.x_mm,
                y_mm: aim.y_mm,
                score_int: score.as_ref().map(|score| score.score_int),
                score_tenths: score.map(|score| score.score_tenths),
            }
        })
        .collect();
    let path = path.map(|(from_us, to_us, step_us)| {
        let step_us = step_us.max(1);
        let count = ((to_us - from_us) / step_us + 1).clamp(0, MAX_PATH_SAMPLES);
        let mut out = TruthPath {
            from_us,
            step_us,
            x_mm: Vec::with_capacity(count as usize),
            y_mm: Vec::with_capacity(count as usize),
            phase: Vec::with_capacity(count as usize),
        };
        for k in 0..count {
            let t_us = from_us + k * step_us;
            let aim = trajectory.aim_at(t_us);
            out.x_mm.push(aim.x_mm);
            out.y_mm.push(aim.y_mm);
            out.phase.push(trajectory.phase_at(t_us));
        }
        out
    });
    GroundTruth {
        schema: TRUTH_SCHEMA,
        name: scenario.name.clone(),
        seed: scenario.seed,
        target_id: scenario.target_id.clone(),
        px_per_mm: scenario.px_per_mm,
        orientation: scenario.orientation.clone(),
        roll_deg: scenario.camera.roll_deg,
        av_offset_us,
        shots,
        sounds: sounds.to_vec(),
        events: events.to_vec(),
        path,
    }
}
