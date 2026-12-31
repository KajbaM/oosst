//! The part of the session that the camera and the audio threads read.

use super::Snapshot;
use oosst_core::audio::SoundVerdict;
use oosst_core::vision::EpisodeEndReason;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EpisodeKind {
    Shot,
    NonShot,
}

/// A completed aiming episode (docs/16 §4.3 `episode`, FR-TRK-002/003).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct EpisodeView {
    pub id: u64,
    pub t_start_us: i64,
    pub t_end_us: i64,
    pub kind: EpisodeKind,
    pub shot_ids: Vec<u32>,
    pub valid_samples: u64,
    pub end_reason: EpisodeEndReason,
    /// Recorded while preview mode was on (docs/12 §2).
    pub preview: bool,
}

/// A closed phase that accepted shots, as instants of the session clock. A
/// shot counts for the phase at its shot time, also when its decision comes
/// after the end of the phase or of the session (Q-SES-3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosedPhase {
    pub from: Instant,
    pub until: Instant,
    pub target_id: String,
}

impl ClosedPhase {
    pub fn contains(&self, at: Instant) -> bool {
        self.from <= at && at < self.until
    }
}

/// The session fields that the input loop and the shot decider read each
/// input tick (NFR-REL-002, NFR-LAT-004). The actor sends this small copy,
/// not the whole snapshot: the copy of all shots grows with the session,
/// and the camera samples wait in the command queue of the actor while it
/// copies.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputView {
    /// The newest closed phase that accepted shots (Q-SES-3).
    pub closed: Option<ClosedPhase>,
    pub session_id: Option<String>,
    pub status: String,
    pub input_mode: String,
    pub target_id: String,
    pub preview: bool,
    /// The start of the current preview. `None`: the preview is off, or it
    /// is on since the creation of the session.
    pub preview_from: Option<Instant>,
    pub phase_accepts_shots: Option<bool>,
    /// The end of the newest rapid-fire window (FR-TRK-006).
    pub rapid_until: Option<Instant>,
    /// What the user says about the sounds of the session (FR-SHOT-004).
    /// The list changes only with a command of the user.
    pub verdicts: Arc<Vec<SoundVerdict>>,
    pub now_us: i64,
}

impl From<&Snapshot> for InputView {
    fn from(snapshot: &Snapshot) -> Self {
        Self {
            closed: None,
            session_id: snapshot.session_id.clone(),
            status: snapshot.status.clone(),
            input_mode: snapshot.input_mode.clone(),
            target_id: snapshot.target_id.clone(),
            preview: snapshot.preview,
            preview_from: None,
            phase_accepts_shots: snapshot.phase_accepts_shots,
            rapid_until: None,
            verdicts: Arc::default(),
            now_us: snapshot.now_us,
        }
    }
}

/// How long the camera and the microphone stay on after the end of a camera
/// session, for the decision of a last shot: the sound comes after its
/// onset, and the decision needs a frame after the shot (docs/09 §5.2).
const LAST_SHOT_TIME: Duration = Duration::from_millis(300);

impl InputView {
    /// True when the camera session needs its devices: it runs, or it
    /// ended not longer than [`LAST_SHOT_TIME`] ago. `open` is true while a
    /// sound waits for its decision.
    pub fn needs_devices(&self, open: bool, now: Instant) -> bool {
        self.input_mode == "camera"
            && match self.status.as_str() {
                "running" => true,
                "ended" => self.closed.as_ref().is_some_and(|phase| {
                    // An open decision has its own timeout.
                    now < phase.until + LAST_SHOT_TIME || open
                }),
                _ => false,
            }
    }

    /// True when a shot at `at` was in the current preview. A shot before
    /// the preview is a shot, also when its decision comes later (Q-SES-3).
    pub fn preview_at(&self, at: Instant) -> bool {
        self.preview && self.preview_from.is_none_or(|from| at >= from)
    }

    /// True when a shot at `at` was in a rapid-fire window (FR-TRK-006),
    /// also when its decision comes after the end of the window.
    pub fn rapid_fire_at(&self, at: Instant) -> bool {
        self.rapid_until.is_some_and(|until| at < until)
    }

    /// The closed phase of a shot at `at`, when that phase accepted shots.
    pub fn closed_at(&self, at: Instant) -> Option<&ClosedPhase> {
        self.closed.as_ref().filter(|phase| phase.contains(at))
    }
}
