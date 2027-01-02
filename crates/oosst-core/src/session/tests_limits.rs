//! Limits of the engine that the other tests do not reach: each test names
//! the value at the limit and the next one.

use super::tests_support::*;
use super::*;
use crate::settings::{OutOfWindowPolicy, SessionSettings};

/// A started session of the bundled preset `id` after a change of its phases.
fn changed(id: &str, settings: &SessionSettings, change: impl FnOnce(&mut Preset)) -> Sim {
    let mut preset = preset(id);
    change(&mut preset);
    let config = SessionConfig {
        created_us: 0,
        target_id: "t".into(),
        seed: 7,
    };
    let (state, log) = SessionState::new(preset, settings, config).expect("valid preset");
    Sim { state, log }
}

/// Makes a 10 m pistol match of 2 shots or 60 s, with the cue `stop` at
/// the end.
fn make_short(preset: &mut Preset) {
    preset.phases.remove(0);
    let phase = &mut preset.phases[0];
    phase.duration_s = Some(60.0);
    phase.max_shots = Some(2);
    phase
        .signals
        .retain(|signal| signal.at == SignalAnchor::PhaseStart);
    phase.signals.push(Signal {
        at: SignalAnchor::PhaseEnd,
        offset_s: 0.0,
        value: "stop".to_owned(),
        ..phase.signals[0].clone()
    });
}

fn short_match() -> Sim {
    let settings = SessionSettings::default();
    let mut sim = changed("issf_10m_ap_qualification", &settings, make_short);
    sim.cmd(0, Command::Start);
    sim
}

/// The settings that refuse each shot outside its window.
fn reject_extra() -> SessionSettings {
    SessionSettings {
        out_of_window_policy: Some(OutOfWindowPolicy::Reject),
        ..SessionSettings::default()
    }
}

fn stops(sim: &Sim) -> Vec<i64> {
    let cues = cues(&sim.log).into_iter();
    cues.filter(|(value, _)| value == "stop")
        .map(|(_, t)| t)
        .collect()
}

#[test]
fn fr_mod_001_the_end_cue_comes_one_time_at_each_type_of_end() {
    // The time limit.
    let mut sim = short_match();
    sim.tick(60 * S - 1);
    assert!(stops(&sim).is_empty());
    sim.tick(70 * S);
    assert_eq!(stops(&sim), [60 * S]);
    // The last shot.
    let mut sim = short_match();
    sim.shot(5 * S, score(9, 90));
    assert!(stops(&sim).is_empty());
    sim.shot(6 * S, score(9, 90));
    sim.tick(70 * S);
    assert_eq!(stops(&sim), [6 * S]);
    // The user.
    let mut sim = short_match();
    sim.cmd(7 * S, Command::NextPhase);
    sim.tick(70 * S);
    assert_eq!(stops(&sim), [7 * S]);
}

#[test]
fn fr_mod_001_two_ticks_can_have_the_same_time() {
    let mut sim = short_match();
    sim.tick(5 * S);
    assert!(sim.tick(5 * S).is_empty());
    let back = sim.state.tick_mut(5 * S - 1);
    let expected = SessionError::TimeWentBackwards {
        now_us: 5 * S,
        t_us: 5 * S - 1,
    };
    assert_eq!(back, Err(expected));
}

#[test]
fn fr_ses_003_a_late_decision_of_a_shot_in_an_ended_pause_is_refused() {
    let mut sim = Sim::new("free_training");
    sim.cmd(10 * S, Command::Pause);
    sim.cmd(20 * S, Command::Resume);
    sim.tick(21 * S);
    for (t, refused) in [
        (10 * S - 1, None),
        (10 * S, Some(RejectReason::Paused)),
        (20 * S - 1, Some(RejectReason::Paused)),
        (20 * S, None),
    ] {
        let fx = sim.shot(t, score(9, 90));
        assert_eq!(
            (rejected(&fx), created(&fx).is_none()),
            (refused, refused.is_some())
        );
    }
}

#[test]
fn fr_ses_005_the_reason_of_a_refused_shot_outside_the_phases() {
    let settings = SessionSettings::default();
    let mut sim = changed("issf_10m_ap_qualification", &settings, |preset| {
        make_short(preset);
        preset.auto_end = false;
    });
    sim.cmd(5 * S, Command::Start);
    sim.tick(66 * S);
    assert_eq!(sim.state.status, SessionStatus::Running);
    for (t, reason) in [
        (5 * S - 1, Some(RejectReason::NoSession)),
        (5 * S, None),
        (65 * S - 1, None),
        (65 * S, Some(RejectReason::PhaseClosed)),
    ] {
        assert_eq!(rejected(&sim.shot(t, score(9, 90))), reason, "{t}");
    }
}

#[test]
fn fr_mod_009_a_deleted_shot_makes_room_when_extra_shots_are_refused() {
    let refused = Some(RejectReason::OutOfWindow);
    // A window for 5 shots, from 27 s to 177 s of the sighting phase.
    let mut sim = changed("issf_25m_standard_pistol", &reject_extra(), |preset| {
        preset.phases.remove(0);
        preset.phases[0].max_shots = None;
        preset.phases[0].end_when = vec![EndCondition::Time];
    });
    sim.cmd(0, Command::Start);
    for t in 30..35 {
        assert_eq!(rejected(&sim.shot(t * S, score(9, 90))), None, "{t}");
    }
    assert_eq!(rejected(&sim.shot(35 * S, score(9, 90))), refused);
    sim.cmd(36 * S, Command::Undo);
    assert_eq!(rejected(&sim.shot(37 * S, score(9, 90))), None);
    assert_eq!(rejected(&sim.shot(38 * S, score(9, 90))), refused);

    // A phase of 2 shots without windows: a late decision is an extra shot.
    let mut sim = changed("issf_10m_ap_qualification", &reject_extra(), |preset| {
        make_short(preset);
        preset.auto_end = false;
    });
    sim.cmd(0, Command::Start);
    sim.shot(5 * S, score(9, 90));
    sim.shot(8 * S, score(9, 90));
    assert_eq!(rejected(&sim.shot(7 * S, score(9, 90))), refused);
}

