//! Limits of the engine that the other tests do not reach: each test names
//! the value at the limit and the next one.

use super::tests_support::*;
use super::*;
use crate::settings::SessionSettings;

/// A 10 m pistol match of 2 shots or 60 s, with the cue `stop` at the end.
fn short_match() -> Sim {
    let mut short = preset("issf_10m_ap_qualification");
    short.phases.remove(0);
    let phase = &mut short.phases[0];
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
    let config = SessionConfig {
        created_us: 0,
        target_id: "t".into(),
        seed: 7,
    };
    let (state, log) =
        SessionState::new(short, &SessionSettings::default(), config).expect("valid preset");
    let mut sim = Sim { state, log };
    sim.cmd(0, Command::Start);
    sim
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
