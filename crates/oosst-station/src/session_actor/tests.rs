//! Actor tests carried over from the pre-engine station (FR-DATA-002,
//! FR-SHOT-001/004, FR-LIVE-001/002, FR-SIM-001, FR-CAL-011, FR-SES-001),
//! now running through the core session engine.

use super::view::{ShotView, SoundSource};
use super::*;
use crate::session_api::default_target;
use oosst_core::score_shot;
use oosst_core::session::{ShotKind, ShotStatus};
use std::sync::Arc;

pub(super) fn spec(title: &str, target_id: &str, input_mode: &str) -> NewSessionSpec {
    NewSessionSpec {
        title: title.into(),
        target_id: target_id.into(),
        input_mode: input_mode.into(),
        ..NewSessionSpec::default()
    }
}

pub(super) fn with_preset(mut spec: NewSessionSpec, preset: &str) -> NewSessionSpec {
    spec.preset_id = Some(preset.into());
    spec
}

pub(super) async fn send_action(
    commands: &mpsc::Sender<Command>,
    name: &str,
) -> Result<(), String> {
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::Action {
            name: name.into(),
            args: Value::Null,
            reply,
        })
        .await
        .expect("action");
    result.await.expect("reply").map_err(|error| error.message)
}

pub(super) fn act(actor: &mut Actor, name: &str) -> Result<(), String> {
    actor
        .action(name, &Value::Null)
        .map_err(|error| error.message)
}

/// No zero correction.
pub(super) const ZERO: oosst_core::AimPosition = oosst_core::AimPosition {
    x_mm: 0.0,
    y_mm: 0.0,
};

pub(super) fn camera_aim(x_mm: f64, y_mm: f64) -> Result<shots::DecisionAim, String> {
    Ok(shots::DecisionAim {
        x_mm,
        y_mm,
        pos_approx: false,
        interp: None,
        zero: None,
    })
}

#[tokio::test]
async fn fr_data_002_published_shots_are_already_committed_with_trace() {
    let path =
        std::env::temp_dir().join(format!("oosst-actor-history-{}.db", uuid::Uuid::now_v7()));
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (commands, receiver) = mpsc::channel(16);
    let (events, mut subscriber) = broadcast::channel(4096);
    let actor = tokio::spawn(run_actor_with_history(receiver, events, Some(writer)));
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::NewSession {
            spec: spec("Committed shot", &default_target(), "simulator"),
            reply,
        })
        .await
        .expect("new session");
    result.await.expect("reply").expect("created");
    send_action(&commands, "sim.shot").await.expect("accepted");
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::Snapshot(reply))
        .await
        .expect("snapshot");
    let snapshot = result.await.expect("snapshot reply");
    let shot_event = time::timeout(Duration::from_secs(1), async {
        loop {
            let event = subscriber.recv().await.expect("event");
            if event.kind == "shot.created" {
                break event;
            }
        }
    })
    .await
    .expect("shot published");
    let recorded = store
        .shot(snapshot.session_id.as_deref().expect("ID"), 1)
        .expect("read")
        .expect("committed before publish");
    assert_eq!(
        recorded["shot"]["score_tenths"],
        shot_event.data["score_tenths"]
    );
    assert!(!recorded["points"].as_array().expect("trace").is_empty());
    send_action(&commands, "session.end").await.expect("ended");
    // Shutdown closes the writer connection before the actor stops. Windows
    // cannot remove a database file that a connection still holds.
    let (reply, closed) = oneshot::channel();
    commands
        .send(Command::Shutdown(reply))
        .await
        .expect("shutdown");
    closed.await.expect("shutdown reply").expect("closed");
    actor.await.expect("actor stops");
    drop(store);
    std::fs::remove_file(path).expect("cleanup");
}

