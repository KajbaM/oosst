//! `SessionState::allows` gives the same result as `apply_mut` on a copy
//! (NFR-REL-002, OpenSpec change `shot-work-flat` design D3).

use super::tests_support::*;
use super::*;
use crate::settings::{OutOfWindowPolicy, SessionSettings};
use proptest::prelude::*;

/// All commands that the check covers, and some with a shot id.
fn commands(state: &SessionState) -> Vec<Command> {
    vec![
        Command::Start,
        Command::Cancel,
        Command::Pause,
        Command::Resume,
        Command::End,
        Command::MarkRecovered,
        Command::SetPreview { on: !state.preview },
        Command::SetPreview { on: state.preview },
        Command::SetSighter { on: !state.sighter },
        Command::NextPhase,
        Command::EnterCalibration,
        Command::Skip,
        Command::ConfirmTargetSwap,
        Command::Extend { added_us: S },
        Command::Extend { added_us: 0 },
        Command::Undo,
        Command::Discard { confirm: true },
        Command::Discard { confirm: false },
        Command::UndoDiscard,
        Command::Delete { shot_id: ShotId(0) },
        Command::Restore { shot_id: ShotId(0) },
    ]
}

fn op() -> impl Strategy<Value = (u8, i64, u16)> {
    (0..13_u8, 1..90_i64, 0..110_u16)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn nfr_rel_002_allows_equals_apply_on_a_copy(
        preset_index in 0..5_usize,
        reject in any::<bool>(),
        ops in prop::collection::vec(op(), 1..120),
    ) {
        let presets = [
            "free_training",
            "issf_10m_ap_qualification",
            "issf_25m_pistol_full",
            "issf_10m_final",
            "drill_duel_cycles",
        ];
        let settings = SessionSettings {
            out_of_window_policy: reject.then_some(OutOfWindowPolicy::Reject),
            ..SessionSettings::default()
        };
        let mut sim = Sim::with_settings(presets[preset_index], &settings, "t");
        let mut t = 0_i64;
        for (kind, dt, tenths) in ops {
            for command in commands(&sim.state) {
                let copy = sim
                    .state
                    .clone()
                    .apply_mut(&SessionEvent::new(sim.state.now_us, command.clone()))
                    .is_ok();
                prop_assert_eq!(sim.state.allows(&command), copy, "{:?}", command);
            }
            let command = match kind {
                0..=3 => {
                    t += dt * S / 4;
                    sim.tick(t);
                    continue;
                }
                4..=6 => Command::Shot(score((tenths / 10).min(10) as u8, tenths)),
                7 => Command::Undo,
                8 => Command::Start,
                9 => [Command::Pause, Command::Resume, Command::Skip][(tenths % 3) as usize].clone(),
                10 => [Command::NextPhase, Command::ConfirmTargetSwap, Command::EnterCalibration]
                    [(tenths % 3) as usize]
                    .clone(),
                11 => Command::EnterCalibration,
                _ => [Command::End, Command::Discard { confirm: true }, Command::UndoDiscard]
                    [(tenths % 3) as usize]
                    .clone(),
            };
            let _ = sim.try_cmd(t, command);
        }
    }
}
