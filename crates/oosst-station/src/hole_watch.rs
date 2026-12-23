//! Live-fire hole detection with automatic zero updates (FR-CAL-013,
//! docs/10 §6.6a). Off by default (`calibration.hole_detection.enabled`).
//!
//! The task looks at the newest camera frame about 40 times per second.
//! It never waits for the camera pipeline and the pipeline never waits for
//! it (A4). [`Watcher`] averages the steady frames before a live shot and
//! the steady frames after it. The core finds the hole and calculates the
//! zero. The session actor gets each result for the user (A10), and a new
//! zero takes the path of a manual zero change with the scope `from_now`.

use crate::session_actor::hole::{HoleResult, HoleSession, HoleShot, HoleStatus};
use crate::session_actor::Command;
use crate::AppState;
use oosst_core::geometry::{AimTransform, HoleZero};
use oosst_core::vision::hole::{
    find_hole, FoundHole, NoHole, TargetPatch, TargetToImage, HIGH_CONFIDENCE, MIN_FRAMES,
};
use oosst_core::vision::LumaFrame;
use oosst_core::AimPosition;
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

/// The time between two looks at the newest frame.
const PERIOD: Duration = Duration::from_millis(25);
/// The time between two reads of the settings and the session.
const CHECK_PERIOD: Duration = Duration::from_millis(500);
/// Frames of one part of the average before the shot. A shot removes the
/// parts that are not older than the shot.
const PART_FRAMES: u16 = 8;
/// Parts before the shot. With the period of the task they hold about
/// 1.2 s, so a late shot message still has frames before the shot.
const PARTS: usize = 6;
/// Frames of the average after the shot.
const AFTER_FRAMES: u16 = 10;
/// Older frames are not frames before the shot: the user can put up another
/// target face between two shots.
const MAX_AGE: Duration = Duration::from_secs(5);
/// A part does not continue after a longer pause of the steady frames, for
/// the same reason.
const PART_GAP: Duration = Duration::from_secs(1);
/// The frames before the shot end this time before it.
const BEFORE_MARGIN: Duration = Duration::from_millis(20);
/// The frames after the shot start this time after it: the recoil and the
/// swing of a hanging target end.
const SETTLE: Duration = Duration::from_millis(500);
/// The target must be back in this time after the shot.
const DEADLINE: Duration = Duration::from_secs(10);
/// A frame is steady when the target moves slower than this speed, mm/s.
/// At 2 ms exposure the motion blur is then below 0.3 mm.
const STEADY_MM_S: f64 = 150.0;

/// A camera frame with the disc centre that the tracker found in it.
pub(crate) struct DiscFrame<'a> {
    pub luma: LumaFrame<'a>,
    pub at: Instant,
    pub u_px: f64,
    pub v_px: f64,
}

/// The averages of a part of the time before a shot.
struct Part {
    patch: TargetPatch,
    until: Instant,
}

/// A live shot that waits for the frames after it.
struct Pending {
    shot: HoleShot,
    before: TargetPatch,
    after: TargetPatch,
}

/// The end of the wait for a hole.
#[derive(Debug)]
struct Outcome {
    shot: HoleShot,
    found: Result<FoundHole, HoleStatus>,
}

impl Pending {
    fn end(self, status: HoleStatus) -> Outcome {
        Outcome {
            shot: self.shot,
            found: Err(status),
        }
    }
}

/// Collects the frames for one session, camera, target and calibration.
struct Watcher {
    session_id: String,
    target_id: String,
    transform: AimTransform,
    map: TargetToImage,
    half_mm: f64,
    diameter_mm: f64,
    parts: VecDeque<Part>,
    last: Option<(Instant, f64, f64)>,
    pending: Option<Pending>,
}

impl Watcher {
    fn new(transform: AimTransform, session: &HoleSession) -> Option<Self> {
        Some(Self {
            session_id: session.session_id.clone(),
            target_id: session.target_id.clone(),
            map: TargetToImage::new(&transform).ok()?,
            transform,
            half_mm: session.half_mm,
            diameter_mm: session.diameter_mm,
            parts: VecDeque::new(),
            last: None,
            pending: None,
        })
    }

    /// The zero does not change the grid.
    fn same(&self, transform: &AimTransform, session: &HoleSession) -> bool {
        let mut other = transform.clone();
        other.zero = self.transform.zero;
        other == self.transform
            && session.session_id == self.session_id
            && session.target_id == self.target_id
            && session.half_mm == self.half_mm
            && session.diameter_mm == self.diameter_mm
    }

    fn patch(&self) -> TargetPatch {
        TargetPatch::new(self.half_mm, self.diameter_mm)
    }

    /// The detector stops: a shot that waits gets no hole.
    fn stop(self) -> Option<Outcome> {
        self.pending
            .map(|pending| pending.end(HoleStatus::NotWatched))
    }

