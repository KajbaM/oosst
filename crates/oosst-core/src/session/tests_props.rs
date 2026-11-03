//! docs/19 §2.2 "Session state" property tests: for any random command
//! sequence, totals = sum of valid shots, series numbering is consistent,
//! no shot is accepted while paused and time does not advance while paused.

use super::tests_support::*;
use super::*;
use crate::settings::{OutOfWindowPolicy, SessionSettings};
use proptest::prelude::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
enum Op {
    Tick(i64),
    Shot(u16),
    Undo,
    Restore(usize),
    Delete(usize),
    Kind(usize, ShotKind),
    Pause,
    Resume,
    Preview(bool),
    Next,
    Skip,
    Confirm,
}

fn op() -> impl Strategy<Value = Op> {
    let kind = prop_oneof![
        Just(ShotKind::Match),
        Just(ShotKind::Sighter),
        Just(ShotKind::Practice)
    ];
    prop_oneof![
        6 => (1..120_i64).prop_map(|s| Op::Tick(s * S / 2)),
        6 => (0..110_u16).prop_map(Op::Shot),
        1 => Just(Op::Undo),
        1 => (0..40_usize).prop_map(Op::Restore),
        1 => (0..40_usize).prop_map(Op::Delete),
        1 => ((0..40_usize), kind).prop_map(|(i, k)| Op::Kind(i, k)),
        1 => Just(Op::Pause),
        1 => Just(Op::Resume),
        1 => any::<bool>().prop_map(Op::Preview),
        1 => Just(Op::Next),
        1 => Just(Op::Skip),
        1 => Just(Op::Confirm),
    ]
}

const PROPERTY_PRESETS: [&str; 5] = [
    "free_training",
    "issf_10m_ap_qualification",
    "issf_25m_pistol_full",
    "issf_10m_final",
    "drill_duel_cycles",
];

fn policy() -> impl Strategy<Value = Option<OutOfWindowPolicy>> {
    prop_oneof![
        Just(None),
        Just(Some(OutOfWindowPolicy::Flag)),
        Just(Some(OutOfWindowPolicy::Zero)),
        Just(Some(OutOfWindowPolicy::Reject)),
    ]
}

