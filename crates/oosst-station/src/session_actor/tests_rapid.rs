//! Several shots without a target exit in a rapid-fire window (FR-TRK-006,
//! docs/08 §7, Q-TRK-6).

use super::tests::{camera_aim, spec};
use super::tests_phase_end::RAPID;
use super::view::{EpisodeKind, SoundSource};
use super::*;
use oosst_core::vision::EpisodeEndReason;

/// One series of `shots` in a window that opens at 1 s for `open_s`.
fn window_preset(shots: u32, open_s: u32) -> oosst_core::session::Preset {
    serde_json::from_value(json!({
        "schema": "oosst.preset.v1", "id": "rapid_window", "name": "Rapid window",
        "discipline": "*", "scoring_totals": "discipline_default", "start": "auto",
        "pause_stops_timer": true, "auto_end": false,
        "phases": [{
            "kind": "timed_series", "label": "Series", "shot_kind": "match",
            "duration_s": null, "max_shots": null, "series_size": shots,
            "accept_shots": true,
            "windows": {"type": "series", "count": 2, "shots": shots, "ready_s": 0,
                "attention_delay_s": 1, "open_s": open_s, "between_s": 30},
            "end_when": ["shots"], "out_of_window_policy": "flag", "signals": [],
            "target_id": RAPID
        }],
    }))
    .expect("preset")
}

struct Rig {
    actor: Actor,
    rx: broadcast::Receiver<ServerEvent>,
    origin: Instant,
    frame: u64,
}

impl Rig {
    fn new(shots: u32, open_s: u32, rapid_fire_shot_s: u32) -> Self {
        let (sender, rx) = broadcast::channel(1 << 16);
        let mut actor = Actor::new(sender);
        let mut spec = spec("rapid", RAPID, "camera");
        spec.preset = Some(Box::new(window_preset(shots, open_s)));
        actor.new_session(spec).expect("session");
        Arc::make_mut(&mut actor.settings).trace.rapid_fire_shot_s = rapid_fire_shot_s;
        let origin = actor.clock_origin.expect("session clock");
        Self {
            actor,
            rx,
            origin,
            frame: 0,
        }
    }

    /// Frames every 10 ms up to `to_us`. The aim is on the target.
    fn aim_until(&mut self, to_us: i64) {
        while (self.frame as i64) * 10_000 < to_us {
            let t_us = self.frame * 10_000;
            self.actor.set_manual_clock(t_us as i64);
            // The camera times need the origin of the clock.
            self.actor.clock_origin = Some(self.origin);
            self.actor.camera_sample(camera::CameraSample {
                at: self.origin + Duration::from_micros(t_us),
                vision_end: None,
                sample: camera::valid_test_sample(self.frame, 48.0, 48.0, 20.0),
                aim: Some(oosst_core::AimPosition {
                    x_mm: 0.0,
                    y_mm: 0.0,
                }),
                interpolated_join: false,
                provisional: false,
                raw_frame: None,
                unscaled: None,
            });
            self.actor.tick();
            self.frame += 1;
        }
    }

    /// A shot at `t_us` whose decision comes 80 ms later.
    fn shot(&mut self, t_us: i64) -> Result<u32, String> {
        self.aim_until(t_us + 80_000);
        self.actor
            .decide_shot(t_us, SoundSource::Audio, camera_aim(0.0, 0.0), true)
    }

    /// `more_shots_until_us` of each `shot.created` message.
    fn announced(&mut self) -> Vec<Option<i64>> {
        let mut found = Vec::new();
        while let Ok(event) = self.rx.try_recv() {
            if event.kind == "shot.created" {
                found.push(event.data["more_shots_until_us"].as_i64());
            }
        }
        found
    }
}

