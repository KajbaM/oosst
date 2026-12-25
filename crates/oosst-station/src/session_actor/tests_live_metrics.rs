//! Live metrics from the stored session (FR-MET-002, OpenSpec change
//! `live-metrics-consistency`): after a placement correction, a promotion
//! or a shot edit, the live metric values equal a recompute of the stored
//! session.

use super::tests_flush::{camera_actor, library, run_metrics_jobs, settle, shot_cycle};
use super::*;
use oosst_core::correction::CorrectionScope;

/// A recording camera session with `count` shots, written as the actor
/// loop writes it. Returns the shot time of the last shot.
struct Session {
    path: std::path::PathBuf,
    store: std::sync::Arc<history::HistoryStore>,
    writer: history::HistoryWriter,
    actor: Actor,
    origin: Instant,
    saved: Saved,
    t_us: i64,
}

impl Session {
    async fn new(name: &str, count: u32) -> Self {
        let path = library(name);
        let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
        let (actor, origin) = camera_actor();
        let mut session = Self {
            path,
            store,
            writer,
            actor,
            origin,
            saved: Saved::default(),
            t_us: 0,
        };
        for number in 1..=count {
            session.shot(number).await;
        }
        session
    }

    async fn shot(&mut self, number: u32) {
        let aim = (f64::from(number % 3) - 1.0, f64::from(number % 2));
        self.t_us = shot_cycle(
            &mut self.actor,
            self.origin,
            &self.writer,
            &mut self.saved,
            self.t_us,
            aim,
        )
        .await;
    }

    /// The follow-through of the last shot, a full write, then the metrics
    /// jobs.
    async fn settle(&mut self) {
        let from = self.t_us;
        settle(
            &mut self.actor,
            self.origin,
            &self.writer,
            &mut self.saved,
            from,
            from + 3_000_000,
        )
        .await;
        self.t_us = from + 3_000_000;
        run_metrics_jobs(&mut self.actor, &self.writer, &mut self.saved).await;
    }

    /// Asserts that the live metric values of each shot equal a recompute
    /// of the stored session. Returns the number of compared values.
    fn assert_live_equals_stored(&self) -> usize {
        let id = self.actor.snapshot.session_id.clone().expect("session id");
        let control_ms = self.actor.metric_params().control_ms;
        let read = self
            .store
            .session_metrics(&id, control_ms)
            .expect("read")
            .expect("stored session");
        let rows = read["rows"].as_array().expect("rows");
        assert_eq!(rows.len(), self.actor.snapshot.shots.len());
        let mut compared = 0;
        for (shot, row) in self.actor.snapshot.shots.iter().zip(rows) {
            assert_eq!(row["number"], json!(shot.number));
            let live = shot.metrics.as_ref().expect("live metrics");
            for (key, value) in row["metrics"].as_object().expect("metrics") {
                if value.is_number() || live.get(key).is_some_and(Value::is_number) {
                    assert_eq!(
                        live.get(key),
                        Some(value),
                        "shot {} metric {key}",
                        shot.number
                    );
                    compared += 1;
                }
            }
        }
        compared
    }

    fn cleanup(self) {
        let Self {
            path,
            store,
            writer,
            ..
        } = self;
        drop((writer, store));
        let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
    }
}

/// The kinds of the events in `events`.
fn kinds(events: &mut broadcast::Receiver<ServerEvent>) -> Vec<&'static str> {
    let mut kinds = Vec::new();
    while let Ok(event) = events.try_recv() {
        kinds.push(event.kind);
    }
    kinds
}

#[tokio::test]
async fn fr_met_002_fr_cal_014_live_metrics_after_a_correction() {
    let mut session = Session::new("live-correction", 6).await;
    let mut events = session.actor.events.subscribe();
    session
        .actor
        .correct_last_shot(None, 0.5, -0.5, CorrectionScope::Session)
        .expect("correction");
    let before = session.actor.snapshot.shots[0].metrics.clone();
    session.settle().await;
    assert_ne!(
        session.actor.snapshot.shots[0].metrics, before,
        "new values"
    );
    assert!(session.assert_live_equals_stored() > 6 * 5);
    assert!(kinds(&mut events).contains(&"shot.metrics_patch"));
    assert!(session.actor.metrics_stale.is_empty());
    session.cleanup();
}

