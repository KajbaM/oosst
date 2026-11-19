//! Scripted aim paths of calibration scenarios (FR-SIM-001, docs/19 §4.4).
//!
//! A script replaces the shooter model with known motion: waypoints of the
//! true aim and shots at fixed times. Calibration tests use scripts for
//! sweeps, taps and calibration shots, because the truth values are then
//! exact: the path, the camera roll and orientation, the A/V offset and
//! the shot positions.

use super::scenario::seconds_to_us;
use crate::AimPosition;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Rise time of a tap jolt, µs.
const JOLT_RISE_US: i64 = 10_000;
/// Return time of a tap jolt, µs.
const JOLT_RETURN_US: i64 = 100_000;

/// One waypoint of the true aim.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Waypoint {
    pub t_s: f64,
    pub x_mm: f64,
    pub y_mm: f64,
}

/// One scripted shot or tap.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScriptShot {
    pub t_s: f64,
    /// Camera jolt of a tap: the aim moves by this offset at a constant
    /// speed in 10 ms from the jolt start, then returns in 100 ms.
    /// Default: no jolt.
    #[serde(default)]
    pub jolt_mm: [f64; 2],
    /// Start of the jolt after the shot time, ms. A tap scenario uses it
    /// for the jitter of the video delay (FR-CAL-006). Default: 0.
    #[serde(default)]
    pub jolt_delay_ms: f64,
}

/// Largest jolt delay, ms.
const MAX_JOLT_DELAY_MS: f64 = 100.0;

impl ScriptShot {
    /// Start of the jolt, µs of script time.
    pub fn jolt_start_us(&self) -> i64 {
        seconds_to_us(self.t_s) + libm::round(self.jolt_delay_ms * 1000.0) as i64
    }
}

/// A scripted scenario (`script`): the aim moves between the waypoints
/// with a raised-cosine ease. Before the first and after the last waypoint
/// the aim stays at that waypoint.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    pub path: Vec<Waypoint>,
    #[serde(default)]
    pub shots: Vec<ScriptShot>,
}

fn ease(u: f64) -> f64 {
    0.5 - 0.5 * libm::cos(PI * u.clamp(0.0, 1.0))
}

impl Script {
    /// Checks the waypoints and the shots.
    pub fn validate(&self, duration_s: f64) -> Result<(), String> {
        if self.path.is_empty() {
            return Err("script.path is empty".to_owned());
        }
        let times = self.path.iter().map(|point| point.t_s);
        let shots = self.shots.iter().map(|shot| shot.t_s);
        for (name, list) in [
            ("script.path", times.collect::<Vec<_>>()),
            ("script.shots", shots.collect()),
        ] {
            if list
                .iter()
                .any(|t| !t.is_finite() || *t < 0.0 || *t > duration_s)
                || list.windows(2).any(|pair| pair[0] >= pair[1])
            {
                return Err(format!("{name} times must increase inside [0, duration_s]"));
            }
        }
        let finite = self
            .path
            .iter()
            .flat_map(|point| [point.x_mm, point.y_mm])
            .chain(self.shots.iter().flat_map(|shot| shot.jolt_mm))
            .all(|value| value.is_finite() && value.abs() <= 1000.0);
        if !self.shots.iter().all(|shot| {
            shot.jolt_delay_ms.is_finite() && shot.jolt_delay_ms.abs() <= MAX_JOLT_DELAY_MS
        }) {
            return Err("script.shots jolt_delay_ms must be within ±100 ms".to_owned());
        }
        if finite {
            Ok(())
        } else {
            Err("script positions must be finite and within ±1000 mm".to_owned())
        }
    }

    /// Shot times, µs of scenario time.
    pub fn shot_times_us(&self) -> Vec<i64> {
        self.shots
            .iter()
            .map(|shot| seconds_to_us(shot.t_s))
            .collect()
    }

