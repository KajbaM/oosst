//! The part of the session in the live-fire hole detection (FR-CAL-013,
//! docs/10 §6.6a): it gives the live shots to the detector task and keeps
//! the results for the user.

use super::view::ShotView;
use super::Actor;
use oosst_core::audio::FireKind;
use oosst_core::AimPosition;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// The running camera session, for the detector.
#[derive(Clone, Debug, PartialEq)]
pub struct HoleSession {
    pub target_id: String,
    /// Half of the side of the area that the detector looks at, nominal mm.
    pub half_mm: f64,
    /// The projectile diameter, nominal mm.
    pub diameter_mm: f64,
}

/// A live shot, for the detector.
#[derive(Clone, Debug, PartialEq)]
pub struct HoleShot {
    pub session_id: String,
    pub shot_id: u32,
    pub at: Instant,
    /// The recorded position.
    pub position: AimPosition,
    /// The largest distance of a used hole from the shot (FR-PAR-012).
    pub limit_mm: f64,
}

/// What happened to a hole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoleStatus {
    /// The hole is in the median of the zero.
    Used,
    LowConfidence,
    /// Farther from the shot than the ring-8 radius.
    TooFar,
    /// The frames before and after the shot do not differ.
    NoChange,
    /// Too few steady frames before or after the shot.
    FewFrames,
    /// The next shot came before the frames were complete.
    NextShot,
    /// The station did not store the new zero.
    ZeroFailed,
}

/// The result of one live shot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HoleResult {
    pub shot_id: u32,
    pub status: HoleStatus,
    /// The hole on the target, nominal mm.
    pub hole_mm: Option<[f64; 2]>,
    /// Hole − recorded shot, nominal mm.
    pub delta_mm: Option<[f64; 2]>,
    pub confidence: Option<f64>,
    /// The holes in the median, and the number that a zero step needs.
    pub holes: usize,
    pub needed: usize,
    /// The step of the zero, nominal mm.
    pub step_mm: Option<[f64; 2]>,
}

/// The hole detection of the session (A10).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HoleDetectionView {
    /// Results per status.
    pub counts: BTreeMap<HoleStatus, u32>,
    /// Steps of the zero.
    pub steps: u32,
    pub last: Option<HoleResult>,
}

impl Actor {
    /// The session of the detector: a running or paused camera session.
    pub(super) fn hole_session(&self) -> Option<HoleSession> {
        if self.snapshot.input_mode != "camera" || self.engine.is_none() {
            return None;
        }
        let target = self.target.as_ref()?;
        let diameter_mm = self.projectile_mm()?;
        let rings = target.rings.iter().map(|ring| ring.diameter_mm);
        let outer = rings.fold(target.black.diameter_mm, f64::max);
        Some(HoleSession {
            target_id: self.snapshot.target_id.clone(),
            half_mm: outer / 2.0 + 2.0 * diameter_mm,
            diameter_mm,
        })
    }

    fn projectile_mm(&self) -> Option<f64> {
        let target = self.target.as_ref()?;
        Some(
            self.snapshot
                .projectile_mm
                .unwrap_or(target.default_projectile_diameter_mm),
        )
    }

    /// Gives a new live audio shot to the detector. It never waits (A4).
    /// The detector ignores the shots while the setting is off.
    pub(super) fn offer_hole_shot(&self, shot: &ShotView) {
        let live = shot
            .fire_mode
            .is_some_and(|mode| mode.fire_kind() == FireKind::Live);
        let (Some(sender), Some(origin), Some(session_id), Some(target)) = (
            self.hole_shots.as_ref(),
            self.clock_origin,
            self.snapshot.session_id.clone(),
            self.target.as_ref(),
        ) else {
            return;
        };
        if !live || shot.source.as_deref() != Some("audio") {
            return;
        }
        let shot = HoleShot {
            session_id,
            shot_id: shot.id,
            at: origin + Duration::from_micros(shot.t_us.max(0).unsigned_abs()),
            position: AimPosition {
                x_mm: shot.x_mm,
                y_mm: shot.y_mm,
            },
            limit_mm: oosst_core::correction::large_correction_limit_mm(target),
        };
        if sender.try_send(shot).is_err() {
            tracing::warn!("the hole detection did not take a shot");
        }
    }

    pub(super) fn hole_result(&mut self, result: HoleResult) {
        let view = self
            .snapshot
            .hole_detection
            .get_or_insert_with(HoleDetectionView::default);
        *view.counts.entry(result.status).or_insert(0) += 1;
        view.steps += u32::from(result.step_mm.is_some());
        view.last = Some(result);
        self.mark_changed();
    }
}
