//! The write outbox of the actor (NFR-LAT-001, NFR-REL-001, FR-DATA-002,
//! OpenSpec change `history-write-outbox`). A gated History writer holds
//! each save until the test lets it go on or fail.

use super::tests::spec;
use super::tests_flush::{camera_actor, feed, library};
use super::tests_runtime::camera_shot;
use super::*;
use crate::session_api::default_target;

/// A store, a gated writer on it, the gate and the path of the library.
fn gated_store(
    name: &str,
) -> (
    Arc<history::HistoryStore>,
    history::HistoryWriter,
    history::SaveGate,
    std::path::PathBuf,
) {
    let path = library(name);
    let (store, inner) = history::HistoryStore::open(path.clone()).expect("library");
    let (writer, gate) = history::HistoryWriter::gated(&inner);
    (store, writer, gate, path)
}

/// NFR-REL-001: a commit does not end before the writer stored the
/// session, and a failed save gives its error.
#[tokio::test]
async fn nfr_rel_001_commit_waits_for_the_writer() {
    let (_store, writer, mut gate, _) = gated_store("outbox-gate");
    let (mut actor, origin) = camera_actor();
    let mut saved = Saved::default();
    feed(&mut actor, origin, 0, 400_000);
    {
        let commit = commit_history(&mut actor, Some(&writer), &mut saved);
        tokio::pin!(commit);
        assert!(
            time::timeout(Duration::from_millis(50), &mut commit)
                .await
                .is_err(),
            "the commit waits for the gate"
        );
        assert!(!gate.arrived().await, "a full write");
        gate.release();
        commit.await.expect("commit");
    }
    assert_eq!(saved.snapshot.session_id, actor.snapshot.session_id);
    feed(&mut actor, origin, 400_000, 800_000);
    gate.fail();
    let error = commit_history(&mut actor, Some(&writer), &mut saved)
        .await
        .expect_err("failed save");
    assert!(error.starts_with("History write failed"), "{error}");
    assert_eq!(actor.input_view().status, "paused");
}

/// NFR-REL-001: the rollback state is the state at the start of the write,
/// also when the actor changes during the write. After a failed write, its
/// samples come before the later samples.
#[tokio::test]
async fn nfr_rel_001_write_stores_the_state_of_its_start() {
    let (_store, writer, mut gate, _) = gated_store("outbox-start");
    let (mut actor, origin) = camera_actor();
    let mut saved = Saved::default();
    feed(&mut actor, origin, 0, 2_000_000);
    let mut write = outbox::start_full(&mut actor, &writer);
    assert!(!gate.arrived().await, "a full write");
    assert!(!actor.dirty && actor.recorded_points.is_empty());
    camera_shot(&mut actor, 2_000_000, 1.0).expect("shot");
    assert!(actor.dirty, "the shot belongs to the next write");
    gate.release();
    let result = write.answer().await;
    write.end(&mut actor, &mut saved, result).expect("write");
    assert!(actor.dirty, "the shot is not stored yet");
    assert!(saved.snapshot.shots.is_empty());
    assert_eq!(actor.snapshot.shots.len(), 1);

    feed(&mut actor, origin, 2_000_000, 2_200_000);
    let mut write = outbox::start_full(&mut actor, &writer);
    feed(&mut actor, origin, 2_200_000, 2_400_000);
    gate.fail();
    let result = write.answer().await;
    write
        .end(&mut actor, &mut saved, result)
        .expect_err("failed write");
    assert!(actor.snapshot.shots.is_empty(), "the shot is rolled back");
    let times: Vec<i64> = actor
        .recorded_points
        .iter()
        .map(|recorded| recorded.point.t_us)
        .collect();
    assert!(times.windows(2).all(|pair| pair[0] < pair[1]), "{times:?}");
    assert_eq!(times.first(), Some(&2_004_000));
    assert_eq!(times.last(), Some(&2_400_000));
    assert_eq!(times.len(), 100);
}