/// Runs `job` through the actor after an ended session with one shot,
/// waits past one periodic save, and returns the stored session count.
async fn sessions_after_library_job(job: impl FnOnce(std::path::PathBuf) -> LibraryJob) -> usize {
    let path =
        std::env::temp_dir().join(format!("oosst-actor-library-{}.db", uuid::Uuid::now_v7()));
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (commands, receiver) = mpsc::channel(16);
    let (events, _subscriber) = broadcast::channel(4096);
    let actor = tokio::spawn(run_actor_with_history(receiver, events, Some(writer)));
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::NewSession {
            spec: spec("Library job", &default_target(), "simulator"),
            reply,
        })
        .await
        .expect("new session");
    result.await.expect("reply").expect("created");
    send_action(&commands, "sim.shot").await.expect("accepted");
    send_action(&commands, "session.end").await.expect("ended");
    assert_eq!(
        store
            .sessions()
            .expect("list")
            .as_array()
            .map_or(0, Vec::len),
        1
    );
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::LibraryJob {
            job: job(path.clone()),
            reply,
        })
        .await
        .expect("library job");
    result
        .await
        .expect("reply")
        .expect("the actor has a writer")
        .expect("job done");
    // The periodic save runs every `storage.stream_flush_ms` (1000 ms).
    time::sleep(Duration::from_millis(1300)).await;
    let count = store
        .sessions()
        .expect("list")
        .as_array()
        .map_or(0, Vec::len);
    let (reply, closed) = oneshot::channel();
    commands
        .send(Command::Shutdown(reply))
        .await
        .expect("shutdown");
    closed.await.expect("shutdown reply").expect("closed");
    actor.await.expect("actor stops");
    drop(store);
    let folder = path.parent().map(std::path::Path::to_path_buf);
    let _ = std::fs::remove_file(&path);
    if let Some(folder) = folder {
        let _ = std::fs::remove_dir_all(folder.join("backups"));
    }
    count
}

#[tokio::test]
async fn fr_set_009_delete_all_closes_the_held_ended_session() {
    // Without the close, the next periodic save wrote the session again.
    assert_eq!(
        sessions_after_library_job(LibraryJob::DeleteSessions).await,
        0
    );
}

/// A client can start a session after the check of the route.
#[tokio::test]
async fn fr_set_009_the_actor_refuses_a_library_job_during_a_session() {
    let folder = std::env::temp_dir().join(format!("oosst-actor-open-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("folder");
    let path = folder.join("oosst.db");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (commands, receiver) = mpsc::channel(16);
    let (events, _subscriber) = broadcast::channel(4096);
    let actor = tokio::spawn(run_actor_with_history(receiver, events, Some(writer)));
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::NewSession {
            spec: spec("Open session", &default_target(), "simulator"),
            reply,
        })
        .await
        .expect("new session");
    result.await.expect("reply").expect("created");
    let run = || async {
        let (reply, result) = oneshot::channel();
        let job = LibraryJob::DeleteSessions(path.clone());
        commands
            .send(Command::LibraryJob { job, reply })
            .await
            .expect("library job");
        result
            .await
            .expect("reply")
            .expect("the actor has a writer")
    };
    assert_eq!(run().await.expect_err("refused"), SESSION_OPEN);
    let sessions = store.sessions().expect("list");
    assert_eq!(sessions.as_array().map_or(0, Vec::len), 1);

    // A discarded session closes with the job, so its undo window ends.
    send_action(&commands, "session.end").await.expect("ended");
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::Action {
            name: "session.discard".into(),
            args: json!({"confirm": true}),
            reply,
        })
        .await
        .expect("discard");
    result.await.expect("reply").expect("discarded");
    run().await.expect("job done");
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::Snapshot(reply))
        .await
        .expect("snapshot");
    assert_eq!(result.await.expect("reply").session_id, None);

    let (reply, closed) = oneshot::channel();
    commands
        .send(Command::Shutdown(reply))
        .await
        .expect("shutdown");
    closed.await.expect("shutdown reply").expect("closed");
    actor.await.expect("actor stops");
    drop(store);
    std::fs::remove_dir_all(folder).expect("cleanup");
}

#[tokio::test]
async fn fr_data_002_nfr_usa_005_storage_failure_pauses_without_publishing_uncommitted_shot() {
    let (commands, receiver) = mpsc::channel(16);
    let (events, mut subscriber) = broadcast::channel(4096);
    let actor = tokio::spawn(run_actor_with_history(
        receiver,
        events,
        Some(history::HistoryWriter::reject_shot_writes()),
    ));
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::NewSession {
            spec: spec("Failure test", &default_target(), "simulator"),
            reply,
        })
        .await
        .expect("new");
    result.await.expect("reply").expect("session");
    assert!(send_action(&commands, "sim.shot")
        .await
        .expect_err("failed write")
        .contains("History write failed"));
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::Snapshot(reply))
        .await
        .expect("snapshot");
    let snapshot = result.await.expect("reply");
    assert_eq!(snapshot.status, "paused");
    assert!(snapshot.shots.is_empty());
    while let Ok(event) = subscriber.try_recv() {
        assert_ne!(event.kind, "shot.created");
    }
    drop(commands);
    actor.await.expect("actor stops");
}

