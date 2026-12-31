//! The `sound` channel of the session actor (FR-SHOT-010, FR-SHOT-011,
//! docs/09 §5.3, docs/17 §3.9).
//!
//! - An audio decision waits for its envelope window before its `sound`
//!   message goes out. The shot itself does not wait. After
//!   [`SOUND_HOLD`] the message goes out without the envelope, and a late
//!   envelope then gives `sound.updated`.
//! - Reject is delete: when `shot.delete` or `shot.undo` deletes the shot
//!   of an accepted sound event, the event gets decision `rejected` with
//!   reason `manual_reject`. `shot.restore` makes it `accepted` again.
//! - Each change of a logged event goes out as `sound.updated`.

use super::view::{SoundEnvelope, SoundEventView};
use super::Actor;
use oosst_core::audio::event_record::ENVELOPE_HALF_WINDOW_US;
use oosst_core::audio::{RejectReason, SoundVerdict};
use oosst_core::session::{AuditAction, Command as EngineCommand, ShotId};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The longest time that a `sound` message waits for its envelope.
pub(crate) const SOUND_HOLD: Duration = Duration::from_secs(1);

/// The message of an accepted sound event and of a restored shot.
const ACCEPTED_MESSAGE: &str = "shot recorded";

/// The data of a `sound` or `sound.updated` message: the logged event with
/// its decision, level, similarity and envelope (docs/17 §3.9).
pub(super) fn sound_message(event: &SoundEventView) -> Value {
    let mut data = json!(event);
    data["decision"] = json!(if event.accepted {
        "accepted"
    } else {
        "rejected"
    });
    data["level_dbfs"] = event
        .features
        .as_ref()
        .and_then(|features| features.get("peak_db"))
        .cloned()
        .unwrap_or(Value::Null);
    data["similarity"] = json!(event.similarity);
    data["envelope"] = json!(event.envelope);
    data
}

impl Actor {
    /// Sends the `sound` message of a logged event, or holds it until its
    /// envelope comes when `hold` is true.
    pub(super) fn publish_sound(&mut self, event: &SoundEventView, hold: bool) {
        if hold {
            self.held_sounds.push((event.id, Instant::now()));
        } else {
            self.emit("sound", "sound", event.t_us, sound_message(event));
        }
    }

    /// The envelope window of the audio candidate `candidate_id`. It
    /// completes the held `sound` message, or else gives `sound.updated`.
    pub(crate) fn sound_envelope(&mut self, candidate_id: u64, values: Vec<Option<u16>>) {
        let Some(event) = self
            .snapshot
            .sound_events
            .iter_mut()
            .rev()
            .find(|event| event.candidate_id == Some(candidate_id))
        else {
            return;
        };
        event.envelope = Some(SoundEnvelope {
            rate_hz: 500,
            t0_us: event
                .t_onset_us
                .map(|onset| onset - ENVELOPE_HALF_WINDOW_US),
            values,
        });
        let event = event.clone();
        let held = self.held_sounds.len();
        self.held_sounds.retain(|(id, _)| *id != event.id);
        let kind = if self.held_sounds.len() < held {
            "sound"
        } else {
            "sound.updated"
        };
        self.emit(kind, "sound", event.t_us, sound_message(&event));
        self.mark_changed();
    }

    /// Sends the held `sound` messages older than [`SOUND_HOLD`] without
    /// an envelope (A10: no decision stays hidden).
    pub(crate) fn release_held_sounds(&mut self, now: Instant) {
        let (due, held): (Vec<_>, Vec<_>) = self
            .held_sounds
            .drain(..)
            .partition(|(_, at)| now.saturating_duration_since(*at) >= SOUND_HOLD);
        self.held_sounds = held;
        for (id, _) in due {
            let event = self
                .snapshot
                .sound_events
                .iter()
                .find(|event| event.id == id)
                .cloned();
            if let Some(event) = event {
                self.emit("sound", "sound", event.t_us, sound_message(&event));
            }
        }
    }

    /// Changes a logged event. When `change` returns true, the event goes
    /// out as `sound.updated` and the next commit stores it.
    pub(super) fn change_sound_event(
        &mut self,
        id: u64,
        change: impl FnOnce(&mut SoundEventView) -> bool,
    ) {
        let Some(event) = self
            .snapshot
            .sound_events
            .iter_mut()
            .find(|event| event.id == id)
        else {
            return;
        };
        if !change(event) {
            return;
        }
        let event = event.clone();
        // A held event sends its full message when the envelope comes.
        if !self.held_sounds.iter().any(|(held, _)| *held == id) {
            self.emit("sound.updated", "sound", event.t_us, sound_message(&event));
        }
        self.mark_changed();
    }

    /// Keeps the verdict of the user on a sound for the shot decider: G5
    /// compares only with the own shots (FR-SHOT-004). An event of an
    /// earlier station start has no gate input, and the decider does not
    /// know its level.
    pub(super) fn judge_sound(&mut self, id: u64, own_shot: bool) {
        let Some(input) = self
            .snapshot
            .sound_events
            .iter()
            .find(|event| event.id == id)
            .and_then(|event| event.gate_input.as_ref())
        else {
            return;
        };
        let verdict = SoundVerdict {
            onset_us: input.onset_us,
            kind: input.fire_mode.fire_kind(),
            peak_db: input.candidate.features.peak_db,
            own_shot,
        };
        let verdicts = Arc::make_mut(&mut self.verdicts);
        verdicts.retain(|other| other.onset_us != verdict.onset_us);
        verdicts.push(verdict);
    }

    /// Reject is delete (docs/09 §5.3, FR-SHOT-011): an audit entry of the
    /// engine changes the decision of the sound event of the shot.
    pub(super) fn on_shot_audit(&mut self, action: AuditAction, shot_id: u32) {
        let Some(event_id) = self
            .snapshot
            .shots
            .iter()
            .find(|shot| shot.id == shot_id)
            .and_then(|shot| shot.sound_event_id)
        else {
            return;
        };
        let manual = RejectReason::ManualReject.as_str();
        match action {
            AuditAction::Undo | AuditAction::Delete => {
                self.judge_sound(event_id, false);
                self.change_sound_event(event_id, |event| {
                    if !event.accepted {
                        return false;
                    }
                    event.accepted = false;
                    event.reason = Some(manual.to_owned());
                    event.message = "The user rejected the shot (delete or undo)".to_owned();
                    true
                });
            }
            AuditAction::Restore => {
                self.judge_sound(event_id, true);
                self.change_sound_event(event_id, |event| {
                    if event.reason.as_deref() != Some(manual) {
                        return false;
                    }
                    event.accepted = true;
                    event.reason = None;
                    ACCEPTED_MESSAGE.clone_into(&mut event.message);
                    true
                });
            }
            _ => {}
        }
    }

    /// `shot.promote` of a `manual_reject` event restores its deleted shot.
    /// Thus a promote never makes a second shot from one sound.
    pub(super) fn promote_manual_reject(&mut self, event: &SoundEventView) -> Result<(), String> {
        let shot_id = event
            .shot_id
            .ok_or_else(|| "The rejected event has no shot to restore".to_owned())?;
        self.apply_command(EngineCommand::Restore {
            shot_id: ShotId(shot_id),
        })
    }
}
