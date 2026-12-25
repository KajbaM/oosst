//! The reads of History in a large library (NFR-PERF-013): 500 sessions
//! with 60 shots each. The test is ignored: it writes about 3 GB. Run it in
//! the release build:
//!
//! ```text
//! cargo test --release -p oosst-station --bins -- --ignored --nocapture nfr_perf_013
//! ```
//!
//! `OOSST_LARGE_SESSIONS` and `OOSST_LARGE_SHOTS` change the size.

use super::tests::{cleanup, legacy_shot, point, snapshot, temp_path};
use super::*;
use crate::history::archive::OnConflict;
use crate::session_actor::view::{EpisodeView, SoundEventView};
use std::path::Path;

const EPISODE_US: i64 = 30_000_000;

fn size(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(default)
}

/// One training session: `shots` shots with 15 s of 100 Hz samples each, a
/// sound event with a snippet for each shot, and a rejected sound for each
/// second shot.
async fn first_session(writer: &HistoryWriter, shots: usize) {
    let features = json!({"peak": 0.5123, "rms": 0.1234, "crest": 4.153, "decay_ms": 12.34,
        "bands": (0..24).map(|band| f64::from(band) * 0.0123 + 0.001).collect::<Vec<_>>()});
    let mut running = snapshot("first", "running", Vec::new());
    let mut list = Vec::new();
    for index in 0..shots {
        let start = index as i64 * EPISODE_US;
        let points: Vec<_> = (0..1_500_i64)
            .map(|i| {
                let t_us = start + i * 10_000;
                let x_mm = libm::sin(t_us as f64 / 700_000.0) * 3.0 + (i % 7) as f64 * 0.013;
                point(t_us, x_mm, index as u64 * 1_500 + i as u64, start, i == 0)
            })
            .collect();
        let t_shot = start + 12_000_000;
        let tenths = 85 + (index % 24) as u16;
        list.push(ShotView {
            episode_start_us: start,
            episode_id: Some(index as u64),
            ..legacy_shot(index + 1, t_shot, 3.0 - (index % 24) as f64 * 0.1, tenths)
        });
        running.shots = list.iter().cloned().map(Arc::new).collect();
        running.elapsed_us = start + EPISODE_US;
        let episode: EpisodeView = serde_json::from_value(json!({
            "id": index, "t_start_us": start, "t_end_us": start + 15_000_000, "kind": "shot",
            "shot_ids": [index], "valid_samples": 1500, "end_reason": "target_lost",
            "preview": false}))
        .expect("episode");
        running.episodes.push(episode);
        let mut snippets = Vec::new();
        for (extra, accepted) in [(0, true), (1, false)] {
            if !accepted && index % 2 == 1 {
                continue;
            }
            let id = index as u64 * 2 + extra;
            let event: SoundEventView = serde_json::from_value(json!({
                "id": id, "t_us": t_shot + extra as i64 * 5_000_000, "source": "audio",
                "accepted": accepted, "reason": (!accepted).then_some("not_aiming"),
                "message": "shot recorded", "shot_id": accepted.then_some(index),
                "x_mm": 1.25, "y_mm": -1.5, "candidate_id": id, "features": features,
                "similarity": 0.93}))
            .expect("sound event");
            running.sound_events.push(event);
            snippets.push(SnippetAttachment {
                sound_event: id,
                candidate_id: id,
                accepted,
                t_us: t_shot,
                rate: 48_000,
                pcm: vec![7; 28_800],
            });
        }
        let request = SaveRequest {
            points,
            snippets,
            ..SaveRequest::new(running.clone())
        };
        writer.commit(request).await.expect("save");
    }
    running.status = "ended".into();
    writer.save(running, Vec::new()).await.expect("end");
    writer
        .recompute("first".into(), 1000)
        .await
        .expect("metrics");
}

/// Copies the first session until the library has `sessions` sessions, one
/// for each day.
async fn fill(path: &Path, writer: &HistoryWriter, sessions: usize) {
    let file = path.with_file_name("first.oosst");
    std::fs::write(
        &file,
        archive::export(path, "first", false).expect("export"),
    )
    .expect("file");
    let library = Connection::open(path).expect("library");
    library
        .execute("UPDATE session SET title='Changed'", [])
        .expect("title");
    for _ in 1..sessions {
        let answer = writer
            .import_session(file.clone(), "first".into(), OnConflict::Copy)
            .await
            .expect("copy");
        assert_eq!(answer["status"], "copied");
    }
    library
        .execute_batch(
            "UPDATE session SET started_utc=strftime('%Y-%m-%dT%H:%M:%fZ','2026-12-24',
                '-'||rowid||' days');",
        )
        .expect("dates");
    let _ = std::fs::remove_file(file);
}

