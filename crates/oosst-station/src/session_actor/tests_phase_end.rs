//! Shots near the end of a phase (Q-SES-3, FR-MOD-001, docs/12 §4): the
//! phase at the shot time counts, also when the decision comes after the
//! end of the phase, after a target change or after the end of the session.

use super::tests::{camera_aim, spec};
use super::view::{EpisodeKind, SoundSource};
use super::*;
use oosst_core::vision::flags;

pub(super) const PRECISION: &str = "issf_25m_precision_pistol";
pub(super) const RAPID: &str = "issf_25m_rapid_fire_pistol";

/// A preset with one timed phase of 4 s for each target.
pub(super) fn timed_phases(targets: &[&str]) -> oosst_core::session::Preset {
    let phases: Vec<Value> = targets
        .iter()
        .map(|target| {
            json!({"kind": "match", "label": "Match", "shot_kind": "match", "duration_s": 4.0,
                "max_shots": null, "series_size": 10, "accept_shots": true, "windows": null,
                "end_when": ["time"], "out_of_window_policy": "flag", "signals": [],
                "target_id": target})
        })
        .collect();
    serde_json::from_value(json!({
        "schema": "oosst.preset.v1", "id": "timed_phases", "name": "Timed phases",
        "discipline": "*", "scoring_totals": "discipline_default", "start": "auto",
        "pause_stops_timer": true, "auto_end": true, "phases": phases,
    }))
    .expect("preset")
}

/// A camera session with the preset, and frames every 10 ms for 4 s.
fn session(targets: &[&str]) -> Actor {
    let (sender, _) = broadcast::channel(1 << 16);
    let mut actor = Actor::new(sender);
    let mut spec = spec("phase end", targets[0], "camera");
    spec.preset = Some(Box::new(timed_phases(targets)));
    actor.new_session(spec).expect("session");
    let origin = actor.clock_origin.expect("session clock");
    for frame in 0..400_u64 {
        let mut sample = camera::valid_test_sample(frame, 48.0, 48.0, 20.0);
        sample.flags &= !flags::REJECTED;
        actor.camera_sample(camera::CameraSample {
            at: origin + Duration::from_millis(frame * 10),
            vision_end: None,
            sample,
            aim: Some(oosst_core::AimPosition {
                x_mm: 40.0,
                y_mm: 0.0,
            }),
            interpolated_join: false,
            provisional: false,
            raw_frame: None,
            unscaled: None,
        });
    }
    actor
}

fn shot(actor: &mut Actor, t_us: i64) -> Result<u32, String> {
    actor.decide_shot(t_us, SoundSource::Audio, camera_aim(40.0, 0.0), true)
}

#[test]
fn fr_mod_001_a_shot_before_the_end_of_the_session_counts() {
    let mut actor = session(&[PRECISION]);
    actor.set_manual_clock(4_050_000);
    assert_eq!(actor.snapshot.status, "ended");
    shot(&mut actor, 3_960_000).expect("shot before the end");
    actor.sync_snapshot();
    let recorded = actor.snapshot.shots[0].clone();
    assert_eq!((recorded.t_us, recorded.episode_start_us), (3_960_000, 0));
    assert_eq!(recorded.score_int, 9);
    // FR-SES-007: the series size of the phase.
    assert_eq!(recorded.series_size, Some(10));
    assert!(
        recorded.followthrough_complete,
        "the end completes the shot"
    );
    assert!(recorded.metrics.is_some());
    let summary = actor.snapshot.summary.as_ref().expect("summary");
    assert_eq!(json!(summary)["by_kind"]["match"]["shots"], 1);
    let episode = actor.snapshot.episodes.last().expect("episode");
    assert_eq!(episode.kind, EpisodeKind::Shot);
    assert_eq!(episode.shot_ids, [recorded.id]);
    assert_eq!(actor.snapshot.status, "ended");
    // One shot for each aiming run, and no shot after the end.
    let error = shot(&mut actor, 3_980_000).expect_err("the same run");
    assert!(error.contains("Move aim outside"), "{error}");
    let error = shot(&mut actor, 4_010_000).expect_err("after the end");
    assert!(error.contains("no_session"), "{error}");
}

#[test]
fn fr_shot_011_a_rejected_sound_can_become_a_shot_after_the_end() {
    let mut actor = session(&[PRECISION]);
    shot(&mut actor, 2_000_000).expect("shot");
    shot(&mut actor, 3_900_000).expect_err("the aim did not leave the target");
    let sound = actor.snapshot.sound_events.last().expect("event").id;
    actor.set_manual_clock(9_000_000);
    assert_eq!(actor.snapshot.status, "ended");
    actor
        .action("shot.promote", &json!({"sound_event_id": sound}))
        .expect("promote after the end");
    assert_eq!(actor.snapshot.shots.len(), 2);
    assert_eq!(actor.snapshot.shots[1].t_us, 3_900_000);
}

/// 40 mm from the centre is a 9 on the precision target and a 10 on the
/// rapid-fire target.
#[test]
fn fr_sco_009_a_late_shot_scores_on_the_target_at_its_time() {
    let mut actor = session(&[PRECISION, RAPID]);
    shot(&mut actor, 2_000_000).expect("shot");
    shot(&mut actor, 3_000_000).expect_err("the aim did not leave the target");
    let sound = actor.snapshot.sound_events.last().expect("event").id;
    actor.clock_us = 4_050_000;
    actor.tick_engine();
    assert_eq!(actor.snapshot.target_id, RAPID);
    let closed = actor.input_view().closed.expect("closed phase");
    assert_eq!(closed.target_id, PRECISION);
    actor
        .action("shot.promote", &json!({"sound_event_id": sound}))
        .expect("promote after the target change");
    let late = &actor.snapshot.shots[1];
    assert_eq!((late.target_id.as_str(), late.score_int), (PRECISION, 9));
}

#[test]
fn fr_shot_006_the_devices_stay_on_for_the_last_shot() {
    let mut actor = session(&[PRECISION]);
    let origin = actor.clock_origin.expect("session clock");
    let at = |ms: u64| origin + Duration::from_millis(ms);
    let running = actor.input_view();
    assert_eq!(running.closed, None);
    assert!(running.needs_devices(false, at(3_000)));
    actor.clock_us = 4_050_000;
    actor.tick_engine();
    let ended = actor.input_view();
    assert_eq!(ended.status, "ended");
    assert!(ended.closed_at(at(3_990)).is_some());
    assert!(ended.closed_at(at(4_000)).is_none());
    assert!(ended.needs_devices(false, at(4_200)));
    assert!(!ended.needs_devices(false, at(4_400)));
    assert!(ended.needs_devices(true, at(4_400)));
}