/// NFR-REL-001, FR-CAL-014 "Correction that is not stored": the write of a
/// zero change with the scope "session" fails. The samples in memory go back,
/// and the next write does not move the stored samples.
#[tokio::test]
async fn nfr_rel_001_fr_cal_014_a_failed_correction_moves_no_sample() {
    use oosst_core::{correction::CorrectionScope, AimPosition};
    let at = |x_mm| AimPosition { x_mm, y_mm: 0.0 };
    let (_store, writer, mut gate, path) = gated_store("outbox-correction");
    let (mut actor, origin) = camera_actor();
    let mut saved = Saved::default();
    feed(&mut actor, origin, 0, 400_000);
    gate.release();
    commit_history(&mut actor, Some(&writer), &mut saved)
        .await
        .expect("first write");
    assert!(!gate.arrived().await, "a full write");
    feed(&mut actor, origin, 400_000, 800_000);
    actor
        .change_zero(at(0.0), at(0.5), CorrectionScope::Session)
        .expect("zero change");
    // The camera has the old zero until the station stored the new one.
    feed(&mut actor, origin, 800_000, 900_000);
    let xs = |actor: &Actor| -> Vec<f64> {
        let recorded = actor.recorded_points.iter().map(|r| r.point.x_mm);
        let gate = actor.trace_gate.points();
        recorded.chain(gate.iter().map(|p| p.x_mm)).collect()
    };
    assert!(xs(&actor).contains(&0.5) && xs(&actor).contains(&0.0));
    gate.fail();
    commit_history(&mut actor, Some(&writer), &mut saved)
        .await
        .expect_err("failed write");
    assert!(actor.pending_shifts.is_empty() && actor.snapshot.corrections.is_empty());
    assert!(
        xs(&actor).len() > 100,
        "the samples wait for the next write"
    );
    assert!(xs(&actor).iter().all(|x| *x == 0.0), "{:?}", xs(&actor));

    assert!(!gate.arrived().await, "a full write");
    gate.release();
    commit_history(&mut actor, Some(&writer), &mut saved)
        .await
        .expect("next write");
    let id = actor.snapshot.session_id.clone().expect("id");
    let connection = rusqlite::Connection::open(&path).expect("library");
    let stored = history::aim::read_points(&connection, &id, 0, 1_000_000)
        .expect("read")
        .expect("samples");
    assert!(stored.len() > 200, "{} samples", stored.len());
    assert!(stored.iter().all(|point| point.x_mm == 0.0));
}

/// FR-SES-002 "Recovered status": the station stops during a pause. After
/// the next start, the pause and the phase have an end.
#[tokio::test]
async fn fr_ses_002_the_open_pause_of_a_recovered_session_ends() {
    let path = library("outbox-recovered-pause");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("library");
    let (mut actor, origin) = camera_actor();
    feed(&mut actor, origin, 0, 400_000);
    actor.action("session.pause", &json!({})).expect("pause");
    commit_history(&mut actor, Some(&writer), &mut Saved::default())
        .await
        .expect("commit");
    let now_us = actor.snapshot.now_us;
    writer.close().await.expect("closed");
    drop(store);
    let (_store, writer) = history::HistoryStore::open(path.clone()).expect("reopen");
    writer.close().await.expect("closed");
    let connection = rusqlite::Connection::open(&path).expect("library");
    for table in ["pause_interval", "phase"] {
        let end: Option<i64> = connection
            .query_row(&format!("SELECT t_end_us FROM {table}"), [], |row| {
                row.get(0)
            })
            .expect("one row");
        assert_eq!(end, Some(now_us), "{table}");
    }
}

/// The actor loop with a recording camera session and a gated library.
struct Station {
    path: std::path::PathBuf,
    store: Arc<history::HistoryStore>,
    gate: history::SaveGate,
    commands: mpsc::Sender<Command>,
    events: broadcast::Receiver<ServerEvent>,
    actor: tokio::task::JoinHandle<()>,
    origin: Instant,
    /// The camera samples sent, one each 10 ms of session time.
    samples: u64,
}

type ShotReply = oneshot::Receiver<Result<(), String>>;

