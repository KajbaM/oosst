//! Re-arm of the held trace on target loss, held runs and the run of a
//! promoted shot (FR-TRK-002, docs/08 §7, docs/09 §5.3).

use super::tests::{camera_aim, spec};
use super::view::{EpisodeKind, SoundSource};
use super::*;
use crate::session_api::default_target;
use oosst_core::vision::flags;

/// A camera session that feeds 10 ms frames on the session clock.
struct Rig {
    actor: Actor,
    rx: broadcast::Receiver<ServerEvent>,
    origin: Instant,
}

impl Rig {
    fn new() -> Self {
        Self::with_settings(Settings::default())
    }

    fn with_settings(settings: Settings) -> Self {
        let (sender, rx) = broadcast::channel(1 << 16);
        let mut actor = Actor::new(sender);
        actor.settings = Arc::new(settings);
        actor
            .new_session(spec("rearm", &default_target(), "camera"))
            .expect("session");
        let origin = actor.clock_origin.expect("session clock");
        Self { actor, rx, origin }
    }

    /// Frames every 10 ms in [from_us, to_us): the aim at the centre, or
    /// no target. The actor ticks after each frame.
    fn frames(&mut self, from_us: i64, to_us: i64, visible: bool) {
        let mut t_us = from_us;
        while t_us < to_us {
            let mut sample = camera::valid_test_sample((t_us / 10_000) as u64, 48.0, 48.0, 20.0);
            if !visible {
                sample.flags = flags::REJECTED | flags::REJ_NO_CANDIDATE;
            }
            self.actor.camera_sample(camera::CameraSample {
                at: self.origin + Duration::from_micros(t_us as u64),
                vision_end: None,
                sample,
                aim: visible.then_some(oosst_core::AimPosition {
                    x_mm: 0.0,
                    y_mm: 0.0,
                }),
                interpolated_join: false,
                provisional: false,
                raw_frame: None,
                unscaled: None,
            });
            self.actor.tick();
            t_us += 10_000;
        }
    }

    /// An audio decision at `t_us` with the aim at the centre.
    fn shot(&mut self, t_us: i64) -> Result<u32, String> {
        self.actor
            .decide_shot(t_us, SoundSource::Audio, camera_aim(0.0, 0.0), true)
    }

    fn episode_starts(&mut self) -> Vec<i64> {
        let mut starts = Vec::new();
        while let Ok(event) = self.rx.try_recv() {
            if event.kind == "episode.start" {
                starts.push(event.data["t_start_us"].as_i64().expect("start"));
            }
        }
        starts
    }

    fn promote_last_rejection(&mut self) {
        let event = self
            .actor
            .snapshot
            .sound_events
            .iter()
            .rev()
            .find(|event| !event.accepted)
            .cloned()
            .expect("rejected event");
        assert_eq!(event.reason.as_deref(), Some("not_aiming"));
        self.actor
            .action("shot.promote", &json!({"sound_event_id": event.id}))
            .expect("promote");
    }
}

/// Scenario "Target loss before the decision": recoil takes the target out
/// of view 10 ms after the shot, and the decision comes 60 ms later. The
/// shot is recorded, and the loss re-arms the trace for the next shot.
#[test]
fn fr_trk_002_recoil_before_the_decision_does_not_reject_the_shot() {
    let mut rig = Rig::new();
    rig.frames(0, 3_010_000, true);
    rig.frames(3_010_000, 3_070_000, false);
    rig.shot(2_998_000).expect("shot before the loss");
    rig.frames(3_070_000, 3_400_000, false);
    rig.frames(3_400_000, 5_000_000, true);
    let shot = &rig.actor.snapshot.shots[0];
    assert_eq!((shot.t_us, shot.episode_start_us), (2_998_000, 0));
    rig.frames(5_000_000, 6_600_000, false);
    rig.frames(6_600_000, 8_000_000, true);
    rig.shot(8_000_000).expect("next shot");
    // A sound after the loss is not a shot at the target.
    let mut rig = Rig::new();
    rig.frames(0, 3_000_000, true);
    rig.frames(3_000_000, 3_070_000, false);
    assert!(rig.shot(3_060_000).is_err());
}

