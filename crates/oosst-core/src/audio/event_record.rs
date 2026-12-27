//! The record of one sound decision (FR-SHOT-010, FR-SHOT-012, docs/09
//! §5.3): the envelope window around the onset and an owned copy of the
//! gate inputs.
//!
//! The station keeps the gate inputs of the recent decisions. A what-if
//! replay gives them to [`super::evaluate`] again with new parameters. The
//! envelope window comes from the `audio.env.v1` records (docs/16 §5.3),
//! so the event log and History can draw the waveform of each event.

use super::dsp::ENVELOPE_STREAM_HZ;
use super::gates::{
    AcceptedHistory, AimingContext, FireMode, GateInputs, MotionEvidence, SessionGate,
};
use super::onset::Candidate;

/// The window starts this long before the onset and ends this long after it.
pub const ENVELOPE_HALF_WINDOW_US: i64 = 250_000;
/// The time of one `audio.env.v1` bin, µs.
pub const ENVELOPE_BIN_US: i64 = 1_000_000 / ENVELOPE_STREAM_HZ as i64;
/// The number of values in a window: 500 ms at 500 Hz.
pub const ENVELOPE_WINDOW_BINS: usize = (2 * ENVELOPE_HALF_WINDOW_US / ENVELOPE_BIN_US) as usize;

/// The time of the first value of the window of an onset.
pub fn envelope_window_start(onset_us: i64) -> i64 {
    onset_us - ENVELOPE_HALF_WINDOW_US
}

/// The envelope levels of the window around `onset_us`: value k is the
/// record whose bin time is nearest to `start + k · 2 ms`. A bin without a
/// record (a gap or a dropped record) is `None`. `records` are
/// `(bin time µs, level)` on the clock of `onset_us`.
pub fn envelope_window(
    records: impl IntoIterator<Item = (i64, u16)>,
    onset_us: i64,
) -> Vec<Option<u16>> {
    let start = envelope_window_start(onset_us);
    let mut values = vec![None; ENVELOPE_WINDOW_BINS];
    for (at_us, level) in records {
        let offset = at_us - start + ENVELOPE_BIN_US / 2;
        if offset < 0 {
            continue;
        }
        let Ok(bin) = usize::try_from(offset / ENVELOPE_BIN_US) else {
            continue;
        };
        if let Some(value) = values.get_mut(bin) {
            *value = Some(value.map_or(level, |old: u16| old.max(level)));
        }
    }
    values
}

/// True when the record of the last bin of the window can exist: the
/// newest record time `latest_us` is in or after that bin.
pub fn envelope_window_complete(latest_us: i64, onset_us: i64) -> bool {
    let last_bin =
        envelope_window_start(onset_us) + (ENVELOPE_WINDOW_BINS as i64 - 1) * ENVELOPE_BIN_US;
    latest_us >= last_bin - ENVELOPE_BIN_US / 2
}

/// An owned copy of the inputs of one gate evaluation. The accepted-shot
/// history and the similarity are not in the record: a what-if replay
/// builds a new history in time order (G3 and G5) and labels the candidate
/// again with the current fingerprints (G6, FR-SHOT-015). `fire_mode` is the
/// fire mode of the live decision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordedGateInput {
    pub fire_mode: FireMode,
    pub session: SessionGate,
    pub candidate: Candidate,
    pub onset_us: i64,
    /// The shot was in a rapid-fire window (FR-TRK-006).
    pub rapid_fire: bool,
    pub aiming: AimingContext,
    pub motion: Option<MotionEvidence>,
}

impl RecordedGateInput {
    pub fn new(fire_mode: FireMode, inputs: &GateInputs<'_>) -> Self {
        Self {
            fire_mode,
            session: inputs.session,
            candidate: *inputs.candidate,
            onset_us: inputs.onset_us,
            rapid_fire: inputs.rapid_fire,
            aiming: inputs.aiming,
            motion: inputs.motion,
        }
    }

    /// The gate inputs of the record with a history and the best
    /// fingerprint similarity.
    pub fn inputs<'a>(
        &'a self,
        history: &'a AcceptedHistory,
        similarity: Option<f64>,
    ) -> GateInputs<'a> {
        GateInputs {
            session: self.session,
            candidate: &self.candidate,
            onset_us: self.onset_us,
            rapid_fire: self.rapid_fire,
            history,
            similarity,
            aiming: self.aiming,
            motion: self.motion,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{evaluate, Features, GateParams};
    use crate::settings::Settings;

    #[test]
    fn fr_shot_010_envelope_window_is_250_values_around_the_onset() {
        assert_eq!(ENVELOPE_WINDOW_BINS, 250);
        let onset = 10_000_000;
        // Records every 2 ms with a 700 µs phase; one record is missing.
        let records = (0..1_000_i64)
            .map(|k| (onset - 1_000_000 + 700 + k * 2_000, k as u16))
            .filter(|(at, _)| *at != onset + 20_700);
        let values = envelope_window(records, onset);
        assert_eq!(values.len(), 250);
        assert_eq!(values[0], Some(375));
        assert_eq!(values[125], Some(500));
        assert_eq!(values[135], None);
        assert_eq!(values[249], Some(624));
        assert!(!envelope_window_complete(onset + 246_000, onset));
        assert!(envelope_window_complete(onset + 247_000, onset));
    }

    #[test]
    fn fr_shot_012_recorded_gate_input_gives_the_same_decision() {
        let candidate = Candidate {
            trigger_index: 0,
            onset_index: 0,
            peak_index: 0,
            noise_floor_db: Some(-70.0),
            threshold_db: -30.0,
            features: Features {
                peak_db: -25.0,
                rise_ms: 0.5,
                ..Features::default()
            },
        };
        let mut history = AcceptedHistory::default();
        for k in 0..3 {
            history.record(k * 1_000_000, crate::audio::FireKind::Dry, -10.0);
        }
        let inputs = GateInputs {
            session: SessionGate::Accepting,
            candidate: &candidate,
            onset_us: 5_000_000,
            rapid_fire: false,
            history: &history,
            similarity: None,
            aiming: AimingContext::Aiming,
            motion: None,
        };
        let params = GateParams::from_settings(&Settings::default(), FireMode::Dry);
        let record = RecordedGateInput::new(FireMode::Dry, &inputs);
        let decision = evaluate(&params, &inputs);
        assert_eq!(evaluate(&params, &record.inputs(&history, None)), decision);
        assert_eq!(
            decision.reason,
            Some(crate::audio::RejectReason::RelativeLevel)
        );
        // A fresh history skips G5: the same record is then accepted.
        let fresh = AcceptedHistory::default();
        assert!(evaluate(&params, &record.inputs(&fresh, None)).accepted());
    }
}