impl Station {
    /// A session with 500 ms of camera samples. The gate is open.
    async fn new(name: &str) -> Self {
        let (store, writer, gate, path) = gated_store(name);
        gate.set_open(true);
        let (commands, receiver) = mpsc::channel(128);
        let (sender, events) = broadcast::channel(1 << 14);
        let actor = tokio::spawn(run_actor_with_history(receiver, sender, Some(writer)));
        let (reply, result) = oneshot::channel();
        let spec = spec(name, &default_target(), "camera");
        let new = Command::NewSession { spec, reply };
        commands.send(new).await.expect("new session");
        result.await.expect("reply").expect("session");
        let (reply, origin) = oneshot::channel();
        let command = Command::ClockOrigin(reply);
        commands.send(command).await.expect("origin");
        let mut station = Self {
            path,
            store,
            gate,
            commands,
            events,
            actor,
            origin: origin.await.expect("reply").expect("running clock"),
            samples: 0,
        };
        station.feed(50).await;
        station
    }

    /// Sends `count` samples at the target centre, each at its own time.
    async fn feed(&mut self, count: u64) {
        for _ in 0..count {
            let at = self.origin + Duration::from_millis(10 * (self.samples + 1));
            time::sleep_until(at.into()).await;
            self.samples += 1;
            let sample = camera::valid_test_sample(self.samples, 48.0, 48.0, 20.0);
            let x_mm = libm::sin(self.samples as f64 / 7.0);
            self.send(Command::CameraSample(camera::CameraSample {
                at,
                vision_end: None,
                sample,
                aim: Some(oosst_core::AimPosition { x_mm, y_mm: 0.0 }),
                interpolated_join: false,
                provisional: false,
                raw_frame: None,
                unscaled: None,
            }))
            .await;
        }
    }

    async fn send(&self, command: Command) {
        self.commands.send(command).await.expect("actor");
    }

    /// An audio shot 5 ms after the last sample.
    async fn shot(&self) -> ShotReply {
        let (reply, result) = oneshot::channel();
        let aim = Ok(camera::TriggerAim {
            aim: oosst_core::AimPosition {
                x_mm: 1.0,
                y_mm: 2.0,
            },
            zero: super::tests::ZERO,
            pos_approx: false,
            interp: None,
        });
        let at = self.origin + Duration::from_millis(10 * self.samples + 5);
        let meta = None;
        self.send(Command::AudioShot {
            at,
            aim,
            meta,
            verdict: oneshot::channel().0,
            reply,
        })
        .await;
        result
    }

    async fn action(&self, name: &str) -> oneshot::Receiver<Result<(), CommandError>> {
        let (reply, result) = oneshot::channel();
        let (name, args) = (name.to_owned(), Value::Null);
        self.send(Command::Action { name, args, reply }).await;
        result
    }

    async fn snapshot(&self) -> oneshot::Receiver<Snapshot> {
        let (reply, result) = oneshot::channel();
        self.send(Command::Snapshot(reply)).await;
        result
    }

    async fn diagnostics(&self) -> diagnostics::ActorDiagnostics {
        let (reply, result) = oneshot::channel();
        self.send(Command::Diagnostics(reply)).await;
        time::timeout(Duration::from_secs(5), result)
            .await
            .expect("an answer during a write")
            .expect("diagnostics")
    }

    /// Closes the gate and feeds samples until a write is in progress.
    async fn hold_a_write(&mut self) {
        self.gate.set_open(false);
        while self
            .diagnostics()
            .await
            .history_outbox
            .in_flight_us
            .is_none()
        {
            self.feed(1).await;
        }
        self.gate.arrived().await;
        self.events();
    }

    /// The messages since the last call.
    fn events(&mut self) -> Vec<ServerEvent> {
        std::iter::from_fn(|| self.events.try_recv().ok()).collect()
    }

    /// Ends the session and returns the stored snapshot and the number of
    /// stored aim samples.
    async fn stop(mut self) -> (Snapshot, u64) {
        self.gate.set_open(true);
        let (reply, result) = oneshot::channel();
        let id = self.snapshot().await.await.expect("snapshot").session_id;
        let id = id.expect("session id");
        self.send(Command::Shutdown(reply)).await;
        let store = Arc::clone(&self.store);
        // The library is open for reads after the writer closed.
        result.await.expect("reply").expect("shutdown");
        (&mut self.actor).await.expect("actor stops");
        let connection = rusqlite::Connection::open(&self.path).expect("reader");
        let points = history::aim::read_points(&connection, &id, i64::MIN, i64::MAX)
            .expect("points")
            .expect("aim stream");
        let mut stored = store.session(&id).expect("read").expect("session");
        let snapshot = serde_json::from_value(stored["snapshot"].take()).expect("snapshot");
        (snapshot, points.len() as u64)
    }
}