/// Scenario "Target loss re-arms the held trace": 1600 ms without a target
/// after the post-shot window re-arms the trace (`outside_hold_ms` 1500).
#[test]
fn fr_trk_002_target_loss_rearms_held_trace() {
    let mut rig = Rig::new();
    rig.frames(0, 3_000_000, true);
    rig.shot(3_000_000).expect("first shot");
    rig.frames(3_000_000, 4_600_000, true);
    rig.frames(4_600_000, 6_200_000, false);
    rig.episode_starts();
    rig.frames(6_200_000, 7_500_000, true);
    assert_eq!(rig.episode_starts(), vec![6_200_000]);
    rig.shot(7_500_000).expect("second shot is accepted");
    assert_eq!(rig.actor.snapshot.shots[1].episode_start_us, 6_200_000);
}

/// Scenario "A short loss does not re-arm": 1000 ms without a target.
#[test]
fn fr_trk_002_short_loss_keeps_trace_held() {
    let mut rig = Rig::new();
    rig.frames(0, 3_000_000, true);
    rig.shot(3_000_000).expect("first shot");
    rig.frames(3_000_000, 4_600_000, true);
    rig.frames(4_600_000, 5_600_000, false);
    rig.episode_starts();
    rig.frames(5_600_000, 7_000_000, true);
    assert!(rig.episode_starts().is_empty());
    let refused = rig.shot(7_000_000).expect_err("trace is held");
    assert!(refused.contains("Move aim"), "{refused}");
    let event = rig.actor.snapshot.sound_events.last().expect("event");
    assert_eq!(event.reason.as_deref(), Some("not_aiming"));
}

/// The live trace of a browser: it gets only the events of the station.
fn client_trace(rig: &mut Rig) -> oosst_core::trace::LiveTrace {
    let mut client = oosst_core::trace::LiveTrace::default();
    client.configure_target(rig.actor.target.as_ref().expect("target"));
    let mut seq = 0;
    while let Ok(event) = rig.rx.try_recv() {
        seq += 1;
        match event.kind {
            "aim" => {
                let at = |key: &str| event.data[key].as_f64().expect("aim");
                client.push(at("x_mm"), at("y_mm"), event.t_us, seq);
            }
            "tracking_lost" => client.observe_absence(event.t_us),
            "shot.created" => client.shot(event.t_us),
            _ => {}
        }
    }
    client
}

/// Scenario "The view re-arms with the station": a target loss while the
/// trace is held reaches the clients, so a browser starts the same trace.
#[test]
fn fr_trk_002_loss_of_held_trace_reaches_the_clients() {
    let mut rig = Rig::new();
    rig.frames(0, 3_000_000, true);
    rig.shot(3_000_000).expect("first shot");
    rig.frames(3_000_000, 4_600_000, true);
    // The loss is only a little longer than `outside_hold_ms`.
    rig.frames(4_600_000, 6_110_000, false);
    rig.frames(6_110_000, 7_500_000, true);
    assert_eq!(rig.actor.trace_gate.episode_start_us(), Some(6_110_000));
    let client = client_trace(&mut rig);
    assert_eq!(client.episode_start_us(), Some(6_110_000));
}

/// Scenario "Late frames of a loss give its start": a loaded host reports a
/// stall 500 ms after the last frame, and then the delayed frames come. The
/// aim was away for 1600 ms, so the next shot counts on the station, and a
/// browser starts the same trace.
#[test]
fn fr_trk_002_a_stall_before_the_loss_rearms_the_trace() {
    let mut rig = Rig::new();
    rig.frames(0, 3_000_000, true);
    rig.shot(3_000_000).expect("first shot");
    rig.frames(3_000_000, 4_600_000, true);
    rig.actor.report_tracking_lost(5_100_000);
    rig.frames(4_600_000, 6_200_000, false);
    rig.frames(6_200_000, 7_500_000, true);
    rig.shot(7_500_000).expect("the next shot counts");
    assert_eq!(rig.actor.snapshot.shots[1].episode_start_us, 6_200_000);
    let client = client_trace(&mut rig);
    assert_eq!(client.episode_start_us(), Some(6_200_000));
}

/// Scenario "A trace too short for an episode ends": one wrong detection,
/// then no target for 10 s. The next aim does not continue this trace.
#[test]
fn fr_trk_002_trace_without_an_episode_ends_after_a_loss() {
    let mut rig = Rig::new();
    rig.frames(0, 10_000, true);
    rig.frames(10_000, 10_000_000, false);
    rig.frames(10_000_000, 12_000_000, true);
    rig.shot(12_000_000).expect("shot");
    assert_eq!(rig.actor.snapshot.shots[0].episode_start_us, 10_000_000);
    let client = client_trace(&mut rig);
    assert_eq!(client.episode_start_us(), Some(10_000_000));
}