fn check_invariants(state: &SessionState) -> Result<(), TestCaseError> {
    // Totals = sum of valid shots' counted values, per kind.
    let mut expected: BTreeMap<ShotKind, (u32, u32, u32)> = BTreeMap::new();
    for shot in state.shots.iter().filter(|s| s.status == ShotStatus::Valid) {
        let e = expected.entry(shot.kind).or_default();
        e.0 += 1;
        e.1 += shot.counted_int;
        e.2 += shot.counted_tenths;
        let score = shot.score.expect("valid shots are scored");
        let zeroed = shot.out_of_window
            && state
                .rules
                .out_of_window_override
                .unwrap_or(state.preset.phases[shot.phase_index].out_of_window_policy)
                == OutOfWindowPolicy::Zero;
        let want = if zeroed {
            0
        } else {
            u32::from(score.score_tenths)
        };
        prop_assert_eq!(shot.counted_tenths, want);
    }
    let totals = totals_by_kind(state);
    for (kind, (n, int, tenths)) in &expected {
        let t = totals.get(kind).copied().unwrap_or_default();
        prop_assert_eq!((t.shots, t.total_int, t.total_tenths), (*n, *int, *tenths));
    }
    prop_assert_eq!(totals.len(), expected.len());
    let series_sum: u32 = series_rows(state)
        .iter()
        .map(|r| r.totals.total_tenths)
        .sum();
    prop_assert_eq!(series_sum, expected.values().map(|e| e.2).sum::<u32>());

    // Numbering: 1..n per kind in time order; deleted shots have no number.
    let mut order: Vec<&Shot> = state.shots.iter().collect();
    order.sort_by_key(|s| (s.t_us, s.id));
    let mut per_kind: BTreeMap<ShotKind, u32> = BTreeMap::new();
    let mut per_run_kind: BTreeMap<(usize, ShotKind), u32> = BTreeMap::new();
    let mut per_series: BTreeMap<(usize, ShotKind, u32), u32> = BTreeMap::new();
    for shot in order {
        if shot.status == ShotStatus::Deleted {
            prop_assert_eq!(shot.number, None);
            prop_assert_eq!(shot.number_in_series, None);
            continue;
        }
        let n = per_kind.entry(shot.kind).or_insert(0);
        *n += 1;
        prop_assert_eq!(shot.number, Some(*n));
        let phase = &state.preset.phases[shot.phase_index];
        if phase.windows.is_none() {
            let m = per_run_kind.entry((shot.run, shot.kind)).or_insert(0);
            *m += 1;
            let size = phase.series_size.unwrap_or(u32::MAX);
            prop_assert_eq!(shot.series_index, (*m - 1) / size + 1);
        } else {
            prop_assert_eq!(Some(shot.series_index), shot.window_index);
        }
        let k = per_series
            .entry((shot.run, shot.kind, shot.series_index))
            .or_insert(0);
        *k += 1;
        prop_assert_eq!(shot.number_in_series, Some(*k));
    }

    // In-window shots never exceed a window's capacity.
    for (run_index, run) in state.runs.iter().enumerate() {
        if let Some(schedule) = &run.schedule {
            for (k, slot) in schedule.slots.iter().enumerate() {
                let used = state
                    .shots
                    .iter()
                    .filter(|s| s.run == run_index && s.slot == Some(k))
                    .filter(|s| s.status != ShotStatus::Deleted && !s.out_of_window)
                    .count() as u32;
                prop_assert!(used <= slot.capacity);
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn fr_ses_007_session_state_invariants_hold_for_random_command_sequences(
        preset_index in 0..PROPERTY_PRESETS.len(),
        override_policy in policy(),
        pause_stops_timer in any::<bool>(),
        ops in prop::collection::vec(op(), 1..140),
    ) {
        let settings = SessionSettings {
            out_of_window_policy: override_policy,
            pause_stops_timer,
            ..SessionSettings::default()
        };
        let mut sim = Sim::with_settings(PROPERTY_PRESETS[preset_index], &settings, "t");
        let mut t = 0_i64;
        if sim.state.status == SessionStatus::Created {
            sim.cmd(t, Command::Start);
        }
        for op in ops {
            let status_before = sim.state.status;
            let preview_before = sim.state.preview;
            let view_before = timer_view(&sim.state);
            let shots_before = sim.state.shots.len();
            let command = match op {
                Op::Tick(dt) => {
                    t += dt;
                    sim.tick(t);
                    if status_before == SessionStatus::Paused && sim.rules_stop_timer() {
                        let view = timer_view(&sim.state);
                        if view.step == view_before.step {
                            prop_assert_eq!(view.elapsed_us, view_before.elapsed_us);
                            prop_assert_eq!(view.active_us, view_before.active_us);
                        }
                    }
                    check_invariants(&sim.state)?;
                    continue;
                }
                Op::Shot(tenths) => Command::Shot(score((tenths / 10).min(10) as u8, tenths)),
                Op::Undo => Command::Undo,
                Op::Restore(i) => Command::Restore { shot_id: ShotId(i as u32) },
                Op::Delete(i) => Command::Delete { shot_id: ShotId(i as u32) },
                Op::Kind(i, kind) => Command::ChangeKind { shot_id: ShotId(i as u32), kind },
                Op::Pause => Command::Pause,
                Op::Resume => Command::Resume,
                Op::Preview(on) => Command::SetPreview { on },
                Op::Next => Command::NextPhase,
                Op::Skip => Command::Skip,
                Op::Confirm => Command::ConfirmTargetSwap,
            };
            let is_shot = matches!(command, Command::Shot(_));
            // Errors leave the state unchanged (asserted in `try_cmd`).
            if let Ok(fx) = sim.try_cmd(t, command) {
                if is_shot && (status_before == SessionStatus::Paused || preview_before) {
                    prop_assert!(created(&fx).is_none(), "shot accepted while paused/preview");
                    prop_assert_eq!(sim.state.shots.len(), shots_before);
                }
            }
            check_invariants(&sim.state)?;
        }
    }
}

impl Sim {
    fn rules_stop_timer(&self) -> bool {
        self.state.rules.pause_stops_timer
    }
}