fn aims(events: &[ServerEvent]) -> usize {
    events.iter().filter(|event| event.ch == "aim").count()
}

fn kinds(events: &[ServerEvent]) -> Vec<&'static str> {
    events
        .iter()
        .filter(|event| event.ch != "aim")
        .map(|event| event.kind)
        .collect()
}

/// NFR-LAT-001: a write in progress does not stop the camera samples. The
/// actor answers the input loop and the diagnostics.
#[tokio::test]
async fn nfr_lat_001_aim_goes_out_during_a_commit() {
    let mut station = Station::new("outbox-aim").await;
    station.hold_a_write().await;
    station.feed(40).await;
    let diagnostics = station.diagnostics().await;
    let events = station.events();
    assert_eq!(aims(&events), 40);
    let outbox = diagnostics.history_outbox;
    assert!(outbox.in_flight_us > Some(300_000), "{outbox:?}");
    assert_eq!((outbox.waiting_commands, outbox.limit_count), (0, 0));
    let latency = diagnostics.aim_latency_ms.expect("latency");
    assert!(latency.p95 < 100.0, "{latency:?}");
    let (reply, view) = oneshot::channel();
    station.send(Command::InputView(reply)).await;
    assert_eq!(view.await.expect("input view").status, "running");
    station.gate.release();
    let fed = station.samples;
    let (_, stored) = station.stop().await;
    assert_eq!(stored, fed);
}

/// NFR-REL-001: during a write, a shot, a pause and a snapshot give no
/// message and no answer before the commit that contains them.
#[tokio::test]
async fn nfr_rel_001_only_aim_goes_out_before_the_commit() {
    let mut station = Station::new("outbox-publish").await;
    station.hold_a_write().await;
    let mut shot = station.shot().await;
    station.feed(5).await;
    let mut pause = station.action("session.pause").await;
    let mut snapshot = station.snapshot().await;
    station.feed(5).await;
    let outbox = station.diagnostics().await.history_outbox;
    assert_eq!(outbox.waiting_commands, 2);
    assert!(outbox.held_messages > 0, "{outbox:?}");
    let events = station.events();
    assert_eq!((aims(&events), kinds(&events)), (10, Vec::new()));
    assert!(shot.try_recv().is_err());
    // The first write ends. The next write has the shot and the pause.
    station.gate.release();
    assert!(!station.gate.arrived().await, "a full write");
    time::sleep(Duration::from_millis(100)).await;
    let sent = kinds(&station.events());
    assert!(!sent.contains(&"shot.created"), "{sent:?}");
    assert!(!sent.contains(&"state"), "{sent:?}");
    assert!(shot.try_recv().is_err() && pause.try_recv().is_err());
    assert!(snapshot.try_recv().is_err());
    station.gate.set_open(true);
    station.gate.release();
    shot.await.expect("reply").expect("shot");
    pause.await.expect("reply").expect("pause");
    let snapshot = snapshot.await.expect("snapshot");
    assert_eq!((snapshot.shots.len(), &*snapshot.status), (1, "paused"));
    let kinds = kinds(&station.events());
    assert!(kinds.contains(&"shot.created") && kinds.contains(&"state"));
    let (stored, _) = station.stop().await;
    assert_eq!(stored.shots.len(), 1);
}

/// FR-DATA-002: a shot during a slow commit is stored as the same shot
/// without a slow commit.
#[tokio::test]
async fn fr_data_002_shot_during_a_slow_commit() {
    async fn run(name: &str, slow: bool) -> (Value, u64) {
        let mut station = Station::new(name).await;
        // The write starts between the samples 50 and 135.
        station.gate.set_open(!slow);
        station.feed(85).await;
        let shot = station.shot().await;
        station.feed(100).await;
        if slow {
            let outbox = station.diagnostics().await.history_outbox;
            assert!(outbox.in_flight_us > Some(1_000_000), "{outbox:?}");
            assert!(aims(&station.events()) > 180);
            station.gate.set_open(true);
            station.gate.release();
        }
        shot.await.expect("reply").expect("shot");
        station.feed(50).await;
        let (stored, samples) = station.stop().await;
        assert_eq!(stored.shots.len(), 1);
        (
            serde_json::to_value(&stored.shots[0]).expect("shot"),
            samples,
        )
    }
    let (normal, slow) = tokio::join!(run("outbox-normal", false), run("outbox-slow", true));
    assert_eq!(normal.1, slow.1, "the stored samples");
    for key in ["t_us", "x_mm", "y_mm", "score_tenths", "metrics", "number"] {
        assert_eq!(normal.0[key], slow.0[key], "{key}");
    }
    assert!(normal.0["metrics"].is_object(), "{}", normal.0);
}