/// Scenario "A return inside the post-shot window starts an episode": with
/// a short `trace.outside_hold_ms`, the trace re-arms at the end of the
/// post-shot window. The new trace has its own episode.
#[test]
fn fr_trk_002_return_inside_the_post_shot_window_starts_an_episode() {
    let mut rig = Rig::new();
    let settings = oosst_core::trace::TraceSettings {
        outside_hold_ms: 500,
    };
    rig.actor.trace_gate.set_settings(settings).expect("valid");
    rig.frames(0, 3_000_000, true);
    // The post-shot window ends between two frames.
    rig.shot(2_997_000).expect("first shot");
    rig.frames(3_000_000, 3_100_000, true);
    rig.frames(3_100_000, 3_900_000, false);
    rig.frames(3_900_000, 6_000_000, true);
    let start = rig.actor.trace_gate.episode_start_us().expect("trace");
    assert!(start >= 4_500_000, "the trace has re-armed: {start}");
    rig.shot(6_000_000).expect("second shot");
    assert_eq!(rig.actor.snapshot.shots[1].episode_id, Some(1));
}

/// Held samples reach the recording with their run start, in time order.
/// A rejected frame breaks the path; a stall longer than `trace_gap_ms`
/// starts a new run.
#[test]
fn fr_trk_002_held_samples_are_recorded() {
    let mut rig = Rig::new();
    rig.actor.recording = true;
    rig.frames(0, 3_000_000, true);
    rig.shot(3_000_000).expect("shot");
    rig.frames(3_000_000, 5_000_000, true);
    rig.frames(5_000_000, 5_100_000, false);
    rig.frames(5_100_000, 6_000_000, true);
    // No frames from 6.0 s to 7.7 s (a stall, not a target loss).
    rig.frames(7_700_000, 8_000_000, true);
    let points = &rig.actor.recorded_points;
    assert!(points.windows(2).all(|p| p[0].point.t_us < p[1].point.t_us));
    let start_at = |t_us: i64| {
        points
            .iter()
            .find(|p| p.point.t_us == t_us)
            .map(|p| (p.episode_start_us, p.point.break_before))
    };
    assert_eq!(start_at(4_500_000), Some((0, false)), "post-shot window");
    assert_eq!(start_at(4_510_000), Some((4_510_000, true)), "first run");
    assert_eq!(start_at(4_990_000), Some((4_510_000, false)));
    assert_eq!(start_at(5_050_000), None, "a rejected frame adds no point");
    assert_eq!(start_at(5_100_000), Some((4_510_000, true)), "path break");
    assert_eq!(start_at(7_700_000), Some((7_700_000, true)), "second run");
    assert_eq!(points.len(), 500 + 90 + 30);
}

/// The scenario "Promoted shot gets the held run": aim inside the canvas
/// from 10.0 s to 14.0 s while the trace is held.
fn promoted_held_run() -> Rig {
    let mut rig = Rig::new();
    rig.actor.recording = true;
    rig.frames(0, 8_490_000, true);
    rig.shot(8_490_000).expect("first shot");
    rig.frames(8_490_000, 13_000_000, true);
    rig.shot(13_000_000).expect_err("trace is held");
    rig.frames(13_000_000, 14_000_000, true);
    rig.frames(14_000_000, 16_000_000, false);
    rig.promote_last_rejection();
    // The return after the re-arm completes the follow-through.
    rig.frames(16_000_000, 16_100_000, true);
    rig
}

#[test]
fn fr_trk_002_promoted_shot_gets_held_run() {
    let mut rig = promoted_held_run();
    rig.actor.sync_snapshot();
    let shot = rig.actor.snapshot.shots.last().expect("promoted shot");
    assert_eq!((shot.t_us, shot.episode_start_us), (13_000_000, 10_000_000));
    assert!(shot.followthrough_complete);
    let metrics = shot.metrics.as_ref().expect("metrics");
    assert_eq!(metrics["low_coverage"], false, "{metrics}");
    let episode_id = shot.episode_id.expect("episode");
    let episode = rig
        .actor
        .snapshot
        .episodes
        .iter()
        .find(|episode| episode.id == episode_id)
        .expect("stored episode");
    assert_eq!(episode.kind, EpisodeKind::Shot);
    assert_eq!(episode.shot_ids, vec![shot.id]);
    assert_eq!(
        (episode.t_start_us, episode.t_end_us),
        (10_000_000, 13_990_000)
    );
    // The first episode keeps its own shot.
    assert_eq!(rig.actor.snapshot.episodes[0].shot_ids, vec![0]);
}

