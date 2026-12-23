//! Tests of the hole detection task on synthetic frames (FR-CAL-013,
//! docs/10 §6.6a): the frames that it takes, and each reason why it does
//! not use a hole (A10).

use super::*;
use oosst_core::geometry::Orientation;
use oosst_core::vision::synth::{render, Hole, SynthParams};

/// Pixels per nominal mm of the synthetic camera.
const SCALE: f64 = 1.7;
const PELLET_MM: f64 = 4.5;
const FRAME_MS: u64 = 25;

fn aim(x_mm: f64, y_mm: f64) -> AimPosition {
    AimPosition { x_mm, y_mm }
}

fn transform(zero: AimPosition) -> AimTransform {
    AimTransform {
        orientation: Orientation::default(),
        raw_width_px: 320,
        raw_height_px: 240,
        reference_px: None,
        px_per_mm: SCALE,
        roll_deg: 0.0,
        zero,
    }
}

fn session() -> HoleSession {
    HoleSession {
        target_id: "issf_10m_air_pistol".to_owned(),
        half_mm: 60.0,
        diameter_mm: PELLET_MM,
    }
}

/// The camera, the clock and the watcher of one test.
struct Range {
    watcher: Watcher,
    start: Instant,
    now_ms: u64,
    holes: Vec<(f64, f64)>,
    /// Movement of the disc from frame to frame, px.
    speed_px: f64,
    outcomes: Vec<Outcome>,
}

impl Range {
    fn new() -> Self {
        Self {
            watcher: Watcher::new(transform(aim(0.0, 0.0)), &session()).expect("watcher"),
            start: Instant::now(),
            now_ms: 0,
            holes: Vec::new(),
            speed_px: 0.3,
            outcomes: Vec::new(),
        }
    }

    fn at(&self, ms: u64) -> Instant {
        self.start + Duration::from_millis(ms)
    }

    /// Frames for `ms`, one each 25 ms.
    fn aim_for(&mut self, ms: u64) {
        for _ in 0..ms / FRAME_MS {
            self.now_ms += FRAME_MS;
            let side = f64::from(u32::from((self.now_ms / FRAME_MS).is_multiple_of(2)));
            let (u, v) = (160.0 + self.speed_px * side, 120.0);
            let radius_px = PELLET_MM / 2.0 * SCALE;
            let data = render(&SynthParams {
                width: 320,
                height: 240,
                u,
                v,
                r: 29.75 * SCALE,
                holes: self
                    .holes
                    .iter()
                    .map(|(x, y)| Hole {
                        du_px: x * SCALE,
                        dv_px: -y * SCALE,
                        radius_px,
                    })
                    .collect(),
                seed: self.now_ms,
                ..SynthParams::default()
            });
            let frame = DiscFrame {
                luma: LumaFrame::packed(320, 240, &data).expect("frame"),
                at: self.at(self.now_ms),
                u_px: u,
                v_px: v,
            };
            self.outcomes.extend(self.watcher.frame(&frame));
        }
    }

    /// A shot `late_ms` before now: the message of a shot comes some time
    /// after the shot.
    fn shot(&mut self, shot_id: u32, late_ms: u64) {
        let shot = HoleShot {
            session_id: "s".to_owned(),
            shot_id,
            at: self.at(self.now_ms - late_ms),
            position: aim(0.0, 0.0),
            limit_mm: 20.0,
        };
        self.outcomes.extend(self.watcher.shot(shot));
    }
}

/// The frames before a shot do not have the frames between the shot and
/// its message: they have the new hole.
#[test]
fn fr_cal_013_a_late_shot_message_still_gives_the_hole() {
    let mut range = Range::new();
    range.aim_for(1_000);
    range.holes.push((8.0, 5.0));
    range.aim_for(150);
    range.shot(0, 150);
    range.aim_for(1_000);
    let [(shot, Ok(hole))] = &range.outcomes[..] else {
        panic!("one hole: {:?}", range.outcomes);
    };
    assert_eq!(shot.shot_id, 0);
    let error = libm::hypot(hole.position.x_mm - 8.0, hole.position.y_mm - 5.0);
    assert!(error < 0.35, "{hole:?}");
    assert!(hole.confidence >= HIGH_CONFIDENCE, "{hole:?}");
    // The frames after the first shot are the frames before the second one.
    range.outcomes.clear();
    range.shot(1, 0);
    range.holes.push((-6.0, 9.0));
    range.aim_for(1_000);
    let [(_, Ok(hole))] = &range.outcomes[..] else {
        panic!("second hole: {:?}", range.outcomes);
    };
    let error = libm::hypot(hole.position.x_mm + 6.0, hole.position.y_mm - 9.0);
    assert!(error < 0.35, "{hole:?}");
}

