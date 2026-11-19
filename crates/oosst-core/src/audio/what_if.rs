//! What-if replay of recorded sound decisions (FR-SHOT-012, docs/09 §5.3).
//!
//! The replay gives the recorded gate inputs to [`evaluate`] again with new
//! settings. It replays the records in time order with a fresh accepted-shot
//! history, because G3 and G5 depend on the earlier accepted shots. Each
//! record keeps its G1 session state, its G4 aiming context and its G7
//! motion evidence. The replay uses the current fingerprint of each fire
//! mode. Only detected candidates have a record: the replay cannot find a
//! sound that was never a candidate.

use super::event_record::RecordedGateInput;
use super::fingerprint::Fingerprint;
use super::gates::{evaluate, AcceptedHistory, FireMode, GateDecision, GateParams};
use crate::settings::Settings;
use std::collections::BTreeMap;

/// Replays `records` with `settings` and gives one decision for each
/// record, in the order of `records`. The replay order is the onset order.
/// Records with the same onset keep their order. An accepted record goes
/// into the history of the replay, so a later record sees it in G3 and G5.
pub fn what_if(
    settings: &Settings,
    records: &[RecordedGateInput],
    fingerprints: &BTreeMap<FireMode, Fingerprint>,
) -> Vec<GateDecision> {
    let params: BTreeMap<FireMode, GateParams> = FireMode::ALL
        .into_iter()
        .map(|mode| (mode, GateParams::from_settings(settings, mode)))
        .collect();
    let mut order: Vec<usize> = (0..records.len()).collect();
    order.sort_by_key(|&index| records[index].onset_us);
    let mut history = AcceptedHistory::default();
    let mut decisions: Vec<Option<GateDecision>> = vec![None; records.len()];
    for index in order {
        let record = &records[index];
        let decision = evaluate(
            &params[&record.fire_mode],
            &record.inputs(&history, fingerprints.get(&record.fire_mode)),
        );
        if decision.accepted() {
            history.record(record.onset_us, record.candidate.features.peak_db);
        }
        decisions[index] = Some(decision);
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
            aiming: AimingContext::Aiming,
            motion: None,
        }
    }

    fn reasons(decisions: &[GateDecision]) -> Vec<Option<RejectReason>> {
        decisions.iter().map(|decision| decision.reason).collect()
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
        let none = BTreeMap::new();
        let decisions = what_if(&with_margin(12.0), &records, &none);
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
        for decision in &decisions[2..] {
            assert_eq!(decision.statuses[4], GateStatus::Skipped);
        }
        assert_eq!(decisions[0].statuses[4], GateStatus::Fail);

        // A larger margin accepts the neighbour. The rejected echo does not
        // go into the history, so the neighbour is not refractory.
        let decisions = what_if(&with_margin(20.0), &records, &none);
        assert_eq!(
            reasons(&decisions),
            [None, Some(RejectReason::Refractory), None, None, None]
        );
        // A shorter refractory time accepts the echo. The echo then is
        // the last accepted shot of the replay before the neighbour.
        let mut short = with_margin(20.0);
        short.audio.refractory_ms = 50;
        assert!(what_if(&short, &records, &none)
            .iter()
            .all(GateDecision::accepted));
        assert!(what_if(&Settings::default(), &[], &none).is_empty());
    }

    #[test]
    fn fr_shot_012_what_if_keeps_the_recorded_session_state() {
        let mut records = vec![
            record(1_000_000, -10.0, SessionGate::Paused),
            record(1_200_000, -10.0, SessionGate::Accepting),
            record(5_000_000, -10.0, SessionGate::Preview),
        ];
        records[1].aiming = AimingContext::NotAiming;
        let none = BTreeMap::new();
        // The G1 state and the G4 context stay as recorded with each margin.
        for margin in [0.0, 12.0, 40.0] {
            let decisions = what_if(&with_margin(margin), &records, &none);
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
        let decisions = what_if(&Settings::default(), &records, &none);
        assert!(decisions[1].accepted(), "{:?}", decisions[1]);
        assert_eq!(decisions[1].statuses[2], GateStatus::Pass);
    }
}