    /// A new live shot. Returns the shot that still waited: its frames
    /// after the shot are not complete.
    fn shot(&mut self, shot: HoleShot) -> Option<Outcome> {
        let missed = self
            .pending
            .take()
            .map(|pending| pending.end(HoleStatus::NextShot));
        let mut before = self.patch();
        for part in self.parts.drain(..) {
            if part.until + BEFORE_MARGIN <= shot.at && shot.at <= part.until + MAX_AGE {
                before.merge(&part.patch);
            }
        }
        self.pending = Some(Pending {
            shot,
            before,
            after: self.patch(),
        });
        missed
    }

    /// The next frame. Returns the result when it completes a shot.
    fn frame(&mut self, frame: &DiscFrame<'_>) -> Option<Outcome> {
        let last = self.last.replace((frame.at, frame.u_px, frame.v_px));
        let steady = last.is_some_and(|(at, u, v)| {
            let dt = frame.at.saturating_duration_since(at).as_secs_f64();
            let moved = libm::hypot(frame.u_px - u, frame.v_px - v) / self.transform.px_per_mm;
            dt > 0.0 && dt < 0.2 && moved / dt < STEADY_MM_S
        });
        if !steady {
            return None;
        }
        let Some(pending) = self.pending.as_mut() else {
            if self.parts.back().is_none_or(|part| {
                part.patch.frames() >= PART_FRAMES
                    || frame.at.saturating_duration_since(part.until) > PART_GAP
            }) {
                // The oldest part gives its memory to the new part.
                let mut patch = if self.parts.len() >= PARTS {
                    self.parts.pop_front().map(|part| part.patch)
                } else {
                    None
                }
                .unwrap_or_else(|| self.patch());
                patch.clear();
                self.parts.push_back(Part {
                    patch,
                    until: frame.at,
                });
            }
            let part = self.parts.back_mut()?;
            part.patch
                .add(&frame.luma, frame.u_px, frame.v_px, &self.map);
            part.until = frame.at;
            return None;
        };
        if frame.at < pending.shot.at + SETTLE {
            return None;
        }
        pending
            .after
            .add(&frame.luma, frame.u_px, frame.v_px, &self.map);
        if pending.after.frames() < AFTER_FRAMES {
            return None;
        }
        let pending = self.pending.take()?;
        let found =
            find_hole(&pending.before, &pending.after, self.diameter_mm).map_err(|reason| {
                match reason {
                    NoHole::FewFrames => HoleStatus::FewFrames,
                    NoHole::NoChange => HoleStatus::NoChange,
                }
            });
        // These frames have the new hole: they are the first part before
        // the next shot.
        self.parts.push_back(Part {
            patch: pending.after,
            until: frame.at,
        });
        Some(Outcome {
            shot: pending.shot,
            found,
        })
    }

    /// Ends the wait when the target does not come back in time.
    fn tick(&mut self, now: Instant) -> Option<Outcome> {
        let late = self
            .pending
            .as_ref()
            .is_some_and(|pending| now.saturating_duration_since(pending.shot.at) > DEADLINE);
        if !late {
            return None;
        }
        self.pending
            .take()
            .map(|pending| pending.end(HoleStatus::FewFrames))
    }
}

/// The holes of the session and the zero that they give.
#[derive(Default)]
struct Zeroing {
    session_id: String,
    history: HoleZero,
    /// The zero after the last step. Another zero is a change of the user
    /// or of a recalibration: the history starts again.
    zero: Option<AimPosition>,
}

impl Zeroing {
    /// The result for the user, and the new zero.
    fn evaluate(
        &mut self,
        outcome: &Outcome,
        current: AimPosition,
        (lambda, k): (f64, usize),
    ) -> (HoleResult, Option<AimPosition>) {
        let shot = &outcome.shot;
        if self.session_id != shot.session_id || self.zero.is_some_and(|zero| zero != current) {
            self.history.clear();
            self.session_id.clone_from(&shot.session_id);
        }
        self.zero = Some(current);
        let mut result = HoleResult::without_hole(shot.shot_id, HoleStatus::Used, k);
        let mut new_zero = None;
        match &outcome.found {
            Err(status) => result.status = *status,
            Ok(hole) => {
                let delta = [
                    hole.position.x_mm - shot.position.x_mm,
                    hole.position.y_mm - shot.position.y_mm,
                ];
                result.hole_mm = Some([hole.position.x_mm, hole.position.y_mm]);
                result.delta_mm = Some(delta);
                result.confidence = Some(hole.confidence);
                if hole.confidence < HIGH_CONFIDENCE {
                    result.status = HoleStatus::LowConfidence;
                } else if libm::hypot(delta[0], delta[1]) > shot.limit_mm {
                    result.status = HoleStatus::TooFar;
                } else {
                    new_zero = self.history.add(
                        hole.position,
                        shot.position,
                        shot.zero,
                        current,
                        lambda,
                        k,
                    );
                }
            }
        }
        result.holes = self.history.holes();
        (result, new_zero)
    }
}