#[test]
fn fr_cal_013_each_shot_without_a_usable_hole_has_a_reason() {
    // No new hole.
    let mut range = Range::new();
    range.aim_for(1_000);
    range.shot(0, 0);
    range.aim_for(1_000);
    assert!(
        matches!(range.outcomes[..], [(_, Err(HoleStatus::NoChange))]),
        "{:?}",
        range.outcomes
    );
    // The next shot comes before the recoil ends.
    range.outcomes.clear();
    range.shot(1, 0);
    range.aim_for(300);
    range.shot(2, 0);
    let [(shot, Err(HoleStatus::NextShot))] = &range.outcomes[..] else {
        panic!("{:?}", range.outcomes);
    };
    assert_eq!(shot.shot_id, 1);
    // The target does not come back: shot 2 ends after 10 s.
    range.outcomes.clear();
    let early = range.at(range.now_ms + 9_000);
    assert!(range.watcher.tick(early).is_none());
    let late = range.at(range.now_ms + 10_001);
    let ended = range.watcher.tick(late);
    assert!(
        matches!(&ended, Some((shot, Err(HoleStatus::FewFrames))) if shot.shot_id == 2),
        "{ended:?}"
    );
    // The frames before the shot are too old: the face can be another one.
    let mut range = Range::new();
    range.aim_for(1_000);
    range.now_ms += 6_000;
    range.holes.push((8.0, 5.0));
    range.shot(0, 0);
    range.aim_for(1_000);
    assert!(
        matches!(range.outcomes[..], [(_, Err(HoleStatus::FewFrames))]),
        "{:?}",
        range.outcomes
    );
    // No steady frames before the shot.
    let mut range = Range::new();
    range.speed_px = 12.0;
    range.aim_for(1_000);
    range.shot(0, 0);
    range.speed_px = 0.3;
    range.holes.push((8.0, 5.0));
    range.aim_for(1_000);
    assert!(
        matches!(range.outcomes[..], [(_, Err(HoleStatus::FewFrames))]),
        "{:?}",
        range.outcomes
    );
}

/// A change of the zero keeps the averages. Another scale starts again.
#[test]
fn fr_cal_013_only_the_zero_can_change_without_a_new_start() {
    let range = Range::new();
    assert!(range.watcher.same(&transform(aim(3.0, 1.0)), &session()));
    let mut other = transform(aim(0.0, 0.0));
    other.px_per_mm = 2.0;
    assert!(!range.watcher.same(&other, &session()));
    let mut rifle = session();
    rifle.half_mm = 25.0;
    assert!(!range.watcher.same(&transform(aim(0.0, 0.0)), &rifle));
}

fn hole_shot(session_id: &str) -> HoleShot {
    HoleShot {
        session_id: session_id.to_owned(),
        shot_id: 0,
        at: Instant::now(),
        position: aim(1.0, 1.0),
        limit_mm: 20.0,
    }
}

fn found(x_mm: f64, y_mm: f64, confidence: f64) -> Result<FoundHole, HoleStatus> {
    Ok(FoundHole {
        position: aim(x_mm, y_mm),
        confidence,
    })
}

#[test]
fn fr_cal_013_only_clear_holes_near_the_shot_move_the_zero() {
    let mut zeroing = Zeroing::default();
    let start = aim(0.0, 0.0);
    let rule = (0.5, 2);
    let shot = hole_shot("a");
    // An unclear hole and a hole outside the ring-8 radius do not count.
    let (result, zero) = zeroing.evaluate(&shot, start, start, found(5.0, 1.0, 0.5), rule);
    assert_eq!((result.status, zero), (HoleStatus::LowConfidence, None));
    assert_eq!((result.holes, result.delta_mm), (0, Some([4.0, 0.0])));
    let (result, zero) = zeroing.evaluate(&shot, start, start, found(25.0, 1.0, 0.9), rule);
    assert_eq!((result.status, zero), (HoleStatus::TooFar, None));
    // Two clear holes 4 mm right: the step is λ × 4 mm.
    let (result, zero) = zeroing.evaluate(&shot, start, start, found(5.0, 1.0, 0.9), rule);
    assert_eq!(
        (result.status, result.holes, zero),
        (HoleStatus::Used, 1, None)
    );
    let (_, zero) = zeroing.evaluate(&shot, start, start, found(5.0, 1.0, 0.9), rule);
    assert_eq!(zero, Some(aim(2.0, 0.0)));
    zeroing.zero = zero;
    // The user changes the zero: the holes before it do not count.
    let user = aim(10.0, 0.0);
    let (result, zero) = zeroing.evaluate(&shot, user, user, found(5.0, 1.0, 0.9), rule);
    assert_eq!((result.holes, zero), (1, None));
    // A new session starts again.
    let (result, zero) = zeroing.evaluate(&hole_shot("b"), user, user, found(5.0, 1.0, 0.9), rule);
    assert_eq!((result.holes, zero), (1, None));
}