/// FR-MET-002 "Settings change in a running session": the session keeps the
/// metric settings of its creation, so each shot has the same windows, live
/// and in a recompute.
#[tokio::test]
async fn fr_met_002_a_settings_change_applies_to_the_next_session() {
    let mut session = Session::new("live-settings-change", 3).await;
    let before = session.actor.snapshot.metric_settings.clone();
    let mut settings = (*session.actor.settings).clone();
    settings.metrics.control_time_ms = 3000;
    settings.metrics.s2_window_ms = 500;
    settings.metrics.da_mode = oosst_core::settings::DaMode::AapToShot;
    settings.trace.trace_gap_ms = 900;
    session.actor.settings = Arc::new(settings.clone());
    for number in 4..=6 {
        session.shot(number).await;
    }
    session.settle().await;
    assert_eq!(session.actor.snapshot.metric_settings, before);
    for shot in &session.actor.snapshot.shots {
        let metrics = shot.metrics.as_ref().expect("metrics");
        assert_eq!(metrics["control_ms"], 1000, "shot {}", shot.number);
    }
    assert!(session.assert_live_equals_stored() > 6 * 5);
    // The next session has the new values.
    let expected = oosst_core::metrics::MetricSettings::from_settings(&settings);
    session
        .actor
        .action("session.end", &json!({}))
        .expect("end");
    session
        .actor
        .new_session(super::tests::spec(
            "next",
            &crate::session_api::default_target(),
            "camera",
        ))
        .expect("next session");
    assert_eq!(session.actor.snapshot.metric_settings, Some(expected));
    session.cleanup();
}

/// FR-MET-001 "Long aiming time": the aim stays on the target for 12 s
/// before the shot. The live aiming time counts the whole stay, at the
/// decision and after the follow-through, as a read of the stored session.
#[tokio::test]
async fn fr_met_001_the_live_aiming_time_counts_the_whole_stay() {
    let mut session = Session::new("live-long-aim", 0).await;
    let shot_us = 12_000_000;
    super::tests_flush::feed(&mut session.actor, session.origin, 0, shot_us);
    session
        .actor
        .decide_shot(
            shot_us,
            view::SoundSource::Camera,
            super::tests::camera_aim(0.0, 0.0),
            true,
        )
        .expect("shot");
    let aiming_time = |actor: &Actor| {
        actor.snapshot.shots[0].metrics.as_ref().expect("metrics")["aiming_time_s"]
            .as_f64()
            .expect("aiming time")
    };
    let created = aiming_time(&session.actor);
    session.t_us = shot_us;
    session.settle().await;
    let completed = aiming_time(&session.actor);
    assert!((created - 12.0).abs() < 0.1, "at the decision: {created} s");
    assert!((completed - 12.0).abs() < 0.1, "complete: {completed} s");
    assert!(session.assert_live_equals_stored() > 5);
    session.cleanup();
}

#[tokio::test]
async fn fr_met_002_live_metrics_of_a_promoted_shot() {
    let mut session = Session::new("live-promotion", 6).await;
    // A rejected decision 2 s before the last shot (docs/09 §5.3).
    let late_us = session.t_us - 2_000_000;
    assert!(session
        .actor
        .decide_shot(
            late_us,
            view::SoundSource::Camera,
            super::tests::camera_aim(1.0, 1.0),
            false,
        )
        .is_err());
    let rejected = session
        .actor
        .snapshot
        .sound_events
        .iter()
        .rev()
        .find(|event| !event.accepted)
        .expect("rejected decision")
        .id;
    session
        .actor
        .action("shot.promote", &json!({"sound_event_id": rejected}))
        .expect("promote");
    session.settle().await;
    let promoted = session
        .actor
        .snapshot
        .shots
        .iter()
        .find(|shot| shot.t_us == late_us)
        .expect("promoted shot");
    assert!(promoted.metrics.as_ref().expect("metrics")["aap_dev_mm"].is_number());
    session.assert_live_equals_stored();
    session.cleanup();
}

