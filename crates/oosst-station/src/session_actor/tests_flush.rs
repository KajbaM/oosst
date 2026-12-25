//! Periodic writes of the actor (FR-DATA-002, docs/16 §5, OpenSpec change
//! `actor-flush-load`): a periodic write without a state change is light,
//! each `FULL_WRITE_EVERY`-th write is full, and a rollback goes back to
//! the last full write. The ignored measurement gives the actor work and
//! the heap parts at 900 shots (NFR-REL-002, design D1).

use super::tests::spec;
use super::tests_runtime::camera_shot;
use super::*;
use crate::session_api::default_target;
use rusqlite::Connection;
use std::path::{Path, PathBuf};

/// The camera frame period at 250 fps.
const FRAME_US: i64 = 4_000;

pub(super) fn library(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("folder");
    folder.join("oosst.db")
}

/// A recording camera session and its clock origin. The tests set the
/// session clock themselves (`feed`), so the samples have exact times. The
/// origin is in the future: the real clock then never passes the samples,
/// also when a loaded computer runs the test slower than real time.
pub(super) fn camera_actor() -> (Actor, Instant) {
    let (events, _) = broadcast::channel(1 << 16);
    let mut actor = Actor::new(events);
    actor.recording = true;
    actor
        .new_session(spec("flush", &default_target(), "camera"))
        .expect("session");
    let origin = actor.clock_origin.expect("session clock") + Duration::from_secs(24 * 3600);
    actor.clock_origin = Some(origin);
    (actor, origin)
}

/// Valid camera samples at 250 fps at the target centre, after `from_us`
/// up to `to_us`. The aim does not leave the target, so no episode ends.
/// The session clock follows the samples; `camera_shot` clears the origin
/// for its manual clock, so `feed` sets it again.
pub(super) fn feed(actor: &mut Actor, origin: Instant, from_us: i64, to_us: i64) {
    feed_at(actor, origin, from_us, to_us, 0.0);
}

/// As `feed`, with the aim at `x_mm` (1000 mm is off the target).
pub(super) fn feed_at(actor: &mut Actor, origin: Instant, from_us: i64, to_us: i64, x_mm: f64) {
    feed_timed(
        actor,
        origin,
        from_us,
        to_us,
        x_mm,
        &mut SampleWork::default(),
    );
}

/// The actor work in ms for each camera sample and each 30 Hz tick
/// (`shot-work-flat` design D1).
#[derive(Default)]
struct SampleWork {
    sample: Vec<f64>,
    tick: Vec<f64>,
}

/// As `feed_at`, and records the work for each sample and tick in `work`.
fn feed_timed(
    actor: &mut Actor,
    origin: Instant,
    from_us: i64,
    to_us: i64,
    x_mm: f64,
    work: &mut SampleWork,
) {
    actor.clock_origin = Some(origin);
    let mut t_us = from_us;
    while t_us + FRAME_US <= to_us {
        t_us += FRAME_US;
        actor.clock_us = actor.clock_us.max(t_us);
        actor.tick_engine();
        // The actor loop ticks at 30 Hz: episodes and follow-through.
        if (t_us / FRAME_US) % 8 == 0 {
            let started = Instant::now();
            actor.tick();
            work.tick.push(ms(started));
        }
        let at = origin + Duration::from_micros(t_us.unsigned_abs());
        let started = Instant::now();
        actor.camera_sample(camera::CameraSample {
            at,
            vision_end: None,
            sample: camera::valid_test_sample((t_us / FRAME_US).unsigned_abs(), 48.0, 48.0, 20.0),
            aim: Some(oosst_core::AimPosition { x_mm, y_mm: 0.0 }),
            interpolated_join: false,
            provisional: false,
            raw_frame: None,
            unscaled: None,
        });
        work.sample.push(ms(started));
    }
}

