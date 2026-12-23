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
    pub session_id: String,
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
    /// The zero in the position.
    pub zero: AimPosition,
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
    /// The detector did not run for the full time: it had no calibration, or
    /// the session ended, or the camera, the target, the calibration or the
    /// setting changed.
    NotWatched,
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

impl HoleResult {
    pub(crate) fn without_hole(shot_id: u32, status: HoleStatus, needed: usize) -> Self {
        Self {
            shot_id,
            status,
            hole_mm: None,
            delta_mm: None,
            confidence: None,
            holes: 0,
            needed,
            step_mm: None,
        }
    }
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
        let active = matches!(self.snapshot.status.as_str(), "running" | "paused");
        if !active || self.snapshot.input_mode != "camera" {
            return None;
        }
        let session_id = self.snapshot.session_id.clone()?;
        let target = self.target.as_ref()?;
        let diameter_mm = self.projectile_mm()?;
        let rings = target.rings.iter().map(|ring| ring.diameter_mm);
        let outer = rings.fold(target.black.diameter_mm, f64::max);
        Some(HoleSession {
            session_id,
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
    pub(super) fn offer_hole_shot(&self, shot: &ShotView, zero: Option<AimPosition>) {
        let live = shot
            .fire_mode
            .is_some_and(|mode| mode.fire_kind() == FireKind::Live);
        let (Some(sender), Some(origin), Some(session_id), Some(target), Some(zero)) = (
            self.hole_shots.as_ref(),
            self.clock_origin,
            self.snapshot.session_id.clone(),
            self.target.as_ref(),
            zero,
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
            zero,
            limit_mm: oosst_core::correction::large_correction_limit_mm(target),
        };
        if sender.try_send(shot).is_err() {
            tracing::warn!("the hole detection did not take a shot");
        }
    }

    /// The result of a shot of the session `session_id`. The result comes up
    /// to 10 s after the shot. A session that started in this time does not
    /// have the shot.
    pub(super) fn hole_result(&mut self, session_id: &str, result: HoleResult) {
        if self.snapshot.session_id.as_deref() != Some(session_id) {
            tracing::info!(session_id, ?result, "hole result of an earlier session");
            return;
        }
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

#[cfg(test)]
mod tests {
    use super::super::tests::{act, shot_view, spec};
    use super::*;
    use crate::session_api::default_target;
    use oosst_core::audio::FireMode;
    use tokio::sync::broadcast;

    /// The detector gets the zero that is in the recorded position. The
    /// message of the shot can come after the next change of the zero.
    #[test]
    fn fr_cal_013_a_shot_has_the_zero_of_its_position() {
        let (events, _receiver) = broadcast::channel(64);
        let mut actor = Actor::new(events);
        actor
            .new_session(spec("zero", &default_target(), "camera"))
            .expect("session");
        let (sender, mut shots) = tokio::sync::mpsc::channel(4);
        actor.hole_shots = Some(sender);
        let mut shot = shot_view(1, 3.0, -2.0);
        shot.source = Some("audio".to_owned());
        shot.fire_mode = Some(FireMode::Air);
        let zero = AimPosition {
            x_mm: 1.5,
            y_mm: -0.5,
        };
        actor.offer_hole_shot(&shot, Some(zero));
        let offered = shots.try_recv().expect("live shot");
        assert_eq!((offered.zero, offered.position.x_mm), (zero, 3.0));
        // A shot that has no camera aim is not for the detector.
        actor.offer_hole_shot(&shot, None);
        assert!(shots.try_recv().is_err());
    }

    /// The result of a hole can come after the start of the next session.
    #[test]
    fn fr_cal_013_a_session_does_not_take_the_result_of_another_session() {
        let (events, _receiver) = broadcast::channel(64);
        let mut actor = Actor::new(events);
        let mut start = |title: &str| {
            let new = spec(title, &default_target(), "camera");
            actor.new_session(new).expect("session");
            let session = actor.hole_session().expect("camera session");
            if title == "first" {
                act(&mut actor, "session.end").expect("end");
                assert_eq!(actor.hole_session(), None);
            }
            session.session_id
        };
        let (first, second) = (start("first"), start("second"));
        assert_ne!(first, second);
        let result = HoleResult::without_hole(4, HoleStatus::NoChange, 3);
        actor.hole_result(&first, result.clone());
        assert_eq!(actor.snapshot.hole_detection, None);
        actor.hole_result(&second, result.clone());
        let view = actor.snapshot.hole_detection.expect("one result");
        assert_eq!(view.counts, BTreeMap::from([(HoleStatus::NoChange, 1)]));
        assert_eq!(view.last, Some(result));
    }
}
