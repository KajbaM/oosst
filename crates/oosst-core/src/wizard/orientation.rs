//! Orientation step of the calibration wizard (FR-CAL-002, docs/10 §3,
//! §6.1).
//!
//! The user moves the muzzle to the right, then up. The step finds each
//! move in the raw detections: the target centre moves by at least
//! [`move_min_px`] from the start point and then stays still for
//! [`STILL_US`]. The start point comes only from a gun that is still, so the
//! lift of the gun is not a move. It follows the slow drift of the hold, so
//! the wobble of a shooter is not a move. The step maps each raw move through the current orientation and roll to the aim direction.
//! The right move must give +x and the up move +y. If not, the step
//! proposes the rotation and the mirror that give +x and +y.

use super::WizardSample;
use crate::geometry::{rotate, AimPosition, Orientation, Rotation};
use crate::settings::OrientationSettings;
use serde::Serialize;
use std::collections::VecDeque;

/// Smallest move of the target centre that counts, in radii of the black
/// disc.
pub const MOVE_MIN_RADII: f64 = 1.0;
/// The part of the room between the disc and the edge of the image that a
/// move must use at most. It limits the smallest move for a large disc.
pub const MOVE_ROOM_FRACTION: f64 = 0.5;
/// The smallest move for a disc that fills the image, in radii.
pub const MOVE_FLOOR_RADII: f64 = 0.3;
/// The gun is still enough for the start point: largest spread of the
/// samples of [`STILL_US`], as a fraction of the smallest move.
pub const START_STILL_FRACTION: f64 = 0.25;
/// Time constant with which the start point follows the hold, µs.
pub const START_FOLLOW_US: f64 = 2_000_000.0;
/// Time that the target centre must stay still after a move, µs.
pub const STILL_US: i64 = 300_000;
/// Largest spread of the still samples, as a fraction of the move length.
pub const STILL_FRACTION: f64 = 0.15;

/// The move that the step waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OrientationPhase {
    Right,
    Up,
    Done,
}

/// One move in aim directions: x right, y up, in oriented px.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Move {
    pub x_px: f64,
    pub y_px: f64,
}

/// The result of the step.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OrientationResult {
    /// The right move with the current orientation and roll.
    pub right_px: Move,
    /// The up move with the current orientation and roll.
    pub up_px: Move,
    /// The right move gives +x.
    pub right_ok: bool,
    /// The up move gives +y.
    pub up_ok: bool,
    /// The orientation that gives +x and +y. It is the current orientation
    /// when both moves are correct. `None` when no orientation fits, for
    /// example when the two moves are not perpendicular.
    pub proposal: Option<OrientationSettings>,
}

/// The smallest move of the target centre that counts, raw px, for a disc
/// with the radius `r_px` in a frame of `width` × `height`.
pub fn move_min_px(r_px: f64, (width, height): (u32, u32)) -> f64 {
    let room = f64::from(width.min(height)) / 2.0 - r_px;
    (MOVE_MIN_RADII * r_px)
        .min(MOVE_ROOM_FRACTION * room)
        .max(MOVE_FLOOR_RADII * r_px)
}

/// The state of the orientation step.
#[derive(Clone, Debug)]
pub struct OrientationStep {
    phase: OrientationPhase,
    /// The start point of the move, raw px, from a gun that is still.
    start: Option<(f64, f64)>,
    /// Time of the last sample, µs.
    last_us: i64,
    recent: VecDeque<WizardSample>,
    moves: Vec<(f64, f64)>,
    result: Option<OrientationResult>,
}

impl Default for OrientationStep {
    fn default() -> Self {
        Self {
            phase: OrientationPhase::Right,
            start: None,
            last_us: 0,
            recent: VecDeque::new(),
            moves: Vec::new(),
            result: None,
        }
    }
}

/// Aim direction of a raw move with an orientation and a roll.
fn aim_move(
    orientation: Orientation,
    roll_deg: f64,
    raw: (f64, f64),
    width: u32,
    height: u32,
) -> Move {
    let (u0, v0) = orientation.apply(0.0, 0.0, width, height);
    let (u1, v1) = orientation.apply(raw.0, raw.1, width, height);
    // docs/10 §4.3 with s = 1: a_cam = (−Δu, Δv); then R(−φ) (§4.5).
    let a = rotate(
        AimPosition {
            x_mm: -(u1 - u0),
            y_mm: v1 - v0,
        },
        -roll_deg,
    );
    Move {
        x_px: a.x_mm,
        y_px: a.y_mm,
    }
}