/// The middle and the largest time of three runs of `read`, ms.
fn measure<T>(name: &str, mut read: impl FnMut() -> T) -> f64 {
    let mut times: Vec<f64> = (0..3)
        .map(|_| {
            let started = Instant::now();
            let _ = std::hint::black_box(read());
            started.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    eprintln!("| {name} | {:.1} | {:.1} |", times[1], times[2]);
    times[1]
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "large library; run it in the release build"]
async fn nfr_perf_013_history_reads_in_a_large_library() {
    let sessions = size("OOSST_LARGE_SESSIONS", 500);
    let shots = size("OOSST_LARGE_SHOTS", 60);
    let path = temp_path("large");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    first_session(&writer, shots).await;
    let started = Instant::now();
    fill(&path, &writer, sessions).await;
    eprintln!(
        "{sessions} sessions, {} shots, {:?} for the copies, {} MB",
        sessions * shots,
        started.elapsed(),
        std::fs::metadata(&path).expect("library").len() / 1_000_000
    );
    let id = Connection::open(&path)
        .expect("library")
        .query_row(
            "SELECT id FROM session ORDER BY rowid LIMIT 1 OFFSET ?1",
            [(sessions / 2) as i64],
            |row| row.get::<_, String>(0),
        )
        .expect("session");
    let id = id.as_str();
    eprintln!("| Read | Median, ms | Largest, ms |\n|---|---|---|");
    let list_ms = measure("history/sessions", || store.sessions().expect("list"));
    let progress_ms = measure("history/progress", || store.progress().expect("progress"));
    measure("sessions (page of 100)", || {
        store.list_sessions(&query::SessionFilter::default())
    });
    measure("sessions (text filter)", || {
        store.list_sessions(&query::SessionFilter {
            q: Some("nothing".into()),
            ..Default::default()
        })
    });
    measure("session count", || store.session_count());
    measure("history/sessions/{id}", || {
        store.session(id).expect("detail")
    });
    measure("sessions/{id} (metadata)", || {
        store.session_meta(id).expect("meta")
    });
    measure("history/sessions/{id}/metrics", || {
        store.session_metrics(id, 1000).expect("metrics")
    });
    measure("history/sessions/{id}/shots/60", || {
        store.shot_with_control(id, shots, 1000).expect("shot")
    });
    let numbers: Vec<usize> = (1..=shots).collect();
    measure("history/sessions/{id}/traces", || {
        store.traces(id, &numbers, 1000, 500).expect("traces")
    });
    for (name, rows) in [
        (
            "shots",
            query::Rows::Shots {
                include_deleted: false,
            },
        ),
        ("series", query::Rows::Series),
        ("phases", query::Rows::Phases),
        ("episodes", query::Rows::Episodes),
        ("sound-events", query::Rows::SoundEvents),
        ("audit", query::Rows::Audit),
        ("streams", query::Rows::Streams),
        ("annotations", query::Rows::Annotations),
    ] {
        measure(&format!("sessions/{{id}}/{name}"), || {
            store.session_rows(id, rows).expect("rows")
        });
    }
    measure("aim samples of 30 s", || {
        store.aim_records(id, 60_000_000, 90_000_000).expect("aim")
    });
    measure("export .oosst", || {
        archive::export(&path, id, false).expect("export")
    });
    measure("data page backups", || backups::list(&path));

    let started = Instant::now();
    let recomputed = writer.recompute(id.into(), 1000).await.expect("recompute");
    eprintln!(
        "| recompute of one session | {:.1} | |",
        started.elapsed().as_secs_f64() * 1000.0
    );
    assert_eq!(recomputed["shots"], shots);
    let started = Instant::now();
    writer.delete(id.into()).await.expect("delete");
    eprintln!(
        "| delete of one session | {:.1} | |",
        started.elapsed().as_secs_f64() * 1000.0
    );
    drop(writer);
    drop(store);
    let mut opened = Vec::new();
    for _ in 0..3 {
        let started = Instant::now();
        let (store, writer) = HistoryStore::open(path.clone()).expect("open");
        opened.push(started.elapsed().as_secs_f64() * 1000.0);
        writer.close().await.expect("close");
        drop((store, writer));
    }
    eprintln!("| start: open the library | {opened:.1?} | |");
    if !cfg!(debug_assertions) {
        assert!(list_ms <= 1000.0, "session list: {list_ms} ms");
        assert!(progress_ms <= 1000.0, "progress data: {progress_ms} ms");
    }
    if std::env::var_os("OOSST_LARGE_KEEP").is_none() {
        cleanup(&path);
    } else {
        eprintln!("{}", path.display());
    }
}
