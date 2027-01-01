//! A zero change must not count twice for a shot from before the change
//! (FR-CAL-010, FR-CAL-011, docs/10 §6.6).

use super::mpi::MpiSelection;
use super::tests::{simulator_actor, spec, with_preset};
use super::tests_runtime::camera_shot;
use super::zero_proposal::ZeroProposal;
use super::*;
use oosst_core::correction::CorrectionScope::{self, FromNow, FromShot, Session};
use oosst_core::AimPosition;

/// A session with 3 shots at x = 3 mm.
fn actor() -> Actor {
    let (mut actor, _events) = simulator_actor("issf_10m_air_pistol");
    for second in 1..=3 {
        camera_shot(&mut actor, second * 5_000_000, 3.0).expect("shot");
    }
    actor
}

fn zero(actor: &Actor) -> AimPosition {
    AimPosition {
        x_mm: actor.snapshot.zero_x_mm,
        y_mm: actor.snapshot.zero_y_mm,
    }
}

fn mpi_zero(actor: &mut Actor, scope: CorrectionScope) -> f64 {
    let from = zero(actor);
    let result = actor
        .mpi_zero(&MpiSelection::LastN(3), from, scope)
        .expect("MPI zero");
    result.correction.dx_mm
}

fn nudge(actor: &mut Actor, x_mm: f64) {
    let from = zero(actor);
    let to = AimPosition {
        x_mm: from.x_mm + x_mm,
        ..from
    };
    actor.change_zero(from, to, FromNow).expect("nudge");
}

fn places(actor: &Actor) -> Vec<f64> {
    let shots = actor.snapshot.shots.iter();
    shots.map(|shot| (shot.x_mm * 1e6).round() / 1e6).collect()
}

#[test]
fn fr_cal_010_a_second_mpi_zero_of_the_same_shots_changes_nothing() {
    let mut actor = actor();
    assert_eq!(mpi_zero(&mut actor, FromNow), -3.0);
    assert_eq!(zero(&actor).x_mm, -3.0);
    // The shots keep their places, but the zero is already correct.
    assert_eq!(places(&actor), [3.0; 3]);
    assert_eq!(mpi_zero(&mut actor, FromNow), 0.0);
    assert_eq!(zero(&actor).x_mm, -3.0);
    // The shots now also get this zero, so the group is at the centre.
    assert_eq!(mpi_zero(&mut actor, Session), -3.0);
    assert_eq!(zero(&actor).x_mm, -3.0);
    assert_eq!(places(&actor), [0.0; 3]);
    // Each shot has the current zero now.
    assert_eq!(mpi_zero(&mut actor, Session), 0.0);
}

/// Each target has its own zero (docs/12 §3.4), so the shots on the former
/// target do not move the zero of the target in use.
#[test]
fn fr_cal_010_an_mpi_zero_uses_only_the_shots_on_the_target_in_use() {
    use super::tests_phase_end::{timed_phases, PRECISION, RAPID};
    let (sender, _events) = tokio::sync::broadcast::channel(1024);
    let mut actor = Actor::new(sender);
    let mut swap = spec("swap", PRECISION, "simulator");
    swap.preset = Some(Box::new(timed_phases(&[PRECISION, RAPID])));
    actor.new_session(swap).expect("session");
    actor.set_manual_clock(0);
    camera_shot(&mut actor, 1_000_000, 40.0).expect("precision shot");
    actor.set_manual_clock(4_000_000);
    actor
        .apply_command(oosst_core::session::Command::ConfirmTargetSwap)
        .expect("target change");
    camera_shot(&mut actor, 6_000_000, 4.0).expect("rapid shot");
    let from = zero(&actor);
    let other = actor.snapshot.shots[0].id;
    for (selection, code) in [
        (MpiSelection::LastN(2), "invalid_state"),
        (MpiSelection::ShotIds(vec![other]), "not_found"),
    ] {
        let refused = actor.mpi_zero(&selection, from, FromNow);
        assert_eq!(refused.expect_err("other target").code, code);
    }
    let result = actor
        .mpi_zero(&MpiSelection::LastN(1), from, FromNow)
        .expect("MPI zero");
    assert_eq!(result.correction.dx_mm, -4.0);
}

