//! The trigger as the accept action of a wizard step (FR-CAL-017, docs/10
//! §6). The user holds the gun with both hands or in the shooting position,
//! so a click on "Accept" moves the gun. A dry shot on the target accepts
//! the step instead, and the scale lock then measures only the samples
//! before the trigger.
//!
//! The station gives only sounds that pass the audio gates of a shot.

use serde::Serialize;

/// The target must be in view this long before the trigger, µs.
pub const TRIGGER_VIEW_US: i64 = 500_000;
/// Two valid detections with a larger distance are not one view, µs. The
/// last detection before the trigger can also be this old.
pub const TRIGGER_MAX_GAP_US: i64 = 250_000;
/// The samples before the trigger that a step can use, µs.
pub const TRIGGER_HISTORY_US: i64 = 4_000_000;
/// After a trigger that accepted a step, the wizard ignores each sound for
/// this time, µs: the noise of the action must not accept the next step.
pub const TRIGGER_PAUSE_US: i64 = 1_500_000;

/// What a trigger does in the active step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerOutcome {
    /// The result is good: the caller accepts the step.
    Accept,
    /// The target was not in view long enough before the trigger.
    NoTarget,
    /// The step has no result yet.
    NoResult,
    /// The result is not good. The user reads the advice of the step.
    NotGood,
    /// The sound came directly after a trigger that accepted a step.
    Repeated,
}

/// The time that the target is in view without a gap.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct TargetView {
    /// The first and the last detection, µs.
    range: Option<(i64, i64)>,
}

impl TargetView {
    pub(super) fn feed(&mut self, t_us: i64) {
        self.range = Some(match self.range {
            Some((first, last)) if (0..=TRIGGER_MAX_GAP_US).contains(&(t_us - last)) => {
                (first, t_us)
            }
            _ => (t_us, t_us),
        });
    }

    /// True when the target was in view for [`TRIGGER_VIEW_US`] before `t_us`.
    pub(super) fn covers(&self, t_us: i64) -> bool {
        self.range.is_some_and(|(first, last)| {
            t_us - last <= TRIGGER_MAX_GAP_US && t_us - first >= TRIGGER_VIEW_US
        })
    }
}