#[test]
fn fr_shot_004_trace_must_leave_and_return_before_another_shot() {
    let (events, _) = broadcast::channel(256);
    let mut actor = Actor::new(events);
    actor.trace_settings = oosst_core::trace::TraceSettings {
        outside_hold_ms: 2000,
    };
    actor
        .new_session(spec("rearm", &default_target(), "camera"))
        .expect("session");
    actor.set_manual_clock(0);
    let shoot = |actor: &mut Actor, x: f64, t: i64| {
        actor.decide_shot(t, SoundSource::Camera, camera_aim(x, 0.0), true)
    };
    shoot(&mut actor, 0.0, 0).expect("first shot");
    actor.trace_gate.advance(2_000_000);
    assert!(shoot(&mut actor, 0.0, 2_000_000).is_err());
    actor.trace_gate.push(1000.0, 0.0, 2_100_000, 2);
    assert!(shoot(&mut actor, 1000.0, 2_100_000).is_err());
    actor.trace_gate.push(0.0, 0.0, 3_600_000, 3);
    assert!(shoot(&mut actor, 0.0, 3_600_000).is_err());
    actor.trace_gate.push(1000.0, 0.0, 3_700_000, 4);
    actor.trace_gate.push(0.0, 0.0, 5_700_000, 5);
    shoot(&mut actor, 0.0, 5_700_000).expect("rearmed shot");
    assert_eq!(actor.snapshot.shots.len(), 2);
    // Every refused decision is logged with its reason (A10).
    assert_eq!(actor.snapshot.rejections.get("not_aiming"), Some(&3));
}

/// FR-SET-001 "Hold time of the trace": the actor takes the value from the
/// settings document and tells it to the clients when it changes.
#[tokio::test]
async fn fr_live_002_trace_settings_are_broadcast() {
    let (commands, receiver) = mpsc::channel(8);
    let (events, mut subscriber) = broadcast::channel(16);
    let actor = tokio::spawn(run_actor(receiver, events));
    for outside_hold_ms in [1500, 1500, 2000, 2000] {
        let mut settings = Settings::default();
        settings.trace.outside_hold_ms = outside_hold_ms;
        commands
            .send(Command::AppSettings(Arc::new(settings)))
            .await
            .expect("settings command");
    }
    drop(commands);
    actor.await.expect("actor stops");
    let mut sent = Vec::new();
    while let Ok(event) = subscriber.try_recv() {
        if event.kind == "trace_settings" {
            sent.push(event.data["outside_hold_ms"].clone());
        }
    }
    assert_eq!(sent, [1500, 2000], "the first value and each change");
}

/// FR-SET-001 "Hold time of the trace": a new value applies to the running
/// session.
#[test]
fn fr_set_001_the_hold_time_applies_to_the_running_session() {
    let (events, _) = broadcast::channel(256);
    let mut actor = Actor::new(events);
    actor
        .new_session(spec("hold", &default_target(), "camera"))
        .expect("session");
    actor.set_manual_clock(0);
    let shoot = |actor: &mut Actor, t: i64| {
        actor.decide_shot(t, SoundSource::Camera, camera_aim(0.0, 0.0), true)
    };
    shoot(&mut actor, 0).expect("first shot");
    actor.trace_gate.advance(2_000_000);
    actor.use_trace_hold(5000);
    actor.trace_gate.push(1000.0, 0.0, 2_100_000, 2);
    actor.trace_gate.push(0.0, 0.0, 5_100_000, 3);
    assert!(shoot(&mut actor, 5_100_000).is_err(), "3 s are not enough");
    actor.use_trace_hold(500);
    actor.trace_gate.push(1000.0, 0.0, 5_200_000, 4);
    actor.trace_gate.push(0.0, 0.0, 5_800_000, 5);
    shoot(&mut actor, 5_800_000).expect("0.6 s are enough");
}