    /// The true aim at scenario time `t_us`.
    pub fn aim_at(&self, t_us: i64) -> AimPosition {
        let t_s = t_us as f64 / 1e6;
        let after = self.path.partition_point(|point| point.t_s <= t_s);
        let (x, y) = match (after.checked_sub(1), self.path.get(after)) {
            (Some(index), Some(next)) => {
                let from = &self.path[index];
                let u = ease((t_s - from.t_s) / (next.t_s - from.t_s));
                (
                    from.x_mm + (next.x_mm - from.x_mm) * u,
                    from.y_mm + (next.y_mm - from.y_mm) * u,
                )
            }
            (Some(index), None) => (self.path[index].x_mm, self.path[index].y_mm),
            (None, _) => self
                .path
                .first()
                .map_or((0.0, 0.0), |point| (point.x_mm, point.y_mm)),
        };
        let (mut jx, mut jy) = (0.0, 0.0);
        for shot in &self.shots {
            let since = t_us - shot.jolt_start_us();
            let gain = if since <= 0 {
                0.0
            } else if since < JOLT_RISE_US {
                // A constant speed: a sudden start, as from a tap.
                since as f64 / JOLT_RISE_US as f64
            } else {
                1.0 - ease((since - JOLT_RISE_US) as f64 / JOLT_RETURN_US as f64)
            };
            jx += shot.jolt_mm[0] * gain;
            jy += shot.jolt_mm[1] * gain;
        }
        AimPosition {
            x_mm: x + jx,
            y_mm: y + jy,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::scenario::Scenario;
    use super::super::sound::scheduled_sounds;
    use super::super::trajectory::{Phase, Trajectory};
    use super::super::truth::ground_truth;
    use crate::geometry::mpi_zero_delta;
    use crate::{AimPosition, Target};

    const AP: &str = include_str!("../../../../oosst-spec/data/targets/issf_10m_air_pistol.json");
    const HORIZONTAL: &str =
        include_str!("../../../../testdata/scenarios/cal_sweep_horizontal.json");
    const VERTICAL: &str = include_str!("../../../../testdata/scenarios/cal_sweep_vertical.json");
    const RIGHT_UP: &str = include_str!("../../../../testdata/scenarios/cal_right_up.json");
    const TAPS: &str = include_str!("../../../../testdata/scenarios/cal_taps.json");
    const SHOTS: &str = include_str!("../../../../testdata/scenarios/cal_shots.json");
    const SCALE: &str = include_str!("../../../../testdata/scenarios/cal_scale_lock.json");

    fn load(json: &str) -> (Scenario, Trajectory, Target) {
        let scenario = Scenario::from_json(json).expect("scenario");
        let target = Target::load(AP).expect("target");
        let trajectory = Trajectory::new(&scenario, target.black.diameter_mm);
        (scenario, trajectory, target)
    }

    #[test]
    fn fr_sim_001_calibration_scenarios_load_with_truth_values() {
        // Sweeps: the camera roll is the truth of the roll step.
        for json in [HORIZONTAL, VERTICAL] {
            let (scenario, trajectory, target) = load(json);
            let truth = ground_truth(&scenario, &trajectory, &target, &[], &[], None);
            assert_eq!(truth.roll_deg, 7.0);
            assert!(truth.shots.is_empty());
            assert_eq!(trajectory.phase_at(1_000_000), Phase::Hold);
        }
        let (horizontal, trajectory, _) = load(HORIZONTAL);
        let script = horizontal.script.as_ref().expect("script");
        for point in &script.path {
            let aim = trajectory.aim_at(super::seconds_to_us(point.t_s));
            assert_eq!((aim.x_mm, aim.y_mm), (point.x_mm, point.y_mm));
        }
        let span = horizontal.duration_s;
        assert!((3.0..=5.0).contains(&span), "a 3 to 5 s sweep");

        // Scale lock: a steady aim at a known scale.
        let (scale, trajectory, target) = load(SCALE);
        let truth = ground_truth(&scale, &trajectory, &target, &[], &[], None);
        assert_eq!(truth.px_per_mm, 2.0);
        assert_eq!(trajectory.aim_at(0), trajectory.aim_at(scale.duration_us()));

        // Right, then up: the orientation step input.
        let (right_up, trajectory, _) = load(RIGHT_UP);
        let start = trajectory.aim_at(0);
        let right = trajectory.aim_at(2_000_000);
        let up = trajectory.aim_at(right_up.duration_us());
        assert!(right.x_mm - start.x_mm > 20.0 && (right.y_mm - start.y_mm).abs() < 1e-9);
        assert!(up.y_mm - right.y_mm > 20.0 && (up.x_mm - right.x_mm).abs() < 1e-9);

        // Taps: 6 jolts, the sound 12 ms before the video onset, with a
        // jitter of the video delay of at most 1 ms.
        let (taps, trajectory, target) = load(TAPS);
        let sounds = scheduled_sounds(&taps, &trajectory);
        let truth = ground_truth(&taps, &trajectory, &target, &sounds, &[], None);
        assert_eq!(truth.av_offset_us, 12_000);
        assert_eq!(truth.shots.len(), 6);
        let script = taps.script.as_ref().expect("script");
        let mut delays_us = Vec::new();
        for (shot, tap) in truth.shots.iter().zip(&script.shots) {
            assert_eq!(shot.onset_us, shot.t_us - 12_000);
            let start_us = tap.jolt_start_us();
            assert!((start_us - shot.t_us).abs() <= 1_000, "1 ms jitter");
            delays_us.push(start_us - shot.t_us);
            assert_eq!(trajectory.aim_at(start_us), trajectory.aim_at(start_us - 1));
            let jolted = trajectory.aim_at(start_us + 10_000);
            assert!((jolted.y_mm - trajectory.aim_at(start_us).y_mm).abs() > 0.5);
        }
        assert!(delays_us.iter().any(|delay| *delay != 0), "the taps jitter");
        // The tap step ignores a sound less than 1 s after a tap. The
        // detected audio onsets jitter, so the taps keep a margin.
        for pair in truth.shots.windows(2) {
            let spacing_us = pair[1].onset_us - pair[0].onset_us;
            assert!(
                spacing_us >= crate::wizard::TAP_MIN_SPACING_US + 250_000,
                "tap spacing {spacing_us} µs"
            );
        }

        // Calibration shots: AT-CAL-06 positions, the zero changes by (−2, −2).
        let (shots, trajectory, target) = load(SHOTS);
        let truth = ground_truth(&shots, &trajectory, &target, &[], &[], None);
        let positions: Vec<AimPosition> = truth
            .shots
            .iter()
            .map(|shot| AimPosition {
                x_mm: shot.x_mm,
                y_mm: shot.y_mm,
            })
            .collect();
        let rounded: Vec<(f64, f64)> = positions
            .iter()
            .map(|p| {
                (
                    libm::round(p.x_mm * 1e6) / 1e6,
                    libm::round(p.y_mm * 1e6) / 1e6,
                )
            })
            .collect();
        assert_eq!(rounded, [(1.0, 1.0), (3.0, 1.0), (2.0, 4.0)]);
        let centre = AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        };
        let delta = mpi_zero_delta(&positions, centre).expect("mpi");
        assert!((delta.x_mm + 2.0).abs() < 1e-9 && (delta.y_mm + 2.0).abs() < 1e-9);

        // A script needs the matching shot count.
        let mut value: serde_json::Value = serde_json::from_str(SHOTS).expect("json");
        value["shots"]["count"] = 2.into();
        assert!(Scenario::from_json(&value.to_string())
            .expect_err("count")
            .contains("script"));
    }

    #[test]
    fn fr_sim_001_script_runs_from_its_origin() {
        // The station moves script time 0 to session time 0 (docs/19 §4.5).
        let (taps, trajectory, target) = load(TAPS);
        let origin_us = 7_250_000;
        let moved = trajectory.with_script_origin(origin_us);
        for t_us in [-1_000_000, 0, 1_234_567, 3_000_000, 20_000_000] {
            assert_eq!(moved.aim_at(t_us + origin_us), trajectory.aim_at(t_us));
        }
        // Before the origin, the aim holds the first waypoint.
        assert_eq!(moved.aim_at(0), trajectory.aim_at(-origin_us));
        // The shots and their sounds move with the script.
        let shots: Vec<i64> = trajectory.cycles().iter().map(|c| c.shot_us).collect();
        let moved_shots: Vec<i64> = moved
            .cycles()
            .iter()
            .map(|c| c.shot_us - origin_us)
            .collect();
        assert_eq!(moved_shots, shots);
        let sounds = scheduled_sounds(&taps, &trajectory);
        let moved_sounds = scheduled_sounds(&taps, &moved);
        for (sound, moved) in sounds.iter().zip(&moved_sounds) {
            assert_eq!(moved.onset_us - origin_us, sound.onset_us);
        }
        let truth = ground_truth(&taps, &moved, &target, &moved_sounds, &[], None);
        assert_eq!(truth.shots[0].t_us, shots[0] + origin_us);
        // A second origin replaces the first one.
        assert_eq!(
            moved.with_script_origin(0).aim_at(1_500_000),
            trajectory.aim_at(1_500_000)
        );
    }
}