#[test]
fn fr_trk_006_a_rapid_window_counts_only_the_shots_of_its_own_phase() {
    let mut sim = Sim::new("issf_25m_standard_pistol");
    sim.cmd(0, Command::Start);
    sim.tick(180 * S);
    let left = |sim: &Sim, t| sim.state.rapid_window(t, 30 * S).map(|w| w.shots_left);
    let sighting = 180 * S + 27 * S;
    for k in 0..5 {
        let t = sighting + k * S;
        assert_eq!(left(&sim, t), Some(5 - k as u32));
        sim.shot(t, score(9, 90));
    }
    // The first series of the match: the same window index, and no shot yet.
    let series = sighting + 4 * S + 27 * S;
    for k in 0..5 {
        let t = series + k * S;
        assert_eq!(left(&sim, t), Some(5 - k as u32));
        sim.shot(t, score(9, 90));
    }
    assert_eq!(left(&sim, series + 5 * S), None, "the window is full");
}

#[test]
fn fr_ses_005_the_last_closed_phase_accepted_shots() {
    let settings = SessionSettings::default();
    let mut sim = changed("issf_10m_ap_qualification", &settings, |preset| {
        preset.phases[0].accept_shots = false;
    });
    sim.cmd(0, Command::Start);
    sim.tick(901 * S);
    assert_eq!(sim.state.last_closed_phase(), None, "no shots in phase 0");
    sim.cmd(950 * S, Command::NextPhase);
    let closed = sim.state.last_closed_phase();
    assert_eq!(closed, Some((900 * S, 950 * S, "t")));
}

#[test]
fn fr_ses_006_each_edit_tells_its_shot_one_time_and_keeps_its_status() {
    let mut sim = Sim::new("free_training");
    for t in 1..=4 {
        sim.shot(t * S, score(9, 90));
    }
    let id = ShotId;
    sim.cmd(5 * S, Command::Delete { shot_id: id(3) });
    sim.cmd(6 * S, Command::Exclude { shot_id: id(2) });
    let unscored = ShotInput {
        score: None,
        position_mm: None,
    };
    let rescore = |sim: &mut Sim, k: u32, input: ShotInput| -> Vec<(u32, ShotStatus)> {
        let command = Command::Rescore {
            shot_id: id(k),
            input,
        };
        let updated = sim.cmd(7 * S, command).into_iter();
        updated
            .filter_map(|effect| match effect {
                Effect::ShotUpdated { shot } => Some((shot.id.0, shot.status)),
                _ => None,
            })
            .collect()
    };
    // A new value, and the same value again: one message each.
    for input in [score(8, 85), score(8, 85)] {
        assert_eq!(rescore(&mut sim, 1, input), [(1, ShotStatus::Valid)]);
        assert_eq!(rescore(&mut sim, 2, input), [(2, ShotStatus::Excluded)]);
        assert_eq!(rescore(&mut sim, 3, input), [(3, ShotStatus::Deleted)]);
    }
    assert_eq!(rescore(&mut sim, 1, unscored), [(1, ShotStatus::Unscored)]);
    let back = rescore(&mut sim, 1, score(8, 85));
    assert_eq!(back, [(1, ShotStatus::Valid)]);
}

#[test]
fn fr_mod_009_a_restore_that_completes_the_phase_ends_it() {
    let mut sim = short_match();
    sim.shot(5 * S, score(9, 90));
    sim.cmd(6 * S, Command::Undo);
    sim.shot(7 * S, score(9, 90));
    assert!(phase_ends(&sim.log).is_empty());
    let restore = Command::Restore { shot_id: ShotId(0) };
    sim.cmd(8 * S, restore);
    let ends = [(0, PhaseEndReason::Shots, 8 * S)];
    assert_eq!(phase_ends(&sim.log), ends);
    assert_eq!(sim.state.status, SessionStatus::Ended);
}

#[test]
fn fr_mod_006_the_elimination_points_count_the_match_shots_without_the_deleted_ones() {
    let settings = SessionSettings::default();
    let mut sim = changed("issf_10m_final", &settings, |preset| {
        preset.phases.remove(1);
        let windows = preset.phases[1].windows.as_mut();
        let Some(Windows::FinalSeries(stages)) = windows else {
            panic!("the elimination stage has windows");
        };
        stages.elimination_after_shots = vec![2];
    });
    sim.cmd(0, Command::Start);
    sim.shot(10 * S, score(9, 90));
    sim.tick(300 * S);
    let points = |sim: &Sim| -> Vec<(u32, i64)> {
        let log = sim.log.iter();
        log.filter_map(|effect| match effect {
            Effect::EliminationPoint { after_shot, t_us } => Some((*after_shot, *t_us)),
            _ => None,
        })
        .collect()
    };
    sim.shot(310 * S, score(9, 90));
    sim.cmd(311 * S, Command::Undo);
    sim.shot(312 * S, score(9, 90));
    assert_eq!(points(&sim), []);
    sim.shot(385 * S, score(9, 90));
    assert_eq!(points(&sim), [(2, 385 * S)]);
}