#[test]
fn fr_shot_001_audio_shots_require_running_camera_session_and_valid_aim() {
    let (events, _) = broadcast::channel(256);
    let mut actor = Actor::new(events);
    let trigger = |x_mm, y_mm| {
        Ok(camera::TriggerAim {
            aim: oosst_core::AimPosition { x_mm, y_mm },
            zero: ZERO,
            pos_approx: false,
            interp: None,
        })
    };
    actor
        .new_session(with_preset(
            spec("Audio test", "issf_10m_air_pistol", "camera"),
            "issf_10m_ap_qualification",
        ))
        .expect("session");
    // A match preset waits for Start: the engine rejects (`no_session`).
    assert!(actor
        .record_audio_shot(Instant::now(), trigger(1.0, 2.0))
        .is_err());
    act(&mut actor, "session.start").expect("start");
    let started = Instant::now() - Duration::from_secs(1);
    actor.clock_origin = Some(started);
    actor.accept_audio_after = Some(started);
    actor
        .record_audio_shot(started + Duration::from_millis(500), trigger(1.0, 2.0))
        .expect("shot");
    assert_eq!(actor.snapshot.shots[0].t_us, 500_000);
    assert_eq!(actor.snapshot.shots[0].x_mm, 1.0);
    assert!(actor
        .record_audio_shot(Instant::now(), Err("not aiming".to_owned()))
        .is_err());
    act(&mut actor, "session.pause").expect("pause");
    let paused = actor
        .record_audio_shot(Instant::now(), trigger(1.0, 2.0))
        .expect_err("paused");
    assert!(paused.contains("paused"), "{paused}");
    act(&mut actor, "session.resume").expect("resume");
    assert!(actor
        .record_audio_shot(started + Duration::from_millis(500), trigger(1.0, 2.0))
        .is_err());
    assert_eq!(actor.snapshot.shots.len(), 1);
}

#[tokio::test]
async fn fr_sim_001_session_requires_explicit_start_and_scores_simulated_shot() {
    let (commands, command_rx) = mpsc::channel(16);
    let (events, _) = broadcast::channel(256);
    tokio::spawn(run_actor(command_rx, events));
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::NewSession {
            spec: with_preset(
                spec("test", &default_target(), "simulator"),
                "issf_10m_ap_qualification",
            ),
            reply,
        })
        .await
        .expect("actor accepts new session");
    assert!(result.await.expect("new session result").is_ok());
    assert!(send_action(&commands, "sim.shot").await.is_err());
    assert!(send_action(&commands, "session.start").await.is_ok());
    assert!(send_action(&commands, "sim.shot").await.is_ok());
    let (reply, result) = oneshot::channel();
    commands
        .send(Command::Snapshot(reply))
        .await
        .expect("actor accepts snapshot request");
    let snapshot = result.await.expect("snapshot response");
    assert_eq!(snapshot.shots.len(), 1);
    assert_eq!(snapshot.status, "running");
    assert!((0..=109).contains(&snapshot.shots[0].score_tenths));
    // The rejected pre-start decision is logged with the engine reason.
    assert_eq!(
        snapshot.sound_events[0].reason.as_deref(),
        Some("no_session")
    );
}

/// A running free-training simulator session on a manual session clock.
pub(super) fn simulator_actor(target_id: &str) -> (Actor, broadcast::Receiver<ServerEvent>) {
    let (events, receiver) = broadcast::channel(1 << 16);
    let mut actor = Actor::new(events);
    // Most tests count practice shots from the first shot. The default is
    // tested in `fr_ses_005_free_training_starts_with_sighters_by_default`.
    Arc::make_mut(&mut actor.settings)
        .session
        .start_with_sighters = false;
    actor
        .new_session(spec("simulated", target_id, "simulator"))
        .expect("session");
    actor.set_manual_clock(0);
    (actor, receiver)
}

/// Ticks the actor at 30 Hz up to `until_us`.
pub(super) fn run_simulator(actor: &mut Actor, until_us: i64) {
    let mut now_us = actor.clock_us;
    while now_us < until_us {
        now_us = (now_us + 33_333).min(until_us);
        actor.set_manual_clock(now_us);
        actor.tick();
        // The actor loop starts the metrics patch after each step.
        actor.run_patch_now();
    }
}

