//! The what-if replay of the session actor (FR-SHOT-012, docs/09 §5.3,
//! docs/17 §4.1).
//!
//! The actor holds the gate inputs of the last 200 sound events, so it runs
//! the replay (A5). The core function [`oosst_core::audio::what_if`] gives
//! the new decisions. The replay does not change the session or the
//! settings.
//!
//! The actor replays an audio event only when its recorded reason is the
//! result of the gates. These events are not replayed:
//! - an event that the decider or the session actor rejected after the
//!   gates passed (for example the re-arm rule or an engine refusal),
//! - a `manual_reject` event (the user deleted its shot),
//! - an event without a gate input.
//!
//! They keep their recorded decision and do not go into the history of the
//! replay. A promoted event keeps its gate reason, so the actor replays it.

use super::view::{SoundEventView, SoundSource};
use super::Actor;
use oosst_core::audio::{Fingerprint, FireMode, RecordedGateInput, TaughtFingerprints};
use oosst_core::settings::Settings;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The gate input of an event that the replay can evaluate again.
fn replay_input(event: &SoundEventView) -> Option<RecordedGateInput> {
    let gate_reason = event.gate_reason.map(|reason| reason.as_str());
    (event.reason.as_deref() == gate_reason)
        .then_some(event.gate_input)
        .flatten()
}

fn decision(accepted: bool, reason: Option<&str>) -> Value {
    json!({
        "decision": if accepted { "accepted" } else { "rejected" },
        "reason": reason,
    })
}

impl Actor {
    /// The old and the new decision of each audio event of the session,
    /// oldest first. `new` is `null` for an event that the replay cannot
    /// evaluate again.
    pub(crate) fn what_if(
        &self,
        settings: &Settings,
        fingerprints: &BTreeMap<FireMode, Fingerprint>,
    ) -> Value {
        let events: Vec<&SoundEventView> = self
            .snapshot
            .sound_events
            .iter()
            .filter(|event| event.source == SoundSource::Audio)
            .collect();
        let inputs: Vec<Option<RecordedGateInput>> =
            events.iter().map(|event| replay_input(event)).collect();
        let replayed: Vec<RecordedGateInput> = inputs.iter().flatten().copied().collect();
        // The fingerprints are per fire mode until the teach runs of
        // FR-SHOT-005: the live fingerprint is the one of the session fire
        // mode, `air` for a dry session or without a fire mode.
        let live_fire_mode = match self.snapshot.fire_mode {
            Some(mode @ (FireMode::Air | FireMode::Cartridge)) => mode,
            Some(FireMode::Dry) | None => FireMode::Air,
        };
        let prints = TaughtFingerprints {
            dry: fingerprints.get(&FireMode::Dry),
            live: fingerprints.get(&live_fire_mode),
        };
        let mut decisions = oosst_core::audio::what_if(settings, &replayed, prints, live_fire_mode)
            .into_iter()
            .map(|result| result.decision);
        let rows: Vec<Value> = events
            .iter()
            .zip(&inputs)
            .map(|(event, input)| {
                let new = input.and_then(|_| decisions.next()).map(|new| {
                    let mut value = decision(new.accepted(), new.reason.map(|r| r.as_str()));
                    value["detail"] = json!(new.detail);
                    value["similarity"] = json!(new.similarity);
                    value["gates"] = Value::Object(crate::shot_decision::gate_statuses(&new));
                    value
                });
                json!({
                    "id": event.id,
                    "t_us": event.t_us,
                    "t_onset_us": event.t_onset_us,
                    "level_dbfs": event
                        .features
                        .as_ref()
                        .and_then(|features| features.get("peak_db"))
                        .cloned(),
                    "promoted": event.promoted,
                    "reevaluated": new.is_some(),
                    "old": decision(event.accepted, event.reason.as_deref()),
                    "new": new,
                })
            })
            .collect();
        json!({"events": rows})
    }
}