/// `(snapshot now_us, duration_us, last aim chunk end)` of the stored session.
fn stored(path: &Path, id: &str) -> (i64, i64, i64) {
    let connection = Connection::open(path).expect("reader");
    connection
        .query_row(
            "SELECT json_extract(snapshot_json,'$.now_us'), duration_us,
                (SELECT coalesce(max(c.t1_us),0) FROM stream_chunk c JOIN stream s ON s.id=c.stream_id
                 WHERE s.session_id=session.id AND s.kind='aim.v1')
            FROM session WHERE id=?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("session row")
}

/// Samples up to `to_us` after the last shot, so its follow-through ends,
/// then a full write: the session state is stored and not `dirty`.
pub(super) async fn settle(
    actor: &mut Actor,
    origin: Instant,
    writer: &history::HistoryWriter,
    saved: &mut Saved,
    from_us: i64,
    to_us: i64,
) {
    feed(actor, origin, from_us, to_us);
    commit_history(actor, Some(writer), saved)
        .await
        .expect("full write");
}

/// Shots every 4 s from 4 s; each shot is committed as the actor loop does.
async fn shots(
    actor: &mut Actor,
    writer: &history::HistoryWriter,
    saved: &mut Saved,
    count: usize,
) -> i64 {
    let mut t_us = 0;
    for k in 0..count {
        t_us = (k as i64 + 1) * 4_000_000;
        camera_shot(actor, t_us, (k % 5) as f64).expect("shot");
        actor.run_patch_now();
        commit_history(actor, Some(writer), saved)
            .await
            .expect("full write");
    }
    t_us
}

#[tokio::test]
async fn fr_data_002_periodic_write_without_a_change() {
    let path = library("light-write");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (mut actor, origin) = camera_actor();
    let mut saved = Saved::default();
    let mut t_us = shots(&mut actor, &writer, &mut saved, 900).await;
    settle(
        &mut actor,
        origin,
        &writer,
        &mut saved,
        t_us,
        t_us + 2_000_000,
    )
    .await;
    t_us += 2_000_000;
    let id = actor.snapshot.session_id.clone().expect("session id");
    assert_eq!(actor.snapshot.shots.len(), 900);
    assert!(!actor.dirty);
    let mut before = stored(&path, &id);
    let mut full = Vec::new();
    for write in 1..=20 {
        feed(&mut actor, origin, t_us, t_us + 1_000_000);
        t_us += 1_000_000;
        assert!(
            !actor.dirty,
            "write {write}: a sample changed the session state"
        );
        periodic_write(&mut actor, Some(&writer), &mut saved)
            .await
            .expect("periodic write");
        let after = stored(&path, &id);
        assert!(after.1 > before.1, "write {write}: duration_us {after:?}");
        assert!(
            after.2 > before.2 && after.2 >= t_us - 2 * FRAME_US,
            "write {write}: no new aim chunk ({after:?}, clock {t_us})"
        );
        if after.0 != before.0 {
            full.push(write);
        }
        before = after;
    }
    assert_eq!(full, [10, 20], "writes with snapshot_json");
    drop((writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// The actor records the time that it waits for each commit, and the
/// History writer records the time of each write. The diagnostics show
/// both (NFR-REL-002, change `history-write-timing`).
#[tokio::test]
async fn nfr_rel_002_diagnostics_show_commit_wait_and_write_time() {
    let path = library("write-timing");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (mut actor, origin) = camera_actor();
    let mut saved = Saved::default();
    let t_us = shots(&mut actor, &writer, &mut saved, 2).await;
    feed(&mut actor, origin, t_us, t_us + 1_000_000);
    periodic_write(&mut actor, Some(&writer), &mut saved)
        .await
        .expect("periodic write");
    let wait = actor.diagnostics(0, 0).history_wait_us;
    let last = wait.last_us.expect("last wait");
    let window = wait.window_max_us.expect("window wait");
    assert!(window >= last && wait.max_us >= Some(window), "{wait:?}");
    assert!(wait.window_max_kind.is_some() && wait.max_kind.is_some());
    let history = store.diagnostics();
    let write = &history["write_us"];
    let max = write["max_us"].as_u64().expect("max write");
    assert!(write["last_us"].as_u64().is_some_and(|last| last <= max));
    assert!(write["window_max_us"].as_u64().is_some_and(|w| w <= max));
    assert!(
        ["save", "save_light"].contains(&write["max_kind"].as_str().unwrap_or("")),
        "{write}"
    );
    assert!(
        history["snapshot_json_bytes"]
            .as_u64()
            .is_some_and(|bytes| bytes > 0),
        "{history}"
    );
    drop((writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// The History writer splits the time of each save into the statements,
/// the commit and the WAL checkpoint (NFR-REL-002, change
/// `windows-write-cost` design D1). No phase is longer than the largest op.
#[tokio::test]
async fn nfr_rel_002_diagnostics_show_write_phases() {
    let path = library("write-phases");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (mut actor, origin) = camera_actor();
    let mut saved = Saved::default();
    let t_us = shots(&mut actor, &writer, &mut saved, 2).await;
    feed(&mut actor, origin, t_us, t_us + 1_000_000);
    periodic_write(&mut actor, Some(&writer), &mut saved)
        .await
        .expect("periodic write");
    let history = store.diagnostics();
    let largest = history["write_us"]["max_us"].as_u64().expect("max write");
    for phase in ["statements", "commit", "checkpoint"] {
        let value = &history["write_phases_us"][phase];
        let max = value["max_us"]
            .as_u64()
            .unwrap_or_else(|| panic!("no {phase} value: {history}"));
        assert!(max <= largest, "{phase} {max} µs > write {largest} µs");
        assert!(
            ["save", "save_light"].contains(&value["max_kind"].as_str().unwrap_or("")),
            "{phase}: {value}"
        );
        assert!(
            value["window_max_us"].as_u64().is_some(),
            "{phase}: {value}"
        );
    }
    drop((writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

#[tokio::test]
async fn fr_data_002_recovered_session_after_a_quiet_period() {
    let path = library("quiet-recovery");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (mut actor, origin) = camera_actor();
    let mut saved = Saved::default();
    let mut t_us = shots(&mut actor, &writer, &mut saved, 20).await;
    settle(
        &mut actor,
        origin,
        &writer,
        &mut saved,
        t_us,
        t_us + 2_000_000,
    )
    .await;
    t_us += 2_000_000;
    let id = actor.snapshot.session_id.clone().expect("session id");
    // 9 s without a change, with a periodic write each second.
    for _ in 0..9 {
        feed(&mut actor, origin, t_us, t_us + 1_000_000);
        t_us += 1_000_000;
        periodic_write(&mut actor, Some(&writer), &mut saved)
            .await
            .expect("periodic write");
    }
    // The process stops without a last write.
    writer.close().await.expect("closed");
    drop((store, actor));
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("reopen");
    let connection = Connection::open(&path).expect("reader");
    let (status, shots): (String, i64) = connection
        .query_row(
            "SELECT status,(SELECT count(*) FROM shot WHERE session_id=session.id) FROM session WHERE id=?1",
            [&id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("session row");
    assert_eq!(status, "recovered");
    assert_eq!(shots, 20);
    let (now_us, duration_us, aim_end_us) = stored(&path, &id);
    assert!(
        aim_end_us >= t_us - 2 * FRAME_US,
        "aim {aim_end_us}, clock {t_us}"
    );
    assert!(
        duration_us >= t_us - 1_000_000,
        "duration {duration_us}, clock {t_us}"
    );
    assert!(
        now_us >= t_us - 10_000_000,
        "snapshot {now_us}, clock {t_us}"
    );
    drop((writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// NFR-REL-001 with light writes (design D3): a failed full write goes
/// back to the last full write, which is also the stored state.
#[tokio::test]
async fn nfr_rel_001_rollback_after_light_writes_matches_the_stored_session() {
    let path = library("light-rollback");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (mut actor, origin) = camera_actor();
    let mut saved = Saved::default();
    let mut t_us = shots(&mut actor, &writer, &mut saved, 3).await;
    settle(
        &mut actor,
        origin,
        &writer,
        &mut saved,
        t_us,
        t_us + 2_000_000,
    )
    .await;
    t_us += 2_000_000;
    let id = actor.snapshot.session_id.clone().expect("session id");
    for _ in 0..2 {
        feed(&mut actor, origin, t_us, t_us + 1_000_000);
        t_us += 1_000_000;
        periodic_write(&mut actor, Some(&writer), &mut saved)
            .await
            .expect("periodic write");
    }
    assert_eq!(saved.light_writes, 2);
    camera_shot(&mut actor, t_us + 4_000_000, 1.0).expect("fourth shot");
    assert_eq!(actor.snapshot.shots.len(), 4);
    writer.close().await.expect("closed");
    let error = commit_history(&mut actor, Some(&writer), &mut saved)
        .await
        .expect_err("closed writer");
    assert!(error.starts_with("History write failed"), "{error}");
    let live = serde_json::to_value(&actor.snapshot.shots).expect("live");
    drop((writer, store));
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("reopen");
    let stored = writer
        .stored_snapshot(id)
        .await
        .expect("read")
        .expect("stored session");
    assert_eq!(live, serde_json::to_value(&stored.shots).expect("stored"));
    assert_eq!(actor.snapshot.shots.len(), 3);
    drop((writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// 8 s of camera samples with a write each second, as the actor loop
/// writes, then a shot at (`x_mm`, `y_mm`). The aim leaves the target for
/// 1.6 s before the shot (re-arm, FR-SHOT-004). Returns the shot time.
pub(super) async fn shot_cycle(
    actor: &mut Actor,
    origin: Instant,
    writer: &history::HistoryWriter,
    saved: &mut Saved,
    mut t_us: i64,
    (x_mm, y_mm): (f64, f64),
) -> i64 {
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
        loop_write(actor, writer, saved).await;
    }
    actor
        .decide_shot(
            t_us,
            view::SoundSource::Camera,
            super::tests::camera_aim(x_mm, y_mm),
            false,
        )
        .expect("shot");
    // The actor loop starts the metrics patch after the command.
    actor.run_patch_now();
    t_us
}

/// The full writes and the metrics jobs that the actor loop runs after a
/// change, until no shot waits (`live-metrics-consistency` D1).
pub(super) async fn run_metrics_jobs(
    actor: &mut Actor,
    writer: &history::HistoryWriter,
    saved: &mut Saved,
) {
    for _ in 0..10 {
        actor.run_patch_now();
        if actor.dirty {
            commit_history(actor, Some(writer), saved)
                .await
                .expect("full write");
        }
        let Some(mut job) = actor.start_metrics_job(writer) else {
            return;
        };
        let answer = (&mut job.answer).await.expect("metrics answer");
        actor.finish_metrics_job(job, answer);
    }
    panic!("the metrics jobs do not end");
}

/// The shot, metric, episode, series and phase rows of a session, as text.
pub(super) fn row_dump(path: &Path) -> Vec<String> {
    let connection = Connection::open(path).expect("reader");
    let mut dump = Vec::new();
    for (table, order) in [
        ("shot", "number"),
        ("shot_metric", "shot_id,key"),
        ("episode", "number"),
        ("series", "run,kind,\"index\""),
        ("phase", "\"index\""),
    ] {
        let mut statement = connection
            .prepare(&format!("SELECT * FROM {table} ORDER BY {order}"))
            .expect("select");
        let columns = statement.column_count();
        let rows = statement
            .query_map([], |row| {
                let values: Vec<String> = (0..columns)
                    .map(|index| format!("{:?}", row.get_ref(index).map(|v| v.to_owned())))
                    .collect();
                Ok(format!("{table}: {}", values.join("|")))
            })
            .expect("rows");
        dump.extend(rows.map(|row| row.expect("row")));
    }
    dump
}

/// Task 2.1 of `shot-work-flat`: the guard for the fixes. A camera session
/// of 200 shots, written as the actor loop writes it, with a placement
/// correction, a promoted decision and a deleted shot. At the end the live
/// metric values of each shot equal a recompute of the stored session
/// (FR-DATA-007, FR-MET-002), and the stored rows equal the rows of a full
/// rewrite (FR-DATA-002).
#[tokio::test]
async fn nfr_rel_002_fr_met_002_live_metrics_equal_a_recompute() {
    use oosst_core::correction::CorrectionScope;
    let path = library("live-recompute");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (mut actor, origin) = camera_actor();
    let mut saved = Saved::default();
    let mut t_us = 0;
    for count in 1..=200_usize {
        // As the load test: 8 s for each shot, the aim off the target for
        // 1.6 s before the shot (re-arm, FR-SHOT-004).
        for second in 0..8 {
            if second == 5 {
                feed_at(&mut actor, origin, t_us, t_us + 1_000_000, 1000.0);
            } else if second == 6 {
                feed_at(&mut actor, origin, t_us, t_us + 600_000, 1000.0);
                feed(&mut actor, origin, t_us + 600_000, t_us + 1_000_000);
            } else {
                feed(&mut actor, origin, t_us, t_us + 1_000_000);
            }
            t_us += 1_000_000;
            actor.publish_state();
            loop_write(&mut actor, &writer, &mut saved).await;
        }
        let x_mm = (count % 5) as f64 - 2.0;
        let y_mm = (count % 3) as f64 - 1.0;
        actor
            .decide_shot(
                t_us,
                view::SoundSource::Camera,
                super::tests::camera_aim(x_mm, y_mm),
                false,
            )
            .expect("shot");
        match count {
            // A placement correction of the whole session (FR-CAL-014).
            60 => drop(
                actor
                    .correct_last_shot(None, 0.5, -0.5, CorrectionScope::Session)
                    .expect("correction"),
            ),
            // A rejected decision 2 s before the last shot, then promoted
            // (docs/09 §5.3): a late shot before the last shot.
            120 => {
                assert!(actor
                    .decide_shot(
                        t_us - 2_000_000,
                        view::SoundSource::Camera,
                        super::tests::camera_aim(1.0, 1.0),
                        false,
                    )
                    .is_err());
                let rejected = actor
                    .snapshot
                    .sound_events
                    .iter()
                    .rev()
                    .find(|event| !event.accepted)
                    .expect("rejected decision")
                    .id;
                actor
                    .action("shot.promote", &json!({"sound_event_id": rejected}))
                    .expect("promote");
            }
            // A deleted shot (FR-SES-008).
            150 => {
                let id = actor.snapshot.shots[140].id;
                actor
                    .action("shot.delete", &json!({"shot_id": id}))
                    .expect("delete");
            }
            _ => {}
        }
    }
    settle(
        &mut actor,
        origin,
        &writer,
        &mut saved,
        t_us,
        t_us + 3_000_000,
    )
    .await;
    run_metrics_jobs(&mut actor, &writer, &mut saved).await;
    let id = actor.snapshot.session_id.clone().expect("session id");
    let shots = actor.snapshot.shots.len();
    assert_eq!(shots, 201, "200 shots and the promoted shot");

    // Live metric values against a recompute of the stored session.
    let control_ms = actor.settings.metrics.control_time_ms;
    let recomputed = store
        .session_metrics(&id, control_ms)
        .expect("read")
        .expect("stored session");
    let rows = recomputed["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), shots);
    let mut compared = 0;
    for (shot, row) in actor.snapshot.shots.iter().zip(rows) {
        assert_eq!(row["number"], json!(shot.number));
        let live = shot.metrics.as_ref().expect("live metrics");
        for (key, value) in row["metrics"].as_object().expect("metrics") {
            if value.is_number() || live.get(key).is_some_and(Value::is_number) {
                assert_eq!(
                    live.get(key),
                    Some(value),
                    "shot {} metric {key}: live {:?}, recompute {value}",
                    shot.number,
                    live.get(key)
                );
                compared += 1;
            }
        }
    }
    assert!(compared > shots * 5, "{compared} metric values compared");

    // The stored rows against a full rewrite with an empty row cache.
    let before = row_dump(&path);
    let stored = writer
        .stored_snapshot(id)
        .await
        .expect("read")
        .expect("stored snapshot");
    history::full_row_rewrite(&path, &stored, &actor.storage_extra());
    let after = row_dump(&path);
    assert_eq!(before.len(), after.len());
    for (before, after) in before.iter().zip(&after) {
        assert_eq!(before, after);
    }
    drop((writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// Median and p95 in ms of the last 100 values.
fn stats(values: &[f64]) -> String {
    let mut last: Vec<f64> = values.iter().rev().take(100).copied().collect();
    if last.is_empty() {
        return "-".into();
    }
    last.sort_by(f64::total_cmp);
    let p = |q: f64| last[((last.len() - 1) as f64 * q) as usize];
    format!(
        "p50 {:.2} p95 {:.2} ms (n {})",
        p(0.5),
        p(0.95),
        values.len()
    )
}

/// The phases of the full and the light writes of the load test, in ms
/// (`windows-write-cost` design D4): statements, commit, checkpoint, the
/// whole writer op, and the wait of the actor for the commit.
#[derive(Default)]
struct WritePhases {
    full: [Vec<f64>; 5],
    light: [Vec<f64>; 5],
}

impl WritePhases {
    const NAMES: [&'static str; 5] = ["statements", "commit", "checkpoint", "op", "wait"];

    /// Adds the last values of the History diagnostics `history` and the
    /// last commit wait `wait_us` of the actor.
    fn push(&mut self, history: &Value, wait_us: Option<u64>, light: bool) {
        let target = if light {
            &mut self.light
        } else {
            &mut self.full
        };
        let values = [
            history["write_phases_us"]["statements"]["last_us"].as_u64(),
            history["write_phases_us"]["commit"]["last_us"].as_u64(),
            history["write_phases_us"]["checkpoint"]["last_us"].as_u64(),
            history["write_us"]["last_us"].as_u64(),
            wait_us,
        ];
        for (list, value) in target.iter_mut().zip(values) {
            if let Some(us) = value {
                list.push(us as f64 / 1000.0);
            }
        }
    }

    /// p50 and the largest value of the last 100 writes of each kind.
    fn line(&self) -> String {
        let part = |values: &[f64]| {
            let mut last: Vec<f64> = values.iter().rev().take(100).copied().collect();
            last.sort_by(f64::total_cmp);
            match (last.get(last.len().saturating_sub(1) / 2), last.last()) {
                (Some(p50), Some(max)) => format!("p50 {p50:.3} max {max:.3}"),
                _ => "-".into(),
            }
        };
        let kind = |phases: &[Vec<f64>; 5]| {
            phases
                .iter()
                .zip(Self::NAMES)
                .map(|(values, name)| format!("{name} {}", part(values)))
                .collect::<Vec<_>>()
                .join(", ")
        };
        format!(
            "full (n {}): {}; light (n {}): {} (ms, last 100)",
            self.full[0].len(),
            kind(&self.full),
            self.light[0].len(),
            kind(&self.light)
        )
    }
}

/// The checkpoint values and the file sizes of the History diagnostics.
fn wal_line(history: &Value) -> String {
    let checkpoints = &history["checkpoints"];
    format!(
        "checkpoints {} (failed {}), last WAL pages {}, last checkpointed pages {}, WAL pages {}; library {} bytes, WAL {} bytes",
        checkpoints["count"],
        checkpoints["failed"],
        checkpoints["last_wal_pages"],
        checkpoints["last_checkpointed_pages"],
        checkpoints["wal_pages"],
        history["size_bytes"],
        history["wal_bytes"]
    )
}

/// Median in ms of the last 100 values, as in [`stats`].
fn p50_last(values: &[f64]) -> f64 {
    let mut last: Vec<f64> = values.iter().rev().take(100).copied().collect();
    last.sort_by(f64::total_cmp);
    last.get(last.len().saturating_sub(1) / 2)
        .copied()
        .unwrap_or(0.0)
}

/// The JSON text of the `state` message of the actor.
fn state_text(actor: &mut Actor) -> String {
    actor.snapshot.wire_value().to_string()
}

/// Task 1.1 of `state-bounded-lists`: the JSON length of the `state`
/// message and of each list field in it (design D1 rule for `audit` and
/// `corrections`).
fn state_fields(actor: &mut Actor, count: usize) -> String {
    let state: Value = serde_json::from_str(&state_text(actor)).expect("state json");
    let length = |field: &str| state.get(field).map_or(0, |value| value.to_string().len());
    let mut other: Vec<(usize, &String)> = state
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(field, _)| {
            !["shots", "episodes", "sound_events", "audit", "corrections"].contains(&field.as_str())
        })
        .map(|(field, value)| (value.to_string().len(), field))
        .collect();
    other.sort_unstable_by(|a, b| b.cmp(a));
    format!(
        "state {count} shots: total {}, shots {}, episodes {}, sound_events {}, audit {}, corrections {}, largest other {:?}",
        state.to_string().len(),
        length("shots"),
        length("episodes"),
        length("sound_events"),
        length("audit"),
        length("corrections"),
        &other[..other.len().min(3)]
    )
}

/// p50 and the quantile `q` in ms of the last `last` values.
fn quantiles(values: &[f64], last: usize, q: f64) -> String {
    let mut tail: Vec<f64> = values.iter().rev().take(last).copied().collect();
    if tail.is_empty() {
        return "-".into();
    }
    tail.sort_by(f64::total_cmp);
    let at = |q: f64| tail[((tail.len() - 1) as f64 * q) as usize];
    format!(
        "p50 {:.4} p{:.0} {:.4} ms (n {})",
        at(0.5),
        q * 100.0,
        at(q),
        tail.len()
    )
}

/// The p50 in ms of 21 runs of `part`.
fn part_ms<T>(mut part: impl FnMut() -> T) -> f64 {
    let mut times: Vec<f64> = (0..21)
        .map(|_| {
            let started = Instant::now();
            std::hint::black_box(part());
            ms(started)
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

/// Task 1.1 of `shot-work-flat` (design D1): the parts of `sync_snapshot`,
/// of a shot and of a full write, each the p50 of repeated runs of the part
/// alone. The repeated runs do not change the session: `sync_snapshot` and
/// the patch give the same values again, and the copies are dropped.
fn step_parts(actor: &mut Actor, path: &Path, count: usize) -> String {
    let engine = actor.engine.clone().expect("engine");
    let summary = part_ms(|| oosst_core::session::summary(&engine));
    let actions = part_ms(|| lifecycle::available_actions(&engine));
    let sync = part_ms(|| actor.sync_snapshot());
    // The patch of all shots (`ten_a_center` = `mpi_session` changes the
    // centres of all shots): the input in the actor, the compute in the
    // blocking pool (`shot-work-flat` D2).
    let patch_input = part_ms(|| {
        actor.patch_keys.clear();
        actor.want_metrics_patch();
        actor.start_patch()
    });
    let patch_compute = part_ms(|| {
        actor.patch_keys.clear();
        actor.want_metrics_patch();
        actor.start_patch().map(patch_job::PatchInput::compute)
    }) - patch_input;
    actor.run_patch_now();
    // The request of the input loop each 20 ms (`input-view`).
    let input_view = part_ms(|| actor.input_view());
    let rest_snapshot = part_ms(|| actor.rest_snapshot());
    // NFR-LAT-001 scenario of `input-view`: the request of the input loop
    // does not grow with the session, and it has the snapshot values.
    assert!(
        input_view <= 0.01,
        "input_view {input_view} ms at {count} shots"
    );
    assert_eq!(actor.input_view(), InputView::from(&actor.rest_snapshot()));
    let snapshot_copy = part_ms(|| actor.snapshot.clone());
    let engine_copy = part_ms(|| actor.engine.clone());
    // The text of the shots comes from the cache of the writer (task 4.1).
    let json = {
        let mut times: Vec<f64> = (0..21)
            .map(|_| history::snapshot_json_ms(&actor.snapshot))
            .collect();
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    };
    let extra = actor.storage_extra();
    let rows = {
        let mut times: Vec<f64> = (0..5)
            .map(|_| history::row_compare_ms(path, &actor.snapshot, &extra))
            .collect();
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    };
    format!(
        "parts {count} shots (p50 ms): sync_snapshot {sync:.3} (summary {summary:.3}, available_actions {actions:.3}, episodes and rest {:.3}); shot: patch input {patch_input:.3}, patch compute {:.3}; full write: snapshot copy {snapshot_copy:.3}, engine copy {engine_copy:.3}, writer snapshot_json {json:.3}, writer row compare {rows:.3}; input loop: input_view {input_view:.4}, rest_snapshot {rest_snapshot:.3}",
        (sync - summary - actions).max(0.0),
        patch_compute.max(0.0)
    )
}

fn ms(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.0
}

/// The write of the actor loop after a command or a tick: full after a
/// change, else periodic (light or full).
pub(super) async fn loop_write(
    actor: &mut Actor,
    writer: &history::HistoryWriter,
    saved: &mut Saved,
) {
    if actor.dirty {
        commit_history(actor, Some(writer), saved).await
    } else {
        periodic_write(actor, Some(writer), saved).await
    }
    .expect("write");
}

/// The write of [`loop_write`], with the time in ms of the work of the
/// actor: the start step and the end step (ADR-025). The wait for the
/// History writer between the two steps is not in the time, because the
/// actor of the station takes camera samples during it. Each step has its
/// own clock, so the time has all the work of the actor.
async fn timed_write(actor: &mut Actor, writer: &history::HistoryWriter, saved: &mut Saved) -> f64 {
    // `prepare_full` waits for the writer only for these two lists.
    assert!(actor.pending_deletes.is_empty() && actor.pending_profiles.is_empty());
    let started = Instant::now();
    let mut write = if outbox::light_write_allowed(actor, saved) {
        outbox::start_light(actor, writer, saved)
    } else {
        outbox::start_full(actor, writer)
    };
    let start_ms = ms(started);
    let result = write.answer().await;
    let started = Instant::now();
    write.end(actor, saved, result).expect("write");
    start_ms + ms(started)
}

/// NFR-REL-002 scenario "The disk time is not work of the actor"
/// (`actor-load-own-work`): a commit of 500 ms is not in the time of
/// [`timed_write`].
#[tokio::test]
async fn nfr_rel_002_write_work_does_not_include_the_disk() {
    let path = library("own-work");
    let (store, inner) = history::HistoryStore::open(path.clone()).expect("database");
    let (writer, mut gate) = history::HistoryWriter::gated(&inner);
    let (mut actor, origin) = camera_actor();
    let mut saved = Saved::default();
    feed(&mut actor, origin, 0, 400_000);
    let started = Instant::now();
    let (own, ()) = tokio::join!(timed_write(&mut actor, &writer, &mut saved), async {
        assert!(!gate.arrived().await, "a full write");
        time::sleep(Duration::from_millis(500)).await;
        gate.release();
    });
    let whole = ms(started);
    assert!(whole >= 500.0, "whole write {whole:.2} ms");
    assert!(own < 250.0, "actor work {own:.2} ms of {whole:.2} ms");
    assert_eq!(saved.snapshot.session_id, actor.snapshot.session_id);
    drop((writer, inner, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// Design D1 of `actor-flush-load` and of `shot-work-flat`: the actor work,
/// its parts and the heap parts of a recording camera session at 250 fps
/// with a shot every 8 s, at 100, 300, 600 and 900 shots (`OOSST_LOAD_SHOTS`
/// sets another last count). It prints the values, and it checks the input
/// view of the input loop (`input-view`). Run it in release mode on an idle
/// host: `cargo test --release -p oosst-station --bin oosst-station
/// nfr_rel_002_actor_load_at_900_shots -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "measurement; run in release"]
async fn nfr_rel_002_actor_load_at_900_shots() {
    let path = library("actor-load");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (mut actor, origin) = camera_actor();
    let mut saved = Saved::default();
    let (mut changed, mut periodic, mut publish, mut shot) = (vec![], vec![], vec![], vec![]);
    // The work of the actor in the same writes (`actor-load-own-work`).
    let (mut changed_own, mut periodic_own) = (vec![], vec![]);
    let mut work = SampleWork::default();
    let mut phases = WritePhases::default();
    eprintln!(
        "load: synchronous {} (OOSST_TEST_HISTORY_SYNCHRONOUS)",
        std::env::var("OOSST_TEST_HISTORY_SYNCHRONOUS").unwrap_or_else(|_| "FULL".into())
    );
    let total: usize = std::env::var("OOSST_LOAD_SHOTS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(900);
    let mut t_us = 0;
    for count in 1..=total {
        // 8 s of samples, a write each second as in the actor loop. The aim
        // leaves the target for 1.6 s before the shot, longer than the
        // default `trace.outside_hold_ms` (re-arm, FR-SHOT-004).
        for second in 0..8 {
            if second == 5 {
                feed_timed(
                    &mut actor,
                    origin,
                    t_us,
                    t_us + 1_000_000,
                    1000.0,
                    &mut work,
                );
            } else if second == 6 {
                feed_timed(&mut actor, origin, t_us, t_us + 600_000, 1000.0, &mut work);
                feed_timed(
                    &mut actor,
                    origin,
                    t_us + 600_000,
                    t_us + 1_000_000,
                    0.0,
                    &mut work,
                );
            } else {
                feed_timed(&mut actor, origin, t_us, t_us + 1_000_000, 0.0, &mut work);
            }
            t_us += 1_000_000;
            let started = Instant::now();
            actor.publish_state();
            publish.push(ms(started));
            let after_change = actor.dirty;
            let light_writes = saved.light_writes;
            let started = Instant::now();
            let own = timed_write(&mut actor, &writer, &mut saved).await;
            if after_change {
                changed.push(ms(started));
                changed_own.push(own);
            } else {
                periodic.push(ms(started));
                periodic_own.push(own);
            }
            phases.push(
                &store.diagnostics(),
                actor.diagnostics(0, 0).history_wait_us.last_us,
                saved.light_writes > light_writes,
            );
        }
        let x_mm = (count % 5) as f64;
        let started = Instant::now();
        actor
            .decide_shot(
                t_us,
                view::SoundSource::Camera,
                super::tests::camera_aim(x_mm, 0.0),
                true,
            )
            .expect("shot");
        shot.push(ms(started));
        if [100, 300, 600, total].contains(&count) {
            let kept: usize = actor
                .shot_points
                .values()
                .map(|kept| {
                    kept.points.capacity() * std::mem::size_of::<oosst_core::trace::KeptPoint>()
                })
                .sum();
            let snapshot = serde_json::to_vec(&actor.snapshot).expect("json").len();
            let state = state_text(&mut actor).len();
            let engine_shots = actor.engine.as_ref().map_or(0, |engine| {
                engine.shots.capacity() * std::mem::size_of::<oosst_core::session::Shot>()
            });
            eprintln!(
                "load {count} shots: write after a change {}, periodic write {}, publish_state {}, shot {}",
                stats(&changed),
                stats(&periodic),
                stats(&publish),
                stats(&shot)
            );
            eprintln!(
                "actor work {count} shots: write after a change {}, periodic write {} (without the wait for the writer)",
                quantiles(&changed_own, 100, 0.95),
                quantiles(&periodic_own, 100, 0.95)
            );
            eprintln!(
                "bytes {count} shots: snapshot json {snapshot}, state {state}, shot_points {kept} ({} per shot), engine shots {engine_shots} (inline only), episodes {}, sound events {}",
                kept / count,
                actor.snapshot.episodes.len(),
                actor.snapshot.sound_events.len()
            );
            eprintln!("{}", state_fields(&mut actor, count));
            eprintln!(
                "samples {count} shots: camera sample {}, tick {}",
                quantiles(&work.sample, 2000, 0.99),
                quantiles(&work.tick, 240, 0.99)
            );
            eprintln!("{}", step_parts(&mut actor, &path, count));
            eprintln!("phases {count} shots: {}", phases.line());
            eprintln!("wal {count} shots: {}", wal_line(&store.diagnostics()));
        }
        if count % 100 == 0 {
            work.sample.clear();
            work.tick.clear();
        }
    }
    // NFR-REL-002 scenario "Actor work does not grow with the session"
    // (project owner, 2026-12-19): absolute limits at 900 shots for the
    // shot and for the work of the actor in the write after a change. The
    // disk time of the writer is printed, but it has no limit here (project
    // owner, 2026-12-22): the actor does not wait for it (ADR-025).
    if total >= 900 {
        let (shot_p50, changed_p50) = (p50_last(&shot), p50_last(&changed_own));
        assert!(shot_p50 <= 2.0, "shot p50 {shot_p50:.2} ms > 2 ms");
        assert!(
            changed_p50 <= 15.0,
            "actor work of a write after a change p50 {changed_p50:.2} ms > 15 ms"
        );
        assert_full_write_without_shot_list(&mut actor, &store, &writer, &path, &mut saved).await;
    }
    drop((writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// NFR-REL-002 scenario "A full write does not rewrite the shot list"
/// (`session-shots-from-rows` task 3.3): after a full write of the session,
/// the session row text is at most 25 % of the snapshot JSON, a full write
/// formats only the shot rows of the changed shots, and the stored
/// session reads as the snapshot of the actor.
async fn assert_full_write_without_shot_list(
    actor: &mut Actor,
    store: &history::HistoryStore,
    writer: &history::HistoryWriter,
    path: &Path,
    saved: &mut Saved,
) {
    commit_history(actor, Some(writer), saved)
        .await
        .expect("full write");
    let whole = serde_json::to_vec(&actor.snapshot).expect("json").len() as u64;
    let rest = store.diagnostics()["snapshot_json_bytes"]
        .as_u64()
        .expect("session text bytes");
    assert!(
        rest * 4 <= whole,
        "session text {rest} bytes > 25 % of the snapshot JSON {whole} bytes"
    );
    let mut changed = actor.snapshot.clone();
    let last = changed.shots.len() - 1;
    Arc::make_mut(&mut changed.shots[last]).x_mm += 0.5;
    let formats = history::shot_formats(
        path,
        &[&actor.snapshot, &actor.snapshot, &changed],
        &actor.storage_extra(),
    );
    assert_eq!(formats[1..], [0, 1], "shot rows of a full write");
    // `shot_formats` wrote the changed shot; write the snapshot again.
    history::full_row_rewrite(path, &actor.snapshot, &actor.storage_extra());
    let id = actor.snapshot.session_id.clone().expect("session id");
    let expected = serde_json::to_string(&actor.snapshot).expect("json");
    let mut read_ms = Vec::new();
    for form in ["new", "old"] {
        if form == "old" {
            // The form of schema 12: the session row has the shot list.
            Connection::open(path)
                .expect("library")
                .execute(
                    "UPDATE session SET snapshot_json=?1 WHERE id=?2",
                    rusqlite::params![expected, id],
                )
                .expect("old form");
        }
        let started = Instant::now();
        let stored = writer
            .stored_snapshot(id.clone())
            .await
            .expect("read")
            .expect("stored");
        read_ms.push(ms(started));
        let text = serde_json::to_string(&stored).expect("json");
        assert!(text == expected, "stored session, {form} form");
    }
    eprintln!(
        "read {} shots: session text {rest} of {whole} bytes, read_snapshot {:.2} ms (old form {:.2} ms)",
        actor.snapshot.shots.len(),
        read_ms[0],
        read_ms[1]
    );
}

/// FR-MET-002 (`live-metrics-consistency` task 1.2, Q-MET-5): after a
/// delete of shot 5 and then shot 6, `interval_s` of shot 6 is the time
/// from shot 4 to shot 6, live, in the History metrics read and in the
/// recompute job.
#[tokio::test]
async fn fr_met_002_fr_data_007_interval_after_a_deleted_shot() {
    let path = library("interval");
    let (store, writer) = history::HistoryStore::open(path.clone()).expect("database");
    let (mut actor, origin) = camera_actor();
    let mut saved = Saved::default();
    let mut t_us = 0;
    for count in 1..=6_u32 {
        // 8 s for each shot, the aim off the target for 1.6 s before the
        // shot (re-arm, FR-SHOT-004).
        for second in 0..8 {
            if second == 5 {
                feed_at(&mut actor, origin, t_us, t_us + 1_000_000, 1000.0);
            } else if second == 6 {
                feed_at(&mut actor, origin, t_us, t_us + 600_000, 1000.0);
                feed(&mut actor, origin, t_us + 600_000, t_us + 1_000_000);
            } else {
                feed(&mut actor, origin, t_us, t_us + 1_000_000);
            }
            t_us += 1_000_000;
            loop_write(&mut actor, &writer, &mut saved).await;
        }
        if count == 6 {
            let id = actor.snapshot.shots[4].id;
            actor
                .action("shot.delete", &json!({"shot_id": id}))
                .expect("delete");
        }
        actor
            .decide_shot(
                t_us,
                view::SoundSource::Camera,
                super::tests::camera_aim(f64::from(count % 3), 0.0),
                false,
            )
            .expect("shot");
    }
    settle(
        &mut actor,
        origin,
        &writer,
        &mut saved,
        t_us,
        t_us + 3_000_000,
    )
    .await;
    super::tests::act(&mut actor, "session.end").expect("end");
    commit_history(&mut actor, Some(&writer), &mut saved)
        .await
        .expect("full write");
    let id = actor.snapshot.session_id.clone().expect("session id");
    let shots = &actor.snapshot.shots;
    let expected = (shots[5].t_us - shots[3].t_us) as f64 / 1_000_000.0;
    let live = shots[5].metrics.as_ref().expect("metrics")["interval_s"].clone();
    assert_eq!(live, json!(expected), "live");
    let control_ms = actor.settings.metrics.control_time_ms;
    let read = store
        .session_metrics(&id, control_ms)
        .expect("read")
        .expect("session");
    assert_eq!(
        read["rows"][5]["metrics"]["interval_s"],
        json!(expected),
        "History read"
    );
    writer
        .recompute(id.clone(), control_ms)
        .await
        .expect("recompute");
    let connection = Connection::open(&path).expect("reader");
    let recomputed: f64 = connection
        .query_row(
            "SELECT m.value FROM shot_metric m JOIN shot s ON s.id=m.shot_id
             WHERE s.session_id=?1 AND s.number=6 AND m.key='interval_s'",
            [&id],
            |row| row.get(0),
        )
        .expect("stored interval");
    assert_eq!(recomputed, expected, "recompute job");
    drop((writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}