/// NFR-REL-001: a failed write with a later shot. The shot fails, no
/// message of it goes out, the session pauses, and the next write stores
/// the samples of the failed write and the later samples.
#[tokio::test]
async fn nfr_rel_001_failed_write_with_later_changes() {
    let mut station = Station::new("outbox-fail").await;
    station.hold_a_write().await;
    let shot = station.shot().await;
    station.feed(20).await;
    let waiting = station.snapshot().await;
    station.gate.set_open(true);
    station.gate.fail();
    let error = shot.await.expect("reply").expect_err("failed write");
    assert!(error.starts_with("History write failed"), "{error}");
    let snapshot = waiting.await.expect("snapshot");
    assert_eq!((snapshot.shots.len(), &*snapshot.status), (0, "paused"));
    let events = station.events();
    let kinds = kinds(&events);
    assert_eq!(&kinds[..2], ["error", "state"], "{kinds:?}");
    assert!(!kinds.contains(&"shot.created"), "{kinds:?}");
    assert_eq!(aims(&events), 20);
    let fed = station.samples;
    let (stored, samples) = station.stop().await;
    assert!(stored.shots.is_empty());
    assert_eq!(samples, fed);
}

/// NFR-REL-011: a disk that stays full gets one automatic try per second,
/// and the clients do not get an error for each camera sample. The next
/// good write stores the samples of the failed one and ends the problem.
#[tokio::test]
async fn nfr_rel_011_a_full_disk_gets_one_try_per_second() {
    let mut station = Station::new("outbox-retry").await;
    station.hold_a_write().await;
    let before = station.samples;
    for _ in 0..200 {
        station.gate.fail();
    }
    // 600 ms of samples: the held write fails, and no other write starts.
    station.feed(60).await;
    let events = station.events();
    let errors = events.iter().filter(|event| event.kind == "error").count();
    assert_eq!(errors, 1, "{:?}", kinds(&events));
    let problem = |station: &Station| station.store.diagnostics()["problem"].clone();
    assert_eq!(problem(&station), "test storage failure");
    // The next automatic try comes after 1 s and fails too.
    station.feed(70).await;
    let events = station.events();
    let errors = events.iter().filter(|event| event.kind == "error").count();
    assert_eq!(errors, 1, "{:?}", kinds(&events));
    station.gate.set_open(true);
    // The next try is good. A busy disk can need some seconds for it.
    let deadline = Instant::now() + Duration::from_secs(20);
    while problem(&station) != Value::Null {
        assert!(Instant::now() < deadline, "{}", problem(&station));
        station.feed(10).await;
    }
    assert_eq!(station.store.diagnostics()["errors"], 2);
    // The session is paused since the failure, so it has no later samples.
    let (_, samples) = station.stop().await;
    assert!(samples >= before, "{samples} of {before}");
}

