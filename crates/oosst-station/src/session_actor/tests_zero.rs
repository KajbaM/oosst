//! A zero change must not count twice for a shot from before the change
//! (FR-CAL-010, FR-CAL-011, docs/10 §6.6).

use super::mpi::MpiSelection;
use super::tests::simulator_actor;
use super::tests_runtime::camera_shot;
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