fn signs_ok(right: Move, up: Move) -> (bool, bool) {
    (
        right.x_px > 0.0 && right.x_px.abs() > right.y_px.abs(),
        up.y_px > 0.0 && up.y_px.abs() > up.x_px.abs(),
    )
}

impl OrientationStep {
    pub fn phase(&self) -> OrientationPhase {
        self.phase
    }

    pub fn result(&self) -> Option<&OrientationResult> {
        self.result.as_ref()
    }

    /// Adds one valid detection. Returns true when the sample completed a
    /// move.
    pub fn feed(
        &mut self,
        sample: WizardSample,
        current: &OrientationSettings,
        roll_deg: f64,
        frame: (u32, u32),
    ) -> bool {
        if self.phase == OrientationPhase::Done {
            return false;
        }
        let point = (sample.raw_u_px, sample.raw_v_px);
        self.recent.push_back(sample);
        while self
            .recent
            .front()
            .is_some_and(|first| first.t_us < sample.t_us - STILL_US)
        {
            self.recent.pop_front();
        }
        let elapsed_us = (sample.t_us - self.last_us) as f64;
        self.last_us = sample.t_us;
        let covered = self
            .recent
            .front()
            .is_some_and(|first| sample.t_us - first.t_us >= STILL_US * 9 / 10);
        let spread = self
            .recent
            .iter()
            .map(|s| libm::hypot(s.raw_u_px - point.0, s.raw_v_px - point.1))
            .fold(0.0, f64::max);
        let least = move_min_px(sample.r_px, frame);
        let still = covered && spread <= START_STILL_FRACTION * least;
        let Some(start) = self.start else {
            self.start = still.then_some(point);
            return false;
        };
        let moved = (point.0 - start.0, point.1 - start.1);
        let length = libm::hypot(moved.0, moved.1);
        if length < least {
            if still {
                let share = (elapsed_us / START_FOLLOW_US).clamp(0.0, 1.0);
                self.start = Some((start.0 + share * moved.0, start.1 + share * moved.1));
            }
            return false;
        }
        if !covered || spread > STILL_FRACTION * length {
            return false;
        }
        self.moves.push(moved);
        self.start = Some(point);
        self.phase = if self.phase == OrientationPhase::Right {
            OrientationPhase::Up
        } else {
            OrientationPhase::Done
        };
        if self.phase == OrientationPhase::Done {
            self.result = Some(self.evaluate(current, roll_deg, frame));
        }
        true
    }

    fn evaluate(
        &self,
        current: &OrientationSettings,
        roll_deg: f64,
        (width, height): (u32, u32),
    ) -> OrientationResult {
        let (right_raw, up_raw) = (self.moves[0], self.moves[1]);
        let check = |orientation: Orientation| {
            let right = aim_move(orientation, roll_deg, right_raw, width, height);
            let up = aim_move(orientation, roll_deg, up_raw, width, height);
            (right, up, signs_ok(right, up))
        };
        let present = Orientation::from_settings(current).unwrap_or_default();
        let (right_px, up_px, (right_ok, up_ok)) = check(present);
        let proposal = if right_ok && up_ok {
            Some(current.clone())
        } else {
            [
                Rotation::R0,
                Rotation::Cw90,
                Rotation::R180,
                Rotation::Cw270,
            ]
            .into_iter()
            .flat_map(|rotate| [false, true].map(|mirror_h| (rotate, mirror_h)))
            .find(|&(rotate, mirror_h)| {
                let candidate = Orientation {
                    rotate,
                    mirror_h,
                    mirror_v: false,
                };
                check(candidate).2 == (true, true)
            })
            .map(|(rotate, mirror_h)| OrientationSettings {
                rotate: match rotate {
                    Rotation::R0 => 0,
                    Rotation::Cw90 => 90,
                    Rotation::R180 => 180,
                    Rotation::Cw270 => 270,
                },
                mirror_h,
                mirror_v: false,
            })
        };
        OrientationResult {
            right_px,
            up_px,
            right_ok,
            up_ok,
            proposal,
        }
    }
}