/// Scenario "Five shots in 4 s": the gun stays on the target.
#[test]
fn fr_trk_006_five_shots_in_four_seconds_need_no_target_exit() {
    let mut rig = Rig::new(5, 4, 10);
    let times = [2_000_000, 2_800_000, 3_600_000, 4_300_000, 4_950_000];
    for t_us in times {
        rig.shot(t_us).expect("shot in the window");
    }
    // The end of the window at 5 s, plus the time of a late decision.
    let until = Some(5_300_000);
    assert_eq!(rig.announced(), [until, until, until, until, None]);
    rig.aim_until(8_000_000);
    rig.actor.sync_snapshot();
    let shots = &rig.actor.snapshot.shots;
    assert_eq!(shots.iter().map(|s| s.t_us).collect::<Vec<_>>(), times);
    for (index, shot) in shots.iter().enumerate() {
        assert_eq!(shot.episode_start_us, 0);
        assert_eq!(shot.number_in_series, Some(index as u32 + 1));
        assert!(!shot.out_of_window && shot.followthrough_complete);
        // The aiming time starts after the previous shot.
        let metrics = shot.metrics.as_ref().expect("metrics");
        let from = if index == 0 { 0 } else { times[index - 1] };
        let expected = (times[index] - from) as f64 / 1e6;
        let aiming = metrics["aiming_time_s"].as_f64().expect("aiming time");
        assert!((aiming - expected).abs() < 0.021, "{aiming} {expected}");
    }
    let [episode] = rig.actor.snapshot.episodes.as_slice() else {
        panic!("one episode: {:?}", rig.actor.snapshot.episodes);
    };
    assert_eq!(episode.kind, EpisodeKind::Shot);
    assert_eq!(episode.shot_ids, [0, 1, 2, 3, 4]);
    assert_eq!(episode.end_reason, EpisodeEndReason::PostShot);
    assert_eq!(episode.t_end_us, 6_450_000);
    // The series is full: the usual rule holds again.
    let refused = rig.shot(8_100_000).expect_err("held trace");
    assert!(refused.contains("Move aim"), "{refused}");
}

/// Scenario "Slow shots in a rapid-fire window": the time between two shots
/// is longer than the post-shot window.
#[test]
fn fr_trk_006_shots_after_the_post_shot_window_stay_in_the_trace() {
    let mut rig = Rig::new(5, 20, 10);
    for t_us in [3_000_000, 7_000_000, 11_000_000] {
        rig.shot(t_us).expect("shot in the window");
    }
    // Two shots are missing: the episode ends with the window.
    rig.aim_until(24_000_000);
    rig.actor.sync_snapshot();
    let [episode] = rig.actor.snapshot.episodes.as_slice() else {
        panic!("one episode: {:?}", rig.actor.snapshot.episodes);
    };
    assert_eq!(episode.shot_ids, [0, 1, 2]);
    assert_eq!(episode.t_end_us, 21_300_000);
    let shots = &rig.actor.snapshot.shots;
    assert!(shots.iter().all(|shot| shot.followthrough_complete));
    rig.shot(24_100_000).expect_err("held trace");
}

/// Scenarios "Long window" and "Rule off".
#[test]
fn fr_trk_006_other_windows_keep_the_target_exit() {
    for (shots, open_s, rapid_fire_shot_s) in [(5, 51, 10), (5, 4, 0), (1, 4, 10)] {
        let mut rig = Rig::new(shots, open_s, rapid_fire_shot_s);
        rig.shot(2_000_000).expect("first shot");
        let refused = rig.shot(4_000_000).expect_err("held trace");
        assert!(refused.contains("Move aim"), "{refused}");
        assert_eq!(rig.announced(), [None]);
    }
}

/// The shot decision knows the window, also when it comes after the end of
/// the window. The refractory time then is at most 500 ms.
#[test]
fn fr_trk_006_the_shot_decision_knows_the_rapid_fire_window() {
    let mut rig = Rig::new(5, 4, 10);
    let origin = rig.origin;
    let at = |t_us: u64| origin + Duration::from_micros(t_us);
    rig.aim_until(500_000);
    let before = rig.actor.input_view();
    assert!(!before.rapid_fire_at(at(500_000)), "before the window");
    rig.aim_until(4_900_000);
    rig.actor.input_view();
    rig.aim_until(5_100_000);
    let after = rig.actor.input_view();
    assert!(after.rapid_fire_at(at(4_950_000)), "in the window");
    assert!(!after.rapid_fire_at(at(5_050_000)), "after the window");
    // One shot for each 50 s is not rapid fire.
    let mut slow = Rig::new(5, 250, 10);
    slow.aim_until(2_000_000);
    let origin = slow.origin;
    let view = slow.actor.input_view();
    assert!(!view.rapid_fire_at(origin + Duration::from_secs(2)));
}
