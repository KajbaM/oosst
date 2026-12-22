//! The metrics patch off the hot path (NFR-REL-002, FR-SHOT-006, OpenSpec
//! change `shot-work-flat` design D2): the patch skips the shots whose
//! inputs did not change, and a result of an older shot list is not
//! applied.

use super::tests_flush::{camera_actor, feed, feed_at};
use super::*;
use oosst_core::settings::TenACenter;
use std::collections::BTreeSet;

/// A camera actor with `ten_a_center` = `mode`.
fn actor_with(mode: TenACenter) -> (Actor, Instant) {
    let (mut actor, origin) = camera_actor();
    let mut settings = (*actor.settings).clone();
    settings.metrics.ten_a_center = mode;
    actor.set_session_settings(settings);
    (actor, origin)
}

/// 8 s of aim with an off-target pause (a new episode), then a shot at
/// `x_mm`. The patch that the shot asks for does not run.
pub(super) fn shot(actor: &mut Actor, origin: Instant, mut t_us: i64, x_mm: f64) -> i64 {
    for second in 0..8 {
        if second == 5 {
            feed_at(actor, origin, t_us, t_us + 1_000_000, 1000.0);
        } else if second == 6 {
            feed_at(actor, origin, t_us, t_us + 600_000, 1000.0);
            feed(actor, origin, t_us + 600_000, t_us + 1_000_000);
        } else {
            feed(actor, origin, t_us, t_us + 1_000_000);
        }
        t_us += 1_000_000;
    }
    actor
        .decide_shot(
            t_us,
            view::SoundSource::Camera,
            super::tests::camera_aim(x_mm, 0.0),
            false,
        )
        .expect("shot");
    t_us
}

/// `count` shots, each with its patch, as the actor loop runs them.
pub(super) fn session(actor: &mut Actor, origin: Instant, count: u32) -> i64 {
    let mut t_us = 0;
    for number in 0..count {
        t_us = shot(actor, origin, t_us, f64::from(number % 4) - 1.5);
        actor.run_patch_now();
    }
    t_us
}

/// The metrics of each shot, by id.
fn metrics(actor: &Actor) -> Vec<(u32, Option<Value>)> {
    actor
        .snapshot
        .shots
        .iter()
        .map(|shot| (shot.id, shot.metrics.clone()))
        .collect()
}

/// A full patch (all shots) after `actor` is up to date changes nothing.
fn assert_equal_to_a_full_patch(actor: &mut Actor) {
    let before = metrics(actor);
    let mut events = actor.events.subscribe();
    actor.patch_keys.clear();
    actor.want_metrics_patch();
    actor.run_patch_now();
    assert_eq!(metrics(actor), before);
    while let Ok(event) = events.try_recv() {
        assert_ne!(event.kind, "shot.metrics_patch");
    }
}

#[test]
fn nfr_rel_002_fr_shot_006_patch_skips_shots_with_unchanged_centres() {
    let (mut actor, origin) = actor_with(TenACenter::MpiSeries);
    let t_us = session(&mut actor, origin, 24);
    let previous = actor.snapshot.shots.last().expect("shots").id;
    shot(&mut actor, origin, t_us, 0.5);
    let new = actor.snapshot.shots.last().expect("new shot").clone();
    let input = actor.start_patch().expect("patch input");
    // The shots of the series of the new shot, and the shot before it: its
    // follow-through added its kept samples after its own patch.
    let expected: BTreeSet<u32> = actor
        .snapshot
        .shots
        .iter()
        .filter(|shot| actor.shot_points.contains_key(&shot.id))
        .filter(|shot| shot.series_index == new.series_index || shot.id == previous)
        .map(|shot| shot.id)
        .collect();
    let ids: BTreeSet<u32> = input.ids().into_iter().collect();
    assert_eq!(ids, expected);
    assert!(
        ids.len() * 2 < actor.shot_points.len(),
        "{} of {} shots in the patch",
        ids.len(),
        actor.shot_points.len()
    );
    let result = input.compute();
    actor.finish_patch(result);
    assert_equal_to_a_full_patch(&mut actor);
}

#[test]
fn nfr_rel_002_fr_shot_006_patch_result_with_an_old_revision_is_not_applied() {
    let (mut actor, origin) = actor_with(TenACenter::MpiSession);
    let t_us = session(&mut actor, origin, 6);
    let t_us = shot(&mut actor, origin, t_us, 60.0);
    let old = actor.start_patch().expect("patch input");
    let t_us = shot(&mut actor, origin, t_us, 70.0);
    // The second shot changed the shot list: the first result is old.
    actor.patch_wanted = false;
    let before = metrics(&actor);
    let mut events = actor.events.subscribe();
    actor.finish_patch(old.compute());
    assert_eq!(metrics(&actor), before);
    assert!(events.try_recv().is_err(), "no event of an old result");
    assert!(actor.patch_wanted, "an old result asks for a new patch");
    actor.run_patch_now();
    assert_ne!(metrics(&actor), before, "the new patch changes the values");
    assert_eq!(actor.snapshot.shots.len(), 8);
    assert!(actor.snapshot.shots.iter().all(|shot| shot.t_us <= t_us));
    assert_equal_to_a_full_patch(&mut actor);
}

#[test]
fn fr_data_002_patch_values_make_the_next_periodic_write_full() {
    let (mut actor, origin) = actor_with(TenACenter::MpiSession);
    let t_us = session(&mut actor, origin, 3);
    // The aim stays at the centre: the far shot moves the MPI so far that
    // the 10a0 values of the earlier shots change.
    shot(&mut actor, origin, t_us, 60.0);
    // The full write of the shot, before its patch.
    actor.dirty = false;
    let saved = Saved {
        snapshot: Arc::new(actor.snapshot.clone()),
        engine: actor.engine.clone(),
        light_writes: 0,
    };
    assert!(light_write_allowed(&actor, &saved));
    actor.run_patch_now();
    assert!(actor.patch_unsaved);
    assert!(!actor.dirty, "the patch does not wait for a write");
    assert!(!light_write_allowed(&actor, &saved));
    assert!(actor.periodic_save_due());
}
