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

fn library(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("folder");
    folder.join("oosst.db")
}

/// A recording camera session and its clock origin. The tests set the
/// session clock themselves (`feed`), so the samples have exact times.
fn camera_actor() -> (Actor, Instant) {
    let (events, _) = broadcast::channel(1 << 16);
    let mut actor = Actor::new(events);
    actor.recording = true;
    actor
        .new_session(spec("flush", &default_target(), "camera"))
        .expect("session");
    let origin = actor.clock_origin.expect("session clock");
    (actor, origin)
}

/// Valid camera samples at 250 fps at the target centre, after `from_us`
/// up to `to_us`. The aim does not leave the target, so no episode ends.
/// The session clock follows the samples; `camera_shot` clears the origin
/// for its manual clock, so `feed` sets it again.
fn feed(actor: &mut Actor, origin: Instant, from_us: i64, to_us: i64) {
    feed_at(actor, origin, from_us, to_us, 0.0);
}

/// As `feed`, with the aim at `x_mm` (1000 mm is off the target).
fn feed_at(actor: &mut Actor, origin: Instant, from_us: i64, to_us: i64, x_mm: f64) {
    actor.clock_origin = Some(origin);
    let mut t_us = from_us;
    while t_us + FRAME_US <= to_us {
        t_us += FRAME_US;
        actor.clock_us = actor.clock_us.max(t_us);
        actor.tick_engine();
        // The actor loop ticks at 30 Hz: episodes and follow-through.
        if (t_us / FRAME_US) % 8 == 0 {
            actor.tick();
        }
        let at = origin + Duration::from_micros(t_us.unsigned_abs());
        actor.camera_sample(camera::CameraSample {
            at,
            sample: camera::valid_test_sample((t_us / FRAME_US).unsigned_abs(), 48.0, 48.0, 20.0),
            aim: Some(oosst_core::AimPosition { x_mm, y_mm: 0.0 }),
            interpolated_join: false,
            provisional: false,
            raw_frame: None,
        });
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
async fn settle(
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
    drop((writer, store, actor));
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

fn ms(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.0
}

/// The write of the actor loop after a command or a tick: full after a
/// change, else periodic (light or full).
async fn loop_write(actor: &mut Actor, writer: &history::HistoryWriter, saved: &mut Saved) {
    if actor.dirty {
        commit_history(actor, Some(writer), saved).await
    } else {
        periodic_write(actor, Some(writer), saved).await
    }
    .expect("write");
}

/// Design D1 of `actor-flush-load`: the actor work and the heap parts of a
/// recording camera session at 250 fps with a shot every 8 s, at 100, 300,
/// 600 and 900 shots (`OOSST_LOAD_SHOTS` sets another last count). It
/// prints only. Run it in release mode on an idle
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
                feed_at(&mut actor, origin, t_us, t_us + 1_000_000, 1000.0);
            } else if second == 6 {
                feed_at(&mut actor, origin, t_us, t_us + 600_000, 1000.0);
                feed(&mut actor, origin, t_us + 600_000, t_us + 1_000_000);
            } else {
                feed(&mut actor, origin, t_us, t_us + 1_000_000);
            }
            t_us += 1_000_000;
            let started = Instant::now();
            actor.publish_state();
            publish.push(ms(started));
            let after_change = actor.dirty;
            let started = Instant::now();
            loop_write(&mut actor, &writer, &mut saved).await;
            if after_change {
                changed.push(ms(started));
            } else {
                periodic.push(ms(started));
            }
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
                .map(|points| {
                    points.capacity() * std::mem::size_of::<oosst_core::trace::TracePoint>()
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
                "bytes {count} shots: snapshot json {snapshot}, state {state}, shot_points {kept} ({} per shot), engine shots {engine_shots} (inline only), episodes {}, sound events {}",
                kept / count,
                actor.snapshot.episodes.len(),
                actor.snapshot.sound_events.len()
            );
            eprintln!("{}", state_fields(&mut actor, count));
        }
    }
    drop((writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}