/// Runs the hole detection of the station.
pub async fn run(state: AppState) {
    let (sender, mut shots) = mpsc::channel::<HoleShot>(16);
    if state
        .commands
        .send(Command::HoleShots(sender))
        .await
        .is_err()
    {
        return;
    }
    let mut zeroing = Zeroing::default();
    let mut watched: Option<(String, Watcher)> = None;
    let mut checked_at: Option<Instant> = None;
    let mut last_frame = None;
    loop {
        let mut outcomes = Vec::new();
        if checked_at.is_none_or(|at| at.elapsed() >= CHECK_PERIOD) {
            checked_at = Some(Instant::now());
            let context = context(&state).await;
            watched = match (context, watched.take()) {
                (Some((device, transform, session)), Some((_, old)))
                    if old.same(&transform, &session) =>
                {
                    Some((device, old))
                }
                (context, old) => {
                    outcomes.extend(old.and_then(|(_, old)| old.stop()));
                    context.and_then(|(device, transform, session)| {
                        Some((device, Watcher::new(transform, &session)?))
                    })
                }
            };
        }
        let Some((device, mut active)) = watched.take() else {
            // The camera has no calibration, or no camera session runs.
            // While the setting is off, a shot is not a part of the hole
            // detection.
            while let Ok(shot) = shots.try_recv() {
                if enabled(&state) {
                    outcomes.push(Outcome {
                        shot,
                        found: Err(HoleStatus::NotWatched),
                    });
                }
            }
            for outcome in outcomes {
                conclude(&state, &mut zeroing, &outcome).await;
            }
            tokio::time::sleep(CHECK_PERIOD).await;
            continue;
        };
        while let Ok(shot) = shots.try_recv() {
            outcomes.extend(active.shot(shot));
        }
        let frame = state
            .camera_settings
            .newest_frame(&device)
            .filter(|frame| last_frame != Some(frame.captured_at()));
        if let Some(frame) = frame {
            last_frame = Some(frame.captured_at());
            // The averages and the search take some ms: not on a thread of
            // the runtime.
            let work = tokio::task::spawn_blocking(move || {
                let outcome = frame.disc_frame().and_then(|frame| active.frame(&frame));
                (active, outcome)
            });
            let Ok((back, outcome)) = work.await else {
                tracing::error!("hole detection stopped");
                return;
            };
            active = back;
            outcomes.extend(outcome);
        }
        outcomes.extend(active.tick(Instant::now()));
        for outcome in outcomes {
            conclude(&state, &mut zeroing, &outcome).await;
        }
        watched = Some((device, active));
        tokio::time::sleep(PERIOD).await;
    }
}

fn enabled(state: &AppState) -> bool {
    let settings = state.app_settings.current();
    settings.calibration.hole_detection.enabled
}

/// The selected camera, its transform and the camera session, when hole
/// detection is on.
async fn context(state: &AppState) -> Option<(String, AimTransform, HoleSession)> {
    if !enabled(state) {
        return None;
    }
    let (reply, answer) = oneshot::channel();
    state
        .commands
        .send(Command::HoleSession(reply))
        .await
        .ok()?;
    let session = answer.await.ok().flatten()?;
    let device = state.camera_settings.snapshot().selected_device_id?;
    let calibration = state
        .camera_settings
        .aim_calibration(&device, &session.target_id)
        .ok()?;
    Some((device, calibration.transform, session))
}

/// Gives the result to the session of the shot and applies a new zero.
async fn conclude(state: &AppState, zeroing: &mut Zeroing, outcome: &Outcome) {
    let settings = state.app_settings.current();
    let hole = &settings.calibration.hole_detection;
    let shot = &outcome.shot;
    let rule = (hole.lambda, hole.k as usize);
    let result = match crate::zero::current_zero(state, &shot.session_id).await {
        // The session of the shot does not run any more, or the camera has
        // no calibration.
        None => HoleResult::without_hole(shot.shot_id, HoleStatus::NotWatched, rule.1),
        Some(current) => {
            let (mut result, new_zero) = zeroing.evaluate(outcome, current, rule);
            if let Some(new_zero) = new_zero {
                let session_id = &shot.session_id;
                match crate::zero::apply_hole_zero(state, session_id, current, new_zero).await {
                    Ok(()) => {
                        zeroing.zero = Some(new_zero);
                        result.step_mm =
                            Some([new_zero.x_mm - current.x_mm, new_zero.y_mm - current.y_mm]);
                    }
                    Err(error) => {
                        tracing::warn!(%error, "automatic zero not applied");
                        result.status = HoleStatus::ZeroFailed;
                    }
                }
            }
            result
        }
    };
    tracing::info!(shot = shot.shot_id, ?result, "hole detection");
    let command = Command::HoleResult {
        session_id: shot.session_id.clone(),
        result,
    };
    let _ = state.commands.send(command).await;
}

/// One complete part before the shot is sufficient for a result.
const _: () = assert!(PART_FRAMES > MIN_FRAMES && AFTER_FRAMES > MIN_FRAMES);

#[cfg(test)]
#[path = "hole_watch_tests.rs"]
mod tests;