/// Scenario "Promoted shot gets an earlier episode".
#[test]
fn fr_trk_002_promoted_shot_gets_earlier_episode() {
    let mut rig = Rig::new();
    rig.frames(0, 3_000_000, true);
    rig.shot(3_000_000).expect("first shot");
    rig.frames(3_000_000, 3_500_000, true);
    rig.shot(3_500_000).expect_err("one shot per trace");
    rig.frames(3_500_000, 4_600_000, true);
    rig.frames(4_600_000, 6_200_000, false);
    rig.episode_starts();
    rig.frames(6_200_000, 8_000_000, true);
    assert_eq!(rig.episode_starts(), vec![6_200_000], "episode B");
    rig.promote_last_rejection();
    rig.actor.sync_snapshot();
    let shot = rig.actor.snapshot.shots.last().expect("promoted shot");
    assert_eq!((shot.t_us, shot.episode_start_us), (3_500_000, 0));
    assert_eq!(shot.episode_id, Some(0));
    assert_eq!(rig.actor.snapshot.episodes[0].shot_ids, vec![0, shot.id]);
    assert_eq!(rig.actor.snapshot.current_episode_id, Some(1));
}

/// History replays the held run of a promoted shot from `aim.v1`
/// (`GET /api/v1/history/sessions/{id}/shots/{n}`).
#[tokio::test]
async fn fr_trk_002_promoted_held_run_replays_in_history() {
    let mut rig = promoted_held_run();
    rig.actor.sync_snapshot();
    let path = std::env::temp_dir().join(format!("oosst-held-run-{}.db", uuid::Uuid::now_v7()));
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let snapshot = rig.actor.snapshot.clone();
    let id = snapshot.session_id.clone().expect("id");
    let number = snapshot.shots.last().expect("promoted shot").number;
    writer
        .save(snapshot, std::mem::take(&mut rig.actor.recorded_points))
        .await
        .expect("saved");
    let replay = store.shot(&id, number).expect("shot").expect("exists");
    let times: Vec<i64> = replay["points"]
        .as_array()
        .expect("points")
        .iter()
        .map(|point| point["t_us"].as_i64().expect("t_us"))
        .collect();
    assert_eq!(times.first(), Some(&10_000_000));
    assert_eq!(times.last(), Some(&13_990_000));
    assert_eq!(times.len(), 400);
    drop(writer);
    drop(store);
    let _ = std::fs::remove_file(&path);
}

/// Scenario "Another length of the window": with `trace.post_shot_ms` =
/// 3000, the live trace, the end of the follow-through and the History
/// replay use 3 s.
#[tokio::test]
async fn fr_trk_004_post_shot_setting_sets_the_length_of_the_trace() {
    let mut settings = Settings::default();
    settings.trace.post_shot_ms = 3000;
    let mut rig = Rig::with_settings(settings.clone());
    rig.actor.recording = true;
    rig.frames(0, 3_000_000, true);
    rig.shot(3_000_000).expect("shot");
    rig.frames(3_000_000, 5_000_000, true);
    assert!(!rig.actor.snapshot.shots[0].followthrough_complete);
    rig.frames(5_000_000, 7_000_000, true);
    assert!(rig.actor.snapshot.shots[0].followthrough_complete);
    let last = rig.actor.trace_gate.latest_point().expect("trace");
    assert_eq!(last.t_us, 6_000_000);
    rig.actor.sync_snapshot();
    let path = std::env::temp_dir().join(format!("oosst-post-shot-{}.db", uuid::Uuid::now_v7()));
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let snapshot = rig.actor.snapshot.clone();
    let id = snapshot.session_id.clone().expect("id");
    let request = history::SaveRequest {
        points: std::mem::take(&mut rig.actor.recorded_points),
        settings: Arc::new(settings),
        ..history::SaveRequest::new(snapshot)
    };
    writer.commit(request).await.expect("saved");
    let replay = store.shot(&id, 1).expect("shot").expect("exists");
    let points = replay["points"].as_array().expect("points");
    assert_eq!(points.last().expect("point")["t_us"], 6_000_000);
    drop(writer);
    drop(store);
    let _ = std::fs::remove_file(&path);
}
