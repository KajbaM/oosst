//! The actor work and the heap parts of a long session (NFR-REL-002,
//! OpenSpec change `actor-flush-load`, design D1). The ignored measurement
//! prints them at 100, 300, 600 and 900 shots.

use super::*;
use crate::session_api::default_target;
use std::path::PathBuf;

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
        .new_session(super::tests::spec("flush", &default_target(), "camera"))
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

fn ms(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.0
}

/// The write of the actor loop after a command or a tick: a full write,
/// after a change and each `storage.stream_flush_ms`.
async fn loop_write(actor: &mut Actor, writer: &history::HistoryWriter, saved: &mut Saved) {
    commit_history(actor, Some(writer), saved)
        .await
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
    let mut saved = Saved {
        snapshot: Snapshot::default(),
        engine: None,
    };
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
            let state = actor.snapshot.wire_value().to_string().len();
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
        }
    }
    drop((writer, store));
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}