/// FR-CAL-014, FR-PAR-014 "Edit after a History job": the actor holds an
/// ended session. A History correction moves its rejected sound, and a shot
/// delay changes. A later promotion uses the moved aim, and the delay stays.
#[tokio::test]
async fn fr_cal_014_fr_par_014_an_edit_after_a_history_job_uses_its_values() {
    let mut session = Session::new("held-session", 3).await;
    let late_us = session.t_us - 2_000_000;
    let aim = super::tests::camera_aim(1.0, 1.0);
    session
        .actor
        .decide_shot(late_us, view::SoundSource::Camera, aim, false)
        .expect_err("a late decision");
    session.settle().await;
    session
        .actor
        .action("session.end", &json!({}))
        .expect("end");
    let events = session.actor.events.clone();
    let writer = session.writer.clone();
    let mut outbox = Outbox::new(
        &session.actor,
        Some(writer.clone()),
        events.subscribe(),
        broadcast::channel(4096).0,
    );
    let id = session.actor.snapshot.session_id.clone().expect("id");
    let last = session.actor.snapshot.shots.last().expect("shot").clone();
    let correction = history::correction::ShotCorrection {
        shot_number: last.number,
        x_mm: last.x_mm + 0.5,
        y_mm: last.y_mm - 0.25,
        scope: CorrectionScope::Session,
    };
    for job in [
        StoredJob::Correct(correction),
        StoredJob::ShotDelay {
            delay_us: 4_000,
            fire_kind: None,
        },
    ] {
        run_stored_job(&mut session.actor, &writer, &mut outbox, id.clone(), job)
            .await
            .expect("job");
    }
    let mut sound = session.actor.snapshot.sound_events.iter();
    let rejected = sound.rfind(|event| !event.accepted);
    let rejected = rejected.expect("rejected sound").id;
    session
        .actor
        .action("shot.promote", &json!({"sound_event_id": rejected}))
        .expect("promote");
    outbox.commit(&mut session.actor).await.expect("commit");
    let stored = writer.stored_snapshot(id).await.expect("read").expect("id");
    let shot = stored.shots.iter().find(|shot| shot.t_us == late_us);
    let shot = shot.expect("promoted shot");
    assert!((shot.x_mm - 1.5).abs() < 1e-9 && (shot.y_mm - 0.75).abs() < 1e-9);
    assert_eq!(stored.shot_delays_us.expect("delays").live, 4_000);
    drop(outbox);
    session.cleanup();
}

#[tokio::test]
async fn fr_met_002_live_interval_after_a_shot_edit() {
    let mut session = Session::new("live-edit", 6).await;
    // Shot 5 is deleted after shot 6 (Q-MET-5).
    let id = session.actor.snapshot.shots[4].id;
    session
        .actor
        .action("shot.delete", &json!({"shot_id": id}))
        .expect("delete");
    session.settle().await;
    let shots = &session.actor.snapshot.shots;
    let expected = (shots[5].t_us - shots[3].t_us) as f64 / 1_000_000.0;
    assert_eq!(
        shots[5].metrics.as_ref().expect("metrics")["interval_s"],
        json!(expected)
    );
    session.assert_live_equals_stored();
    session.cleanup();
}

/// FR-MET-002 "Live metrics after a shot edit": the interval of a restored
/// shot starts at the shot that counts before it now, and a shot that
/// becomes a calibration shot does not count any more (Q-MET-5).
#[tokio::test]
async fn fr_met_002_live_interval_after_a_restore_and_a_new_kind() {
    let mut session = Session::new("live-restore", 6).await;
    let ids: Vec<u32> = session.actor.snapshot.shots.iter().map(|s| s.id).collect();
    for (action, index) in [
        ("shot.delete", 4),
        ("shot.delete", 3),
        ("shot.restore", 4),
        ("shot.set_kind", 1),
    ] {
        let args = json!({"shot_id": ids[index], "kind": "calibration"});
        session.actor.action(action, &args).expect(action);
        session.settle().await;
    }
    let shots = &session.actor.snapshot.shots;
    for (shot, previous) in [(4, 2), (2, 0)] {
        let expected = (shots[shot].t_us - shots[previous].t_us) as f64 / 1_000_000.0;
        assert_eq!(
            shots[shot].metrics.as_ref().expect("metrics")["interval_s"],
            json!(expected),
            "shot {}",
            shot + 1
        );
    }
    session.cleanup();
}

#[tokio::test]
async fn fr_met_002_metrics_result_of_an_old_revision_is_not_applied() {
    let mut session = Session::new("live-revision", 4).await;
    session
        .actor
        .correct_last_shot(None, 0.5, -0.5, CorrectionScope::Session)
        .expect("correction");
    commit_history(
        &mut session.actor,
        Some(&session.writer),
        &mut session.saved,
    )
    .await
    .expect("full write");
    let mut job = session
        .actor
        .start_metrics_job(&session.writer)
        .expect("metrics job");
    let answer = (&mut job.answer).await.expect("answer");
    // The shot list changes before the answer arrives.
    let id = session.actor.snapshot.shots[1].id;
    session
        .actor
        .action("shot.exclude", &json!({"shot_id": id}))
        .expect("exclude");
    let before = session.actor.snapshot.shots[0].metrics.clone();
    session.actor.finish_metrics_job(job, answer);
    assert_eq!(
        session.actor.snapshot.shots[0].metrics, before,
        "not applied"
    );
    assert!(!session.actor.metrics_stale.is_empty(), "marked again");
    session.settle().await;
    session.assert_live_equals_stored();
    session.cleanup();
}