#[test]
fn fr_cal_010_an_mpi_zero_can_use_shots_of_two_zeros() {
    let mut actor = actor();
    nudge(&mut actor, -2.0);
    // The same aim gives 1 mm with the new zero.
    camera_shot(&mut actor, 20_000_000, 1.0).expect("shot");
    assert_eq!(mpi_zero(&mut actor, FromNow), -1.0);
    assert_eq!(zero(&actor).x_mm, -3.0);
}

#[test]
fn fr_cal_011_a_correction_after_a_nudge_starts_from_the_zero_of_the_shot() {
    for (scope, moved) in [(FromShot, [3.0, 3.0, 0.0]), (Session, [0.0, 0.0, 0.0])] {
        let mut actor = actor();
        nudge(&mut actor, -2.0);
        let plan = actor
            .correct_last_shot(None, 0.0, 0.0, scope)
            .expect("correction");
        assert_eq!((plan.dx_mm, plan.zero_x_mm), (-3.0, -3.0));
        assert_eq!(zero(&actor).x_mm, -3.0);
        assert_eq!(places(&actor), moved);
        // The last shot has the current zero now.
        let plan = actor
            .correct_last_shot(None, 0.5, 0.0, scope)
            .expect("correction");
        assert_eq!((plan.dx_mm, plan.zero_x_mm), (0.5, -2.5));
    }
}

/// A quick zero with `shots` calibration shots at x = `x_mm`.
fn quick_zero(shots: i64, x_mm: f64) -> Actor {
    let (events, _) = tokio::sync::broadcast::channel(64);
    let mut actor = Actor::new(events);
    actor
        .new_session(with_preset(
            spec("zero", "issf_10m_air_pistol", "simulator"),
            "quick_zero_then_free",
        ))
        .expect("session");
    actor.set_manual_clock(0);
    for second in 1..=shots {
        camera_shot(&mut actor, second * 5_000_000, x_mm).expect("shot");
    }
    actor
}

fn proposal(actor: &mut Actor) -> Option<ZeroProposal> {
    actor.sync_snapshot();
    actor.snapshot.zero_proposal.clone()
}

#[test]
fn fr_cal_018_a_quick_zero_proposes_the_zero_change_until_it_is_applied() {
    let mut actor = quick_zero(4, 3.0);
    assert_eq!(proposal(&mut actor), None, "the phase still runs");
    camera_shot(&mut actor, 25_000_000, 3.0).expect("shot");
    let offer = proposal(&mut actor).expect("proposal");
    assert_eq!(offer.shot_ids.len(), 5);
    assert_eq!((offer.dx_mm, offer.dy_mm, offer.large), (-3.0, 0.0, false));
    // The command with these shots makes this change, and the proposal ends.
    let from = zero(&actor);
    let applied = actor
        .mpi_zero(&MpiSelection::ShotIds(offer.shot_ids), from, FromNow)
        .expect("MPI zero");
    assert_eq!(applied.correction.dx_mm, offer.dx_mm);
    assert_eq!(proposal(&mut actor), None);
}

#[test]
fn fr_cal_018_the_next_shot_ends_the_proposal() {
    let mut actor = quick_zero(5, 30.0);
    assert!(proposal(&mut actor).expect("proposal").large);
    camera_shot(&mut actor, 40_000_000, 0.0).expect("shot");
    assert_eq!(proposal(&mut actor), None);
}

#[test]
fn fr_cal_018_few_shots_or_the_wizard_give_no_proposal() {
    let mut actor = quick_zero(2, 3.0);
    actor
        .apply_command(oosst_core::session::Command::NextPhase)
        .expect("next phase");
    assert_eq!(proposal(&mut actor), None, "2 shots");
    let mut actor = quick_zero(5, 3.0);
    actor.wizard_used = true;
    assert_eq!(proposal(&mut actor), None, "the wizard ran");
    let mut actor = self::actor();
    assert_eq!(proposal(&mut actor), None, "practice shots");
}