/// NFR-REL-014 "Disk almost full" and "Room again": the station pauses the
/// session while the disk still has room for the last writes, refuses a
/// start and a resume, and ends the session.
#[tokio::test]
async fn nfr_rel_014_an_almost_full_disk_pauses_the_session() {
    const MB: u64 = 1024 * 1024;
    let mut station = Station::new("outbox-room").await;
    let writer = station.store.writer().clone();
    writer.set_test_free(Some(63 * MB));
    // The writer measures at most once per second.
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        station.feed(10).await;
        if station.snapshot().await.await.expect("snapshot").status == "paused" {
            break;
        }
        assert!(Instant::now() < deadline, "not paused");
    }
    let events = station.events();
    let errors: Vec<&str> = events
        .iter()
        .filter(|event| event.kind == "error")
        .filter_map(|event| event.data["message"].as_str())
        .collect();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].starts_with("The disk is almost full: 63 MB free"));
    let history = station.store.diagnostics();
    assert_eq!(history["problem"], errors[0]);
    assert_eq!(
        (&history["errors"], &history["room"]["low"]),
        (&json!(0), &json!(true))
    );

    let resume = station.action("session.resume").await;
    let refused = resume.await.expect("reply").expect_err("no room");
    assert_eq!(
        (refused.code, &*refused.message),
        ("storage_error", errors[0])
    );
    // 95 MB are not sufficient for a start; 96 MB are.
    writer.set_test_free(Some(95 * MB));
    let resume = station.action("session.resume").await;
    resume.await.expect("reply").expect_err("no room");
    writer.set_test_free(Some(96 * MB));
    let resume = station.action("session.resume").await;
    resume.await.expect("reply").expect("room");
    assert_eq!(station.store.diagnostics()["problem"], Value::Null);

    // The storage banner follows the free space without a command.
    writer.set_test_free(Some(10 * MB));
    assert_eq!(station.store.diagnostics()["room"]["low"], json!(true));
    writer.set_test_free(Some(100 * MB));
    assert_eq!(station.store.diagnostics()["problem"], Value::Null);
    writer.set_test_free(Some(10 * MB));
    let end = station.action("session.end").await;
    end.await.expect("reply").expect("the end needs no room");
    let (reply, result) = oneshot::channel();
    let spec = spec("room", &default_target(), "camera");
    station.send(Command::NewSession { spec, reply }).await;
    let refused = result.await.expect("reply").expect_err("no room");
    assert!(refused.starts_with("The disk is almost full"), "{refused}");
    let (stored, _) = station.stop().await;
    assert_eq!(stored.status, "ended");
}

/// FR-DATA-002: the changes during one write give one more write, and
/// their messages go out in order after it.
#[tokio::test]
async fn fr_data_002_changes_during_a_commit_give_one_write() {
    let mut station = Station::new("outbox-changes").await;
    station.hold_a_write().await;
    for candidate_id in 0..10 {
        let mut meta = super::tests_storage::meta(candidate_id);
        meta.onset_at = station.origin;
        let command = Command::AudioRejected {
            at: Instant::now(),
            meta,
            reason: "below_threshold".to_owned(),
            message: "Below threshold".to_owned(),
        };
        station.send(command).await;
        station.feed(1).await;
    }
    assert_eq!(kinds(&station.events()), Vec::<&str>::new());
    station.gate.release();
    assert!(!station.gate.arrived().await, "a full write");
    station.gate.release();
    assert!(
        !station
            .gate
            .full_save_within(Duration::from_millis(400))
            .await,
        "one write for ten changes"
    );
    let states: Vec<u64> = station
        .events()
        .iter()
        .filter(|event| event.ch == "state")
        .map(|event| event.seq)
        .collect();
    assert!(states.len() >= 10, "{states:?}");
    assert!(
        states.windows(2).all(|pair| pair[0] < pair[1]),
        "{states:?}"
    );
    station.gate.set_open(true);
    station.gate.release();
    let (stored, _) = station.stop().await;
    assert_eq!(stored.rejections.values().sum::<u32>(), 10);
}

/// Design D3: a shot during a write runs before an `End` that waits, so
/// the shot counts.
#[tokio::test]
async fn nfr_rel_001_end_and_shot_during_a_commit() {
    let mut station = Station::new("outbox-order").await;
    station.hold_a_write().await;
    let end = station.action("session.end").await;
    let shot = station.shot().await;
    station.feed(3).await;
    station.gate.set_open(true);
    station.gate.release();
    shot.await.expect("reply").expect("shot");
    end.await.expect("reply").expect("end");
    let (stored, _) = station.stop().await;
    assert_eq!((stored.shots.len(), &*stored.status), (1, "ended"));
}