#[test]
fn fr_sim_001_manual_and_automatic_shots_match_trace_at_shot_time() {
    for target_id in ["issf_10m_air_pistol", "issf_10m_air_rifle"] {
        for automatic in [false, true] {
            let (mut actor, mut receiver) = simulator_actor(target_id);
            let planned = oosst_core::simulator_cycle(0).shot_us;
            let expected_t = if automatic {
                actor.simulator_last_us = planned - 20_000;
                actor.set_manual_clock(planned + 13_333);
                actor.simulator_step();
                planned
            } else {
                actor.set_manual_clock(planned - 300_000);
                act(&mut actor, "sim.shot").expect("manual shot");
                planned - 300_000
            };
            assert_eq!(actor.snapshot.shots.len(), 1);
            let shot = &actor.snapshot.shots[0];
            assert_eq!(shot.t_us, expected_t);
            let target = actor.target.as_ref().expect("target");
            let expected = oosst_core::simulator_aim(target, shot.t_us);
            assert_eq!((shot.x_mm, shot.y_mm), (expected.x_mm, expected.y_mm));
            let mut trace = None;
            let mut aims = Vec::new();
            while let Ok(event) = receiver.try_recv() {
                if event.kind == "aim" {
                    aims.push(event.t_us);
                    trace = Some(event);
                } else if event.kind == "shot.created" {
                    let point = trace.as_ref().expect("trace precedes shot");
                    assert_eq!(point.t_us, event.t_us);
                    assert_eq!(point.data["x_mm"], event.data["x_mm"]);
                    assert_eq!(point.data["y_mm"], event.data["y_mm"]);
                }
            }
            // Automatic: the shot-time sample, then the tick's own sample.
            let expected_aims = if automatic {
                vec![planned, planned + 13_333]
            } else {
                vec![expected_t]
            };
            assert_eq!(aims, expected_aims);
            let expected_score = score_shot(
                target,
                expected.x_mm,
                expected.y_mm,
                target.default_projectile_diameter_mm,
            )
            .expect("score");
            assert_eq!(shot.score_tenths, expected_score.score_tenths);
        }
    }
}

#[test]
fn fr_sim_001_automatic_shots_fire_in_the_hold_of_every_cycle() {
    for target_id in [
        "issf_10m_air_pistol",
        "issf_10m_air_rifle",
        "issf_50m_rifle",
    ] {
        let (mut actor, _receiver) = simulator_actor(target_id);
        let cycles = 6;
        run_simulator(&mut actor, oosst_core::simulator_cycle(cycles - 1).end_us);
        assert_eq!(actor.simulator_skipped_shots, 0, "{target_id}");
        assert_eq!(actor.snapshot.shots.len(), cycles as usize, "{target_id}");
        let target = actor.target.as_ref().expect("target");
        for (index, shot) in actor.snapshot.shots.iter().enumerate() {
            let cycle = oosst_core::simulator_cycle(index as u64);
            assert_eq!(shot.t_us, cycle.shot_us);
            assert!(cycle.hold_start_us < shot.t_us && shot.t_us < cycle.lift_start_us);
            let aim = oosst_core::simulator_aim(target, shot.t_us);
            assert_eq!((shot.x_mm, shot.y_mm), (aim.x_mm, aim.y_mm));
            assert!(shot.score_int >= 6, "{target_id}: {}", shot.score_tenths);
        }
    }
}

#[test]
fn fr_sim_001_manual_shots_do_not_advance_automatic_shot_cadence() {
    let (mut actor, _receiver) = simulator_actor("issf_10m_air_pistol");
    let first = oosst_core::simulator_cycle(0);
    run_simulator(&mut actor, first.hold_start_us + 200_000);
    act(&mut actor, "sim.shot").expect("manual shot in the hold");
    // The planned shot of the same trace is refused by the re-arm gate
    // and skipped; later cycles keep their planned times.
    run_simulator(&mut actor, oosst_core::simulator_cycle(2).end_us);
    let times: Vec<_> = actor.snapshot.shots.iter().map(|shot| shot.t_us).collect();
    assert_eq!(
        times,
        vec![
            first.hold_start_us + 200_000,
            oosst_core::simulator_cycle(1).shot_us,
            oosst_core::simulator_cycle(2).shot_us,
        ]
    );
    assert_eq!(actor.simulator_skipped_shots, 1);
    // A manual shot while the aim is parked off the canvas is refused
    // and does not disturb the cadence either.
    run_simulator(
        &mut actor,
        oosst_core::simulator_cycle(3).start_us + 100_000,
    );
    assert!(act(&mut actor, "sim.shot").is_err());
    run_simulator(&mut actor, oosst_core::simulator_cycle(3).end_us);
    assert_eq!(
        actor.snapshot.shots.last().map(|shot| shot.t_us),
        Some(oosst_core::simulator_cycle(3).shot_us)
    );
}

