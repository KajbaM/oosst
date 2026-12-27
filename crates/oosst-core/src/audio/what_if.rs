//! What-if replay of recorded sound decisions (FR-SHOT-012, docs/09 §5.3).
//!
//! The replay gives the recorded gate inputs to [`evaluate`] again with new
//! settings. It replays the records in time order with a fresh accepted-shot
//! history, because G3 and G5 depend on the earlier accepted shots. Each
//! record keeps its G1 session state, its G4 aiming context and its G7
//! motion evidence. The replay labels each record again with the current
//! fingerprints ([`classify_candidate`], FR-SHOT-015), so the live decision
//! and the replay give the same label for the same fingerprints. Only
//! detected candidates have a record: the replay cannot find a sound that
//! was never a candidate.

use super::classify::{classify_candidate, Label, TaughtFingerprints};
use super::event_record::RecordedGateInput;
use super::gates::{evaluate, AcceptedHistory, FireMode, GateDecision, GateParams};
use crate::settings::Settings;
use serde::Serialize;

/// The replay result of one record.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WhatIfDecision {
    /// The live or dry label with the current fingerprints.
    pub label: Label,
    /// The fire mode of the label (`dry`, or the live fire mode).
    pub fire_mode: FireMode,
    pub decision: GateDecision,
}

/// Replays `records` with `settings` and gives one decision for each
/// record, in the order of `records`. The replay order is the onset order.
/// Records with the same onset keep their order. An accepted record goes
/// into the history of the replay, so a later record sees it in G3 and G5.
/// `fingerprints` are those of the current equipment profile;
/// `live_fire_mode` is the fire mode of its gun type (FR-SHOT-015).
pub fn what_if(
    settings: &Settings,
    records: &[RecordedGateInput],
    fingerprints: TaughtFingerprints<'_>,
    live_fire_mode: FireMode,
) -> Vec<WhatIfDecision> {
    let mut order: Vec<usize> = (0..records.len()).collect();
    order.sort_by_key(|&index| records[index].onset_us);
    let mut history = AcceptedHistory::default();
    let mut decisions: Vec<Option<WhatIfDecision>> = vec![None; records.len()];
    for index in order {
        let record = &records[index];
        let label = classify_candidate(settings, &record.candidate.features, fingerprints);
        let fire_mode = label.fire_mode(live_fire_mode);
        let params = GateParams::from_settings(settings, fire_mode);
        let decision = evaluate(&params, &record.inputs(&history, label.best_similarity()));
        if decision.accepted() {
            history.record(
                record.onset_us,
                label.kind,
                record.candidate.features.peak_db,
            );
        }
        decisions[index] = Some(WhatIfDecision {
            label,
            fire_mode,
            decision,
        });
    }
    decisions.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{AimingContext, Candidate, Features, GateStatus, RejectReason, SessionGate};

    fn record(onset_us: i64, peak_db: f64, session: SessionGate) -> RecordedGateInput {
        RecordedGateInput {
            fire_mode: FireMode::Dry,
            session,
            candidate: Candidate {
                trigger_index: 0,
                onset_index: 0,
                peak_index: 0,
                noise_floor_db: Some(-70.0),
                threshold_db: -40.0,
                features: Features {
                    peak_db,
                    rise_ms: 0.5,
                    ..Features::default()
                },
            },
            onset_us,
            rapid_fire: false,
            aiming: AimingContext::Aiming,
            motion: None,
        }
    }

    fn reasons(decisions: &[WhatIfDecision]) -> Vec<Option<RejectReason>> {
        decisions
            .iter()
            .map(|result| result.decision.reason)
            .collect()
    }

    fn replay(settings: &Settings, records: &[RecordedGateInput]) -> Vec<WhatIfDecision> {
        what_if(
            settings,
            records,
            TaughtFingerprints::default(),
            FireMode::Air,
        )
    }

    fn with_margin(rel_margin_db: f64) -> Settings {
        let mut settings = Settings::default();
        settings.audio.rel_margin_db = rel_margin_db;
        settings
    }

    #[test]
    fn fr_shot_012_what_if_replays_in_order_with_a_fresh_history() {
        let accepting = SessionGate::Accepting;
        // Given newest first: a quiet neighbour 14 dB below the own shots
        // (G5), an echo 100 ms after the third shot (G3) and three own
        // shots.
        let records = [
            record(4_000_000, -24.0, accepting),
            record(3_100_000, -10.0, accepting),
            record(3_000_000, -10.0, accepting),
            record(2_000_000, -10.0, accepting),
            record(1_000_000, -10.0, accepting),
        ];
        let decisions = replay(&with_margin(12.0), &records);
        assert_eq!(
            reasons(&decisions),
            [
                Some(RejectReason::RelativeLevel),
                Some(RejectReason::Refractory),
                None,
                None,
                None,
            ]
        );
        // A fresh history: G5 skips the first three own shots.
        for result in &decisions[2..] {
            assert_eq!(result.decision.statuses[4], GateStatus::Skipped);
        }
        assert_eq!(decisions[0].decision.statuses[4], GateStatus::Fail);

        // A larger margin accepts the neighbour. The rejected echo does not
        // go into the history, so the neighbour is not refractory.
        let decisions = replay(&with_margin(20.0), &records);
        assert_eq!(
            reasons(&decisions),
            [None, Some(RejectReason::Refractory), None, None, None]
        );
        // A shorter refractory time accepts the echo. The echo then is
        // the last accepted shot of the replay before the neighbour.
        let mut short = with_margin(20.0);
        short.audio.refractory_ms = 50;
        assert!(replay(&short, &records)
            .iter()
            .all(|result| result.decision.accepted()));
        assert!(replay(&Settings::default(), &[]).is_empty());
    }

    #[test]
    fn fr_shot_012_what_if_keeps_the_recorded_session_state() {
        let mut records = vec![
            record(1_000_000, -10.0, SessionGate::Paused),
            record(1_200_000, -10.0, SessionGate::Accepting),
            record(5_000_000, -10.0, SessionGate::Preview),
        ];
        records[1].aiming = AimingContext::NotAiming;
        // The G1 state and the G4 context stay as recorded with each margin.
        for margin in [0.0, 12.0, 40.0] {
            let decisions = replay(&with_margin(margin), &records);
            assert_eq!(
                reasons(&decisions),
                [
                    Some(RejectReason::Paused),
                    Some(RejectReason::NotAiming),
                    Some(RejectReason::Preview),
                ]
            );
        }
        // A record rejected by G1 does not go into the history: the next
        // record is not refractory.
        records[1].aiming = AimingContext::Aiming;
        let decisions = replay(&Settings::default(), &records);
        assert!(decisions[1].decision.accepted(), "{:?}", decisions[1]);
        assert_eq!(decisions[1].decision.statuses[2], GateStatus::Pass);
    }
}