/// NFR-REL-002, A10 (design D7): when 64 commands wait, the actor takes no
/// more input until the write ends, and counts this.
#[tokio::test]
async fn nfr_rel_002_outbox_limit_stops_the_input() {
    let mut station = Station::new("outbox-limit").await;
    station.hold_a_write().await;
    let mut answers = Vec::new();
    for _ in 0..outbox::WAITING_LIMIT {
        answers.push(station.action("session.update").await);
    }
    station.feed(5).await;
    time::sleep(Duration::from_millis(100)).await;
    assert_eq!(aims(&station.events()), 0, "the input stops");
    station.gate.set_open(true);
    station.gate.release();
    for answer in answers {
        let _ = answer.await.expect("an answer");
    }
    let outbox = station.diagnostics().await.history_outbox;
    assert_eq!((outbox.limit_count, outbox.waiting_commands), (1, 0));
    assert_eq!(aims(&station.events()), 5);
    station.stop().await;
}

/// NFR-REL-023 "Many reads during a slow write": reads of the session do not
/// stop the input. The reads above the limit get a refusal.
#[tokio::test]
async fn nfr_rel_023_reads_of_the_session_do_not_stop_the_input() {
    let mut station = Station::new("outbox-reads").await;
    station.hold_a_write().await;
    let mut readers = Vec::new();
    for _ in 0..outbox::WAITING_LIMIT + 10 {
        readers.push(station.snapshot().await);
    }
    station.feed(5).await;
    time::sleep(Duration::from_millis(100)).await;
    assert_eq!(aims(&station.events()), 5, "the input continues");
    station.gate.set_open(true);
    station.gate.release();
    let mut refused = 0;
    for reader in readers {
        refused += usize::from(reader.await.is_err());
    }
    assert_eq!(refused, 10);
    let outbox = station.diagnostics().await.history_outbox;
    assert_eq!((outbox.limit_count, outbox.waiting_commands), (0, 0));
    station.stop().await;
}

/// NFR-REL-023 "Disk without an answer": a write of more than 10 s loses no
/// sample and no shot. The clients get one notice, and the shot after the
/// write.
#[tokio::test]
async fn nfr_rel_023_a_disk_without_an_answer_loses_no_shot() {
    let mut station = Station::new("outbox-stall").await;
    station.hold_a_write().await;
    station.feed(1_050).await;
    let shot = station.shot().await;
    station.feed(30).await;
    time::sleep(Duration::from_millis(100)).await;
    let during = station.events();
    assert_eq!(aims(&during), 1_080);
    let notices = during.iter().filter(|event| event.kind == "error").count();
    assert_eq!(notices, 1, "one notice for one slow write");
    station.gate.set_open(true);
    station.gate.release();
    shot.await.expect("reply").expect("the shot counts");
    let outbox = station.diagnostics().await.history_outbox;
    assert_eq!(outbox.limit_count, 0);
    let (stored, _) = station.stop().await;
    assert_eq!(stored.shots.len(), 1);
}

/// FR-DATA-009 "Replay with a slow disk": a replay waits for each write.
/// A write that is longer than the interval of the periodic writes does not
/// make the next one due at once. Before, the actor ran one command for each
/// write, and the replay did not end.
#[tokio::test]
async fn fr_data_009_a_replay_runs_commands_between_slow_writes() {
    let (_store, writer, mut gate, _) = gated_store("outbox-replay");
    let (mut actor, origin) = camera_actor();
    let scenario = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testdata/scenarios/basic_ap10.json"
    );
    let devices = crate::sim::SimDevices::load_recording(std::path::Path::new(scenario));
    actor.simulator = Some(devices.expect("devices"));
    let interval = Duration::from_millis(u64::from(actor.settings.storage.stream_flush_ms));
    let (sender, pending) = broadcast::channel(1 << 14);
    let mut outbox = Outbox::new(&actor, Some(writer), pending, sender);
    feed(&mut actor, origin, 0, 400_000);
    let slow_disk = async {
        gate.arrived().await;
        time::sleep(interval + Duration::from_millis(50)).await;
        gate.release();
    };
    tokio::join!(outbox.settle(&mut actor, false), slow_disk);
    assert!(outbox.idle(), "a replay waits for its write");
    feed(&mut actor, origin, 400_000, 800_000);
    assert!(actor.periodic_save_due());
    time::timeout(interval / 4, outbox.settle(&mut actor, false))
        .await
        .expect("no write before the next interval");
    time::sleep(interval).await;
    tokio::join!(outbox.settle(&mut actor, false), async {
        gate.arrived().await;
        gate.release();
    });
    assert!(actor.recorded_points.is_empty(), "the samples are stored");
}