#[test]
fn fr_sim_001_long_rearm_skips_automatic_shots_without_errors() {
    let (events, _receiver) = broadcast::channel(1 << 16);
    let mut actor = Actor::new(events);
    actor.trace_settings = oosst_core::trace::TraceSettings {
        outside_hold_ms: 10_000,
    };
    actor
        .new_session(spec("long rearm", &default_target(), "simulator"))
        .expect("session");
    actor.set_manual_clock(0);
    run_simulator(&mut actor, oosst_core::simulator_cycle(3).end_us);
    assert_eq!(actor.snapshot.shots.len(), 1);
    assert_eq!(actor.simulator_skipped_shots, 3);
    actor.sync_snapshot();
    assert_eq!(actor.snapshot.status, "running");
}

#[test]
fn fr_live_001_camera_coordinate_is_scored_and_stored() {
    let (events, _) = broadcast::channel(256);
    let mut actor = Actor::new(events);
    actor
        .new_session(with_preset(
            spec("camera shot test", &default_target(), "camera"),
            "issf_10m_ap_qualification",
        ))
        .expect("built-in target loads");
    assert!(actor.record_camera_shot(8.0, 0.0).is_err());
    act(&mut actor, "session.start").expect("session starts");
    actor
        .record_camera_shot(8.0, 0.0)
        .expect("camera position is recorded");

    let shot = &actor.snapshot.shots[0];
    assert_eq!((shot.x_mm, shot.y_mm), (8.0, 0.0));
    assert_eq!(shot.score_int, 10);
    assert_eq!(shot.score_tenths, 100);
    // Preparation & sighting: the engine classifies it as a sighter.
    assert_eq!(shot.kind, ShotKind::Sighter);
}

pub(super) fn shot_view(number: usize, x_mm: f64, y_mm: f64) -> ShotView {
    let t0 = (number as i64 - 1) * 10_000_000;
    ShotView {
        delay_us: None,
        id: number as u32 - 1,
        episode_start_us: t0,
        t_us: t0 + 4_000_000,
        timing_approx: false,
        number,
        x_mm,
        y_mm,
        score_int: 10,
        score_tenths: 105,
        inner_ten: true,
        pos_approx: false,
        kind: ShotKind::Practice,
        status: ShotStatus::Valid,
        out_of_window: false,
        display_number: Some(number as u32),
        series_index: 1,
        number_in_series: Some(number as u32),
        series_size: None,
        phase_index: 0,
        window_index: None,
        counted_int: 10,
        counted_tenths: 105,
        target_id: default_target(),
        episode_id: None,
        sound_event_id: None,
        metrics: None,
        followthrough_complete: true,
        run: Some(0),
        source: Some("simulator".to_owned()),
        fire_mode: None,
        t_onset_us: None,
        av_offset_us: None,
        interp: None,
    }
}

#[test]
fn fr_cal_011_fr_sco_009_correction_moves_shots_in_scope_rescores_and_shifts_future_aim() {
    use oosst_core::correction::CorrectionScope;
    let (events, mut received) = broadcast::channel(256);
    let mut actor = Actor::new(events);
    actor
        .new_session(spec("correction", &default_target(), "simulator"))
        .expect("session");
    assert!(actor
        .correct_last_shot(None, 0.0, 0.0, CorrectionScope::FromShot)
        .is_err());
    actor.snapshot.shots = (1..=3)
        .map(|number| Arc::new(shot_view(number, 3.0, -1.0)))
        .collect();
    actor.recorded_points = [5_000_000, 15_000_000, 25_000_000]
        .into_iter()
        .enumerate()
        .map(|(index, t_us)| history::RecordedPoint {
            raw: None,
            episode_start_us: t_us - 5_000_000,
            point: oosst_core::trace::TracePoint {
                x_mm: 3.0,
                y_mm: -1.0,
                t_us,
                seq: index as u64 + 1,
                break_before: index == 0,
                interpolated_join: false,
            },
        })
        .collect();
    actor.trace_gate.push(3.0, -1.0, 24_000_000, 1);
    // AT-CAL-05 geometry: last shot (3, −1) → (0, 0), Δ = (−3, +1).
    let plan = actor
        .correct_last_shot(None, 0.0, 0.0, CorrectionScope::FromShot)
        .expect("corrected");
    assert_eq!((plan.dx_mm, plan.dy_mm), (-3.0, 1.0));
    let shots = &actor.snapshot.shots;
    assert_eq!((shots[2].x_mm, shots[2].y_mm), (0.0, 0.0));
    assert_eq!(shots[2].score_tenths, 109);
    assert_eq!((shots[1].x_mm, shots[1].score_tenths), (3.0, 105));
    let moved: Vec<_> = actor
        .recorded_points
        .iter()
        .map(|recorded| recorded.point.x_mm)
        .collect();
    assert_eq!(moved, [3.0, 3.0, 0.0]);
    assert_eq!(actor.trace_gate.points()[0].x_mm, 0.0);
    assert_eq!(actor.pending_shifts.len(), 1);
    assert_eq!(actor.snapshot.corrections[0].first_shot, 3);
    // The new zero applies to every later simulated aim.
    assert_eq!(
        (actor.snapshot.zero_x_mm, actor.snapshot.zero_y_mm),
        (-3.0, 1.0)
    );
    let motion = oosst_core::simulator_aim(actor.target.as_ref().expect("target"), 30_000_000);
    let aim = actor.publish_simulator_aim_at(30_000_000).expect("aim");
    assert_eq!((aim.x_mm, aim.y_mm), (motion.x_mm - 3.0, motion.y_mm + 1.0));
    let mut kinds = Vec::new();
    while let Ok(event) = received.try_recv() {
        kinds.push(event.kind);
    }
    assert!(kinds.contains(&"correction"));
    // Whole session: every shot moves by the new Δ.
    let plan = actor
        .correct_last_shot(None, 1.0, 0.0, CorrectionScope::Session)
        .expect("session correction");
    assert_eq!(plan.from_us, None);
    let xs: Vec<_> = actor.snapshot.shots.iter().map(|shot| shot.x_mm).collect();
    assert_eq!(xs, [4.0, 4.0, 1.0]);
    assert_eq!(actor.snapshot.zero_x_mm, -2.0);
    assert_eq!(actor.snapshot.corrections.len(), 2);
    assert!(actor
        .correct_last_shot(None, f64::NAN, 0.0, CorrectionScope::Session)
        .is_err());
}

/// FR-CAL-011: a correction is for the shot that the user sees. An excluded
/// shot is not the last shot, and a new shot makes the request old.
#[test]
fn fr_cal_011_a_correction_of_another_last_shot_is_refused() {
    let (events, _received) = broadcast::channel(256);
    let mut actor = Actor::new(events);
    actor
        .new_session(spec("last shot", &default_target(), "simulator"))
        .expect("session");
    actor.snapshot.shots = (1..=3)
        .map(|number| {
            let mut shot = shot_view(number, 3.0, -1.0);
            if number == 3 {
                shot.status = ShotStatus::Excluded;
            }
            Arc::new(shot)
        })
        .collect();
    assert!(actor.expect_last_shot(Some(3)).is_err(), "excluded");
    assert!(actor.expect_last_shot(Some(2)).is_ok());
    assert!(actor.expect_last_shot(None).is_ok(), "no check asked");
    actor.snapshot.shots.push(Arc::new(shot_view(4, 0.0, 0.0)));
    assert!(actor.expect_last_shot(Some(2)).is_err(), "a new shot came");
    assert!(actor.expect_last_shot(Some(4)).is_ok());
}

/// FR-CAL-014, FR-SES-007: the series scope follows the session actor's
/// series. Shot 3 of series 1 is deleted, so series 1 ends at record 11 and
/// series 2 starts at record 12 (docs/12 §4).
#[test]
fn fr_cal_014_live_series_scope_follows_the_series_after_a_delete() {
    use oosst_core::correction::CorrectionScope;
    let (events, _received) = broadcast::channel(256);
    let mut actor = Actor::new(events);
    actor
        .new_session(spec("series", &default_target(), "simulator"))
        .expect("session");
    actor.snapshot.shots = (1..=13)
        .map(|number| {
            let mut shot = shot_view(number, 3.0, -1.0);
            shot.series_index = if number <= 11 { 1 } else { 2 };
            if number == 3 {
                shot.status = ShotStatus::Deleted;
                shot.display_number = None;
            }
            Arc::new(shot)
        })
        .collect();
    let plan = actor
        .correct_last_shot(None, 0.0, 0.0, CorrectionScope::Series)
        .expect("corrected");
    assert_eq!(plan.first_shot, 12);
    assert_eq!(plan.from_us, Some(110_000_000));
    let xs: Vec<_> = actor.snapshot.shots.iter().map(|shot| shot.x_mm).collect();
    assert_eq!(xs[..11], [3.0; 11]);
    assert_eq!(xs[11..], [0.0, 0.0]);
}

/// FR-CAL-014: the series scope of a zero change is the series that the
/// engine gives the next shot (docs/10 §6.7).
#[test]
fn fr_cal_014_live_zero_change_series_is_the_series_of_the_next_shot() {
    use oosst_core::correction::CorrectionScope;
    use oosst_core::AimPosition;
    let (mut actor, _receiver) = simulator_actor(&default_target());
    actor.set_manual_clock(oosst_core::simulator_cycle(0).shot_us);
    act(&mut actor, "sim.shot").expect("shot");
    let shot = actor.snapshot.shots[0].clone();
    let zero_old = AimPosition {
        x_mm: actor.snapshot.zero_x_mm,
        y_mm: actor.snapshot.zero_y_mm,
    };
    let zero_new = AimPosition {
        x_mm: zero_old.x_mm + 0.5,
        y_mm: zero_old.y_mm,
    };
    let plan = actor
        .change_zero(zero_old, zero_new, CorrectionScope::Series)
        .expect("plan");
    assert_eq!(plan.first_shot, shot.number);
    assert_eq!(plan.from_us, Some(shot.episode_start_us));
    assert_eq!(actor.snapshot.shots[0].x_mm, shot.x_mm + 0.5);
}

#[test]
fn fr_cal_012_zero_change_uses_the_correction_path_and_scope() {
    use oosst_core::correction::{zero_after_change, CorrectionScope, NudgeArrow, ZeroChange};
    use oosst_core::AimPosition;
    let (events, mut received) = broadcast::channel(256);
    let mut actor = Actor::new(events);
    actor
        .new_session(spec("nudge", &default_target(), "simulator"))
        .expect("session");
    actor.snapshot.shots = vec![Arc::new(shot_view(1, 3.0, -1.0))];
    let zero_old = AimPosition {
        x_mm: actor.snapshot.zero_x_mm,
        y_mm: actor.snapshot.zero_y_mm,
    };
    let nudge = ZeroChange::Nudge {
        direction: NudgeArrow::Up,
        step_mm: 0.5,
    };
    let zero_new = zero_after_change(zero_old, nudge).expect("nudge");
    let plan = actor
        .change_zero(zero_old, zero_new, CorrectionScope::FromNow)
        .expect("plan");
    assert_eq!((plan.dx_mm, plan.dy_mm), (0.0, 0.5));
    assert_eq!(plan.scope, CorrectionScope::FromNow);
    assert_eq!(actor.snapshot.zero_y_mm, zero_old.y_mm + 0.5);
    // From now: the recorded shot keeps its place.
    assert_eq!(actor.snapshot.shots[0].y_mm, -1.0);
    assert_eq!(actor.snapshot.corrections.len(), 1);
    let mut kinds = Vec::new();
    while let Ok(event) = received.try_recv() {
        kinds.push(event.kind);
    }
    assert!(kinds.contains(&"correction"));
    // Later simulated aims use the new zero.
    let motion = oosst_core::simulator_aim(actor.target.as_ref().expect("target"), 30_000_000);
    let aim = actor.publish_simulator_aim_at(30_000_000).expect("aim");
    assert_eq!(aim.y_mm, motion.y_mm + zero_new.y_mm);
    // Whole session: the shot moves by Δ and is re-scored.
    let session_zero = AimPosition {
        x_mm: zero_new.x_mm - 3.0,
        y_mm: zero_new.y_mm + 1.0,
    };
    actor
        .change_zero(zero_new, session_zero, CorrectionScope::Session)
        .expect("session");
    let shot = &actor.snapshot.shots[0];
    assert_eq!((shot.x_mm, shot.y_mm), (0.0, 0.0));
    assert_eq!(shot.score_tenths, 109);
    assert_eq!(actor.snapshot.corrections.len(), 2);
}

#[test]
fn fr_ses_001_camera_session_does_not_inject_simulated_aim_or_shots() {
    let (events, _) = broadcast::channel(256);
    let mut actor = Actor::new(events);
    actor
        .new_session(spec("camera mode test", &default_target(), "camera"))
        .expect("camera session created");
    actor.tick();
    assert!(act(&mut actor, "sim.shot").is_err());
    assert!(actor.snapshot.shots.is_empty());
    assert_eq!(actor.snapshot.input_mode, "camera");
}
