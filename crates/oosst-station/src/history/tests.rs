//! Library tests: migrations from the version-1 fixture (NFR-DATA-001),
//! rows, `aim.v1` chunks, snippets, recompute and fingerprints.

use super::*;
use crate::session_actor::view::{EpisodeKind, EpisodeView, SoundEventView, SoundSource};
use crate::{ShotView, Snapshot};
use oosst_core::{settings::Settings, trace::TracePoint, vision::EpisodeEndReason};
use rusqlite::params;
use std::sync::Arc;

/// The version-1 library that the first station release wrote: two
/// simulator sessions (one ended with an undo and a correction, one killed
/// while running).
const V1_FIXTURE: &[u8] = include_bytes!("../../../../testdata/storage/history-v1.db");

/// The version-2 library: the version-1 fixture migrated by the version-2
/// station, plus one session that the version-2 station recorded with
/// `aim.v1` chunks.
const V2_FIXTURE: &[u8] = include_bytes!("../../../../testdata/storage/history-v2.db");

pub(super) fn temp_path(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    folder.join("oosst.db")
}

pub(super) fn cleanup(path: &std::path::Path) {
    if let Some(folder) = path.parent() {
        let _ = std::fs::remove_dir_all(folder);
    }
}

fn count(connection: &Connection, sql: &str) -> i64 {
    connection
        .query_row(sql, [], |row| row.get(0))
        .expect("count")
}

pub(super) fn point(
    t_us: i64,
    x_mm: f64,
    seq: u64,
    episode_start_us: i64,
    break_before: bool,
) -> RecordedPoint {
    RecordedPoint {
        raw: None,
        episode_start_us,
        point: TracePoint {
            x_mm,
            y_mm: -x_mm,
            t_us,
            seq,
            break_before,
            interpolated_join: false,
        },
    }
}

pub(super) fn legacy_shot(number: usize, t_us: i64, x_mm: f64, score_tenths: u16) -> ShotView {
    serde_json::from_value(json!({
        "id": number - 1,
        "episode_start_us": 0,
        "t_us": t_us,
        "timing_approx": false,
        "number": number,
        "x_mm": x_mm,
        "y_mm": 0.0,
        "score_int": score_tenths / 10,
        "score_tenths": score_tenths,
        "inner_ten": score_tenths >= 104,
        "counted_int": score_tenths / 10,
        "counted_tenths": score_tenths,
    }))
    .expect("shot")
}

pub(super) fn snapshot(id: &str, status: &str, shots: Vec<ShotView>) -> Snapshot {
    Snapshot {
        session_id: Some(id.into()),
        status: status.into(),
        title: format!("Test {id}"),
        target_id: "issf_10m_air_pistol".into(),
        input_mode: "simulator".into(),
        elapsed_us: 2_000_000,
        shots: shots.into_iter().map(Arc::new).collect(),
        ..Default::default()
    }
}

#[test]
fn fr_data_001_history_refuses_unrelated_databases_without_modifying_them() {
    let path = temp_path("unrelated");
    let connection = Connection::open(&path).expect("database");
    connection
        .execute_batch("CREATE TABLE unrelated(value TEXT); INSERT INTO unrelated VALUES('keep');")
        .expect("fixture");
    assert!(matches!(HistoryStore::open(path.clone()),Err(error) if error.contains("unrelated")));
    let value: String = connection
        .query_row("SELECT value FROM unrelated", [], |row| row.get(0))
        .expect("preserved");
    assert_eq!(value, "keep");
    let version: u32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("version");
    assert_eq!(version, 0);
    drop(connection);
    cleanup(&path);
}

/// FR-DATA-007, docs/16 §6: at startup the writer recomputes the ended and
/// recovered sessions that another core version derived, and the stored
/// inputs of their shots stay the same.
#[test]
fn fr_data_007_startup_recomputes_sessions_of_another_core_version() {
    let path = temp_path("stale");
    std::fs::write(&path, V1_FIXTURE).expect("fixture");
    Connection::open(&path)
        .expect("v1")
        .execute("UPDATE session SET core_version='0.0.0-older'", [])
        .expect("core version");
    type Inputs = Vec<(String, i64, f64, f64, i64)>;
    let read_inputs = |c: &Connection| -> Inputs {
        c.prepare(
            "SELECT session_id,number,json_extract(snapshot_json,'$.x_mm'),
            json_extract(snapshot_json,'$.y_mm'),json_extract(snapshot_json,'$.t_us')
            FROM shot ORDER BY session_id,number",
        )
        .expect("query")
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .expect("rows")
        .collect::<Result<_, _>>()
        .expect("shots")
    };
    let before = read_inputs(&Connection::open(&path).expect("v1"));
    assert!(!before.is_empty());
    let (store, writer) = HistoryStore::open(path.clone()).expect("migrated");
    let c = Connection::open(&path).expect("v2");
    let stale = || {
        count(
            &c,
            &format!(
                "SELECT count(*) FROM session WHERE coalesce(computed_with,'')!='{}'",
                oosst_core::VERSION
            ),
        )
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while stale() > 0 && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(stale(), 0, "every session is stamped with the current core");
    assert_eq!(read_inputs(&c), before);
    drop(writer);
    drop(store);
    cleanup(&path);
}

#[test]
fn nfr_data_001_nfr_inst_004_nfr_usa_005_newer_schema_versions_are_refused_without_changes() {
    let path = temp_path("newer");
    std::fs::write(&path, V1_FIXTURE).expect("fixture");
    let connection = Connection::open(&path).expect("database");
    connection
        .pragma_update(None, "user_version", LATEST_VERSION + 1)
        .expect("version");
    drop(connection);
    let before = std::fs::read(&path).expect("bytes");
    let error = HistoryStore::open(path.clone()).err().expect("refused");
    assert!(error.contains("newer station"), "{error}");
    assert_eq!(std::fs::read(&path).expect("bytes"), before);
    cleanup(&path);
}

/// NFR-INST-008: an older station refuses a newer database with the
/// schema version of the database and the highest version that it reads,
/// and changes nothing. The upgrade with a backup has its own test
/// (`nfr_data_001_nfr_inst_003_nfr_inst_004_v1_fixture_migrates_to_v2_without_data_loss`).
#[test]
fn nfr_inst_008_newer_database_is_refused_with_both_schema_versions() {
    let path = temp_path("downgrade");
    std::fs::write(&path, V1_FIXTURE).expect("fixture");
    let connection = Connection::open(&path).expect("database");
    connection
        .pragma_update(None, "user_version", LATEST_VERSION + 1)
        .expect("version");
    drop(connection);
    let before = std::fs::read(&path).expect("bytes");
    let error = HistoryStore::open(path.clone()).err().expect("refused");
    assert_eq!(
        error,
        format!(
            "The history database has schema version {}; this station reads versions up to {LATEST_VERSION}. Install a newer station. No changes made",
            LATEST_VERSION + 1
        )
    );
    assert_eq!(std::fs::read(&path).expect("bytes"), before);
    cleanup(&path);
}

/// NFR-DATA-001, FR-DATA-001: the version-1 fixture of the first release
/// migrates to version 2 without data loss, and reads return what the
/// version-1 code returned.
#[tokio::test]
async fn nfr_data_001_nfr_inst_003_nfr_inst_004_v1_fixture_migrates_to_v2_without_data_loss() {
    let path = temp_path("migrate");
    std::fs::write(&path, V1_FIXTURE).expect("fixture");
    // The fixture was written by core 0.1.0. The writer recomputes sessions
    // of another core version in the background (docs/16 §6), and that
    // recompute would race with the reads below. This test checks the
    // migration only, so the copy names the current core version. The
    // startup recompute has its own test
    // (`fr_data_007_startup_recomputes_sessions_of_another_core_version`).
    Connection::open(&path)
        .expect("v1")
        .execute("UPDATE session SET core_version=?1", [oosst_core::VERSION])
        .expect("core version");
    type Rows3 = Vec<(String, String, String)>;
    type ShotRows = Vec<(String, i64, String)>;
    let (sessions_v1, shots_v1, samples_v1): (Rows3, ShotRows, i64) = {
        let c = Connection::open(&path).expect("v1");
        let sessions = c
            .prepare("SELECT id,status,snapshot_json FROM session ORDER BY id")
            .expect("query")
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .expect("rows")
            .collect::<Result<_, _>>()
            .expect("sessions");
        let shots = c
            .prepare("SELECT session_id,number,snapshot_json FROM shot ORDER BY session_id,number")
            .expect("query")
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .expect("rows")
            .collect::<Result<_, _>>()
            .expect("shots");
        (
            sessions,
            shots,
            count(&c, "SELECT count(*) FROM aim_sample"),
        )
    };
    assert_eq!(sessions_v1.len(), 2);
    assert!(!shots_v1.is_empty() && samples_v1 > 0);
    let (store, writer) = HistoryStore::open(path.clone()).expect("migrated");
    let c = Connection::open(&path).expect("v2");
    let version: u32 = c
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .expect("version");
    assert_eq!(version, LATEST_VERSION);
    assert_eq!(
        count(&c, "SELECT count(*) FROM schema_migration"),
        i64::from(LATEST_VERSION)
    );
    assert!(path
        .parent()
        .expect("folder")
        .join("backups/pre-migration-v1.db")
        .exists());
    assert_eq!(
        c.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .expect("check"),
        "ok"
    );
    assert_eq!(
        count(&c, "SELECT count(*) FROM pragma_foreign_key_check"),
        0
    );
    // Sessions and samples are kept; the killed session is recovered.
    assert_eq!(count(&c, "SELECT count(*) FROM session"), 2);
    assert_eq!(count(&c, "SELECT count(*) FROM aim_sample"), samples_v1);
    for (id, status, text) in &sessions_v1 {
        let (now_status, now_text): (String, String) = c
            .query_row(
                "SELECT status,snapshot_json FROM session WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .expect("session");
        let before: Value = serde_json::from_str(text).expect("json");
        // Version 13 keeps the shots in the shot rows (ADR-024): the read
        // gives the whole snapshot.
        let mut after =
            serde_json::to_value(stored::parse(&c, id, &now_text).expect("read")).expect("json");
        if status == "running" {
            assert_eq!(now_status, "recovered");
            after["status"] = before["status"].clone();
        } else {
            assert_eq!(&now_status, status);
        }
        // Recovery re-serialises the snapshot: new fields get defaults,
        // every stored value stays.
        let after = after.as_object().expect("object");
        for (key, value) in before.as_object().expect("object") {
            assert_eq!(after.get(key), Some(value), "{id}: {key} is unchanged");
        }
    }
    // Shots keep their JSON and get the docs/16 columns.
    for (session, number, text) in &shots_v1 {
        let (stored, score, x, id): (String, i64, f64, String) = c
            .query_row(
                "SELECT snapshot_json,score_tenths,x_mm,id FROM shot WHERE session_id=?1 AND number=?2",
                params![session, number],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .expect("shot");
        let view: Value = serde_json::from_str(text).expect("json");
        assert_eq!(serde_json::from_str::<Value>(&stored).expect("json"), view);
        assert_eq!(json!(score), view["score_tenths"]);
        assert_eq!(json!(x), view["x_mm"]);
        assert_eq!(
            uuid::Uuid::parse_str(&id).expect("uuid").get_version_num(),
            7
        );
    }
    // Snapshot-only data moved into rows.
    let snapshots: Vec<Snapshot> = sessions_v1
        .iter()
        .map(|(_, _, text)| serde_json::from_str(text).expect("snapshot"))
        .collect();
    let episodes: usize = snapshots.iter().map(|s| s.episodes.len()).sum();
    let events: usize = snapshots.iter().map(|s| s.sound_events.len()).sum();
    let audit: usize = snapshots
        .iter()
        .map(|s| s.audit.len() + s.corrections.len())
        .sum();
    let series: usize = snapshots
        .iter()
        .map(|s| s.summary.as_ref().map_or(0, |x| x.series.len()))
        .sum();
    let phases: usize = snapshots
        .iter()
        .map(|s| s.summary.as_ref().map_or(0, |x| x.phases.len()))
        .sum();
    assert!(episodes > 0 && events > 0 && audit > 0 && series > 0);
    assert_eq!(count(&c, "SELECT count(*) FROM episode") as usize, episodes);
    assert_eq!(
        count(&c, "SELECT count(*) FROM sound_event") as usize,
        events
    );
    assert_eq!(
        count(&c, "SELECT count(*) FROM audit_entry") as usize,
        audit
    );
    assert_eq!(count(&c, "SELECT count(*) FROM series") as usize, series);
    assert_eq!(count(&c, "SELECT count(*) FROM phase") as usize, phases);
    assert_eq!(
        count(&c, "SELECT count(*) FROM shot WHERE series_id IS NULL"),
        0
    );
    assert_eq!(count(&c, "SELECT count(*) FROM equipment_profile"), 1);
    // Reads of version-1 traces use the legacy table.
    let (ended, _, ended_text) = sessions_v1.iter().find(|s| s.1 == "ended").expect("ended");
    let ended_snapshot: Snapshot = serde_json::from_str(ended_text).expect("snapshot");
    let first = &ended_snapshot.shots[0];
    let replay = store
        .shot(ended, first.number)
        .expect("read")
        .expect("shot");
    let expected = count(
        &c,
        &format!(
            "SELECT count(*) FROM aim_sample WHERE session_id='{ended}' AND episode_start_us={} AND t_us<={}",
            first.episode_start_us,
            first.t_us + oosst_core::trace::post_shot_us()
        ),
    );
    assert_eq!(
        replay["points"].as_array().expect("points").len() as i64,
        expected
    );
    assert!(expected > 0);
    // A second open is a no-op.
    drop(store);
    drop(c);
    writer.close().await.expect("closed");
    let (again, writer) = HistoryStore::open(path.clone()).expect("reopen");
    assert_eq!(
        again
            .sessions()
            .expect("list")
            .as_array()
            .expect("list")
            .len(),
        2
    );
    drop(writer);
    drop(again);
    cleanup(&path);
}

/// FR-PRO-001, NFR-DATA-001: the version-2 fixture migrates to version 3.
/// The `shooter` table has the docs/16 §4.1 columns and every stored
/// session stays readable.
#[test]
fn fr_pro_001_shooter_table_migrates() {
    let path = temp_path("shooter-migrate");
    std::fs::write(&path, V2_FIXTURE).expect("fixture");
    let (sessions_v2, shots_v2, chunks_v2) = {
        let c = Connection::open(&path).expect("v2");
        let version: u32 = c
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .expect("version");
        assert_eq!(version, 2);
        (
            count(&c, "SELECT count(*) FROM session"),
            count(&c, "SELECT count(*) FROM shot"),
            count(&c, "SELECT count(*) FROM stream_chunk"),
        )
    };
    assert!(sessions_v2 > 0 && shots_v2 > 0 && chunks_v2 > 0);
    let (store, writer) = HistoryStore::open(path.clone()).expect("migrated");
    let c = Connection::open(&path).expect("v3");
    let version: u32 = c
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .expect("version");
    assert_eq!(version, LATEST_VERSION);
    assert_eq!(
        count(&c, "SELECT count(*) FROM schema_migration WHERE version=3"),
        1
    );
    assert!(path
        .parent()
        .expect("folder")
        .join("backups/pre-migration-v2.db")
        .exists());
    let columns: Vec<(String, String, bool)> = c
        .prepare("SELECT name,type,\"notnull\" FROM pragma_table_info('shooter') ORDER BY cid")
        .expect("query")
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .expect("rows")
        .collect::<Result<_, _>>()
        .expect("columns");
    let expected = [
        ("id", "TEXT", false),
        ("name", "TEXT", true),
        ("handedness", "TEXT", true),
        ("dominant_eye", "TEXT", true),
        ("birth_year", "INTEGER", false),
        ("notes", "TEXT", true),
        ("prefs_json", "TEXT", true),
        ("created_utc", "TEXT", true),
        ("archived", "INTEGER", true),
    ];
    assert_eq!(
        columns,
        expected
            .iter()
            .map(|(name, kind, required)| ((*name).to_owned(), (*kind).to_owned(), *required))
            .collect::<Vec<_>>()
    );
    assert_eq!(count(&c, "SELECT count(*) FROM shooter"), 0);
    // The CHECK constraint refuses a handedness that docs/16 does not list.
    assert!(c
        .execute(
            "INSERT INTO shooter(id,name,handedness,created_utc) VALUES('x','X','both','now')",
            [],
        )
        .is_err());
    assert_eq!(
        c.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .expect("check"),
        "ok"
    );
    assert_eq!(count(&c, "SELECT count(*) FROM session"), sessions_v2);
    assert_eq!(count(&c, "SELECT count(*) FROM shot"), shots_v2);
    assert_eq!(count(&c, "SELECT count(*) FROM stream_chunk"), chunks_v2);
    let replay = store.shot("v2-native", 1).expect("read").expect("shot");
    assert_eq!(replay["points"].as_array().expect("points").len(), 201);
    drop(writer);
    drop(store);
    drop(c);
    cleanup(&path);
}

#[tokio::test]
async fn fr_data_001_history_survives_reopen_with_shots_traces_and_analysis() {
    let path = temp_path("history");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let snapshot = snapshot(
        "saved-test",
        "running",
        vec![legacy_shot(1, 1_000_000, 1.0, 108)],
    );
    let points = (0..=200)
        .map(|index| {
            point(
                index * 10_000,
                index as f64 / 100.0,
                index as u64 + 1,
                0,
                index == 0,
            )
        })
        .collect();
    writer
        .save(snapshot.clone(), points)
        .await
        .expect("committed");
    assert_eq!(
        store.sessions().expect("list")[0]["analysis"]["total_tenths"],
        108
    );
    let replay = store.shot("saved-test", 1).expect("shot").expect("exists");
    assert_eq!(replay["points"].as_array().expect("points").len(), 201);
    assert_eq!(replay["analysis"]["pre_shot_coverage_pct"], 100.0);
    assert_eq!(replay["metrics"]["coverage_pct"], 100.0);
    assert_eq!(replay["timeline"].as_array().expect("timeline").len(), 201);
    assert_eq!(replay["shift"].as_array().expect("shift curve").len(), 111);
    let configured = store
        .shot_with_control("saved-test", 1, 500)
        .expect("metrics")
        .expect("shot");
    assert_eq!(configured["metrics"]["control_ms"], 500);
    let metrics = store
        .session_metrics("saved-test", 1000)
        .expect("metrics")
        .expect("session");
    assert_eq!(metrics["rows"].as_array().expect("rows").len(), 1);
    assert!(store.shot("saved-test", 2).expect("missing shot").is_none());
    // FR-CAL-014: a retroactive correction moves stored samples in scope.
    writer
        .save_with_shifts(
            snapshot.clone(),
            Vec::new(),
            vec![SampleShift {
                from_us: Some(1_000_000),
                dx_mm: 2.0,
                dy_mm: -1.0,
                applied_us: None,
            }],
        )
        .await
        .expect("shift committed");
    let shifted = store.shot("saved-test", 1).expect("shot").expect("exists");
    let x = |index: usize| shifted["points"][index]["x_mm"].as_f64().expect("x");
    let y = |index: usize| shifted["points"][index]["y_mm"].as_f64().expect("y");
    // Samples are f32 in storage (A8).
    assert!((x(99) - 0.99).abs() < 1e-6 && (y(99) + 0.99).abs() < 1e-6);
    assert!((x(100) - 3.0).abs() < 1e-6 && (y(100) + 2.0).abs() < 1e-6);
    writer.close().await.expect("closed");
    drop(store);
    let (reopened, writer) = HistoryStore::open(path.clone()).expect("reopen");
    let detail = reopened
        .session("saved-test")
        .expect("session")
        .expect("exists");
    assert_eq!(detail["snapshot"]["status"], "recovered");
    let replay = reopened
        .shot("saved-test", 1)
        .expect("shot")
        .expect("exists");
    assert_eq!(replay["points"].as_array().expect("points").len(), 201);
    drop(writer);
    drop(reopened);
    cleanup(&path);
}

/// FR-DATA-003, FR-DATA-002: samples are `aim.v1` chunks, zstd-compressed,
/// closed at the chunk target, at an episode boundary and at a pause. The
/// open chunk is committed at every save.
#[tokio::test]
async fn fr_data_003_samples_are_stored_as_aim_v1_chunks() {
    let path = temp_path("chunks");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let mut running = snapshot("chunks", "running", Vec::new());
    // 0.5 s of samples: the open chunk is already stored.
    let first: Vec<_> = (0..50)
        .map(|i| point(i * 10_000, 0.5, i as u64, 0, i == 0))
        .collect();
    writer.save(running.clone(), first).await.expect("first");
    let c = Connection::open(&path).expect("reader");
    let open: (i64, i64, String) = c
        .query_row("SELECT chunk_index,n,codec FROM stream_chunk", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .expect("open chunk");
    // The break before the first sample is one not-valid record.
    assert_eq!(open, (0, 51, "zstd".to_owned()));
    // 2.5 s more, a gap break at 1.2 s and a new episode at 2.0 s.
    let more: Vec<_> = (50..300)
        .map(|i| {
            let episode = if i >= 200 { 2_000_000 } else { 0 };
            point(i * 10_000, 0.5, i as u64, episode, i == 120 || i == 200)
        })
        .collect();
    writer.save(running.clone(), more).await.expect("second");
    let chunks: Vec<(i64, i64, i64, i64)> = c
        .prepare("SELECT chunk_index,t0_us,t1_us,n FROM stream_chunk ORDER BY chunk_index")
        .expect("query")
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .expect("rows")
        .collect::<Result<_, _>>()
        .expect("chunks");
    assert_eq!(chunks[0].1, 0);
    assert!(chunks.iter().all(|c| c.2 - c.1 < 1_000_000), "{chunks:?}");
    // The episode boundary starts a chunk.
    assert!(chunks.iter().any(|c| c.1 == 2_000_000), "{chunks:?}");
    assert_eq!(chunks.iter().map(|c| c.3).sum::<i64>(), 303);
    running.status = "paused".into();
    writer
        .save(running.clone(), Vec::new())
        .await
        .expect("pause");
    let stream: String = c
        .query_row("SELECT id FROM stream", [], |r| r.get(0))
        .expect("stream");
    let shot = ShotView {
        episode_start_us: 0,
        ..legacy_shot(1, 1_500_000, 0.5, 100)
    };
    let samples = super::aim::SampleReader::new(&c, "chunks").expect("reader");
    let points = super::read_points(&samples, &shot).expect("points");
    // Episode 0 through the follow-through (t ≤ 3.0 s) includes episode 2.
    assert_eq!(points.len(), 300);
    assert!(points[0].break_before && points[120].break_before && points[200].break_before);
    assert_eq!(points.iter().filter(|p| p.break_before).count(), 3);
    assert_eq!(points[299].seq, 299);
    // FR-REP-002: a promoted shot of an old session has the episode of the
    // previous shot, and its own samples do not exist. The trace of the
    // other shot is not shown.
    let trace_ends_us = points[299].t_us;
    let promoted = |t_us: i64| ShotView {
        episode_start_us: 0,
        ..legacy_shot(2, t_us, 0.5, 100)
    };
    let late = promoted(trace_ends_us + 1_000_001);
    assert!(super::read_points(&samples, &late)
        .expect("points")
        .is_empty());
    let near = promoted(trace_ends_us + 1_000_000);
    assert_eq!(
        super::read_points(&samples, &near).expect("points").len(),
        300
    );
    // REST chunks are uncompressed and length-prefixed.
    let body = store
        .stream_chunks("chunks", &stream, (Some(0), Some(500_000)), false)
        .expect("read")
        .expect("stream");
    let length = u32::from_le_bytes(body[0..4].try_into().expect("length")) as usize;
    let chunk = &body[4..4 + length];
    let decoded =
        <oosst_core::stream::AimRecord as oosst_core::stream::TimedCodec>::decode_chunk(chunk)
            .expect("plain chunk");
    assert_eq!(decoded.len() as i64, chunks[0].3);
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-DATA-003, A9: a camera sample keeps its detection confidence and its
/// method mask. A break marker has no detection. A sample without a camera
/// detection has full confidence and no method.
#[tokio::test]
async fn fr_data_003_aim_records_keep_the_confidence_and_the_methods() {
    let path = temp_path("confidence");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let points = (0..3)
        .map(|i| RecordedPoint {
            raw: (i < 2).then_some(super::RawPixels {
                u_px: 320.0,
                v_px: 240.0,
                r_px: 60.0,
                conf: 100 + i as u8,
                methods: 1 + 2 * i as u8,
                flags: 1,
                frame_seq: i as u64,
            }),
            ..point(i * 10_000, 0.5, i as u64, 0, i == 0)
        })
        .collect();
    writer
        .save(snapshot("confidence", "running", Vec::new()), points)
        .await
        .expect("save");
    let stream: String = Connection::open(&path)
        .expect("reader")
        .query_row("SELECT id FROM stream", [], |r| r.get(0))
        .expect("stream");
    let body = store
        .stream_chunks("confidence", &stream, (None, None), false)
        .expect("read")
        .expect("stream");
    let records =
        <oosst_core::stream::AimRecord as oosst_core::stream::TimedCodec>::decode_chunk(&body[4..])
            .expect("chunk");
    let stored: Vec<(u8, u8)> = records
        .iter()
        .map(|timed| (timed.record.conf_x255, timed.record.methods))
        .collect();
    assert_eq!(stored, [(0, 0), (100, 1), (101, 3), (255, 0)]);
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// docs/16 §4.3: phases, series, episodes, sound events and audit entries
/// are rows; snippets are attachments; a delete removes every row.
/// FR-SHOT-009: the snippet of a decision is an `audio_snippet` row.
#[tokio::test]
async fn fr_data_001_fr_shot_009_session_rows_follow_the_snapshot_and_cascade_on_delete() {
    let path = temp_path("rows");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let mut shot = legacy_shot(1, 1_000_000, 1.0, 108);
    shot.sound_event_id = Some(0);
    shot.episode_id = Some(7);
    let mut state = snapshot("rows", "ended", vec![shot]);
    state.episodes = vec![EpisodeView {
        id: 7,
        t_start_us: 0,
        t_end_us: 2_500_000,
        kind: EpisodeKind::Shot,
        shot_ids: vec![0],
        valid_samples: 100,
        end_reason: EpisodeEndReason::PostShot,
        preview: false,
    }];
    state.sound_events = vec![
        SoundEventView {
            id: 0,
            t_us: 1_000_000,
            source: SoundSource::Audio,
            accepted: true,
            reason: None,
            message: "shot recorded".into(),
            shot_id: Some(0),
            x_mm: Some(1.0),
            y_mm: Some(0.0),
            pos_approx: false,
            interp: None,
            promoted: false,
            t_onset_us: Some(990_000),
            av_offset_us: None,
            candidate_id: Some(41),
            features: Some(json!({"peak_db": -12.0})),
            similarity: Some(0.8),
            fire_kind: None,
            fire_mode: None,
            similarity_dry: None,
            similarity_live: None,
            envelope: None,
            gate_input: None,
            gate_reason: None,
        },
        SoundEventView {
            id: 1,
            t_us: 3_000_000,
            source: SoundSource::Audio,
            accepted: false,
            reason: Some("level".into()),
            message: "too quiet".into(),
            shot_id: None,
            x_mm: None,
            y_mm: None,
            pos_approx: false,
            interp: None,
            promoted: false,
            t_onset_us: Some(2_990_000),
            av_offset_us: None,
            candidate_id: Some(42),
            features: None,
            similarity: None,
            fire_kind: None,
            fire_mode: None,
            similarity_dry: None,
            similarity_live: None,
            envelope: None,
            gate_input: None,
            gate_reason: None,
        },
    ];
    let request = SaveRequest {
        snippets: vec![SnippetAttachment {
            sound_event: 1,
            candidate_id: 42,
            accepted: false,
            t_us: 2_990_000,
            rate: 48_000,
            pcm: vec![0, 100, -100, 0],
        }],
        ..SaveRequest::new(state.clone())
    };
    writer.commit(request).await.expect("saved");
    let c = Connection::open(&path).expect("reader");
    let shot_row: (Option<String>, Option<String>, String, i64) = c
        .query_row(
            "SELECT episode_id,sound_event_id,source,t_onset_us FROM shot",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .expect("shot");
    assert!(shot_row.0.is_some() && shot_row.1.is_some());
    assert_eq!((shot_row.2.as_str(), shot_row.3), ("audio", 990_000));
    let events = store
        .session_rows("rows", query::Rows::SoundEvents)
        .expect("events")
        .expect("session");
    assert_eq!(events[0]["decision"], "accepted");
    assert_eq!(events[0]["features"]["peak_db"], -12.0);
    assert!(events[0]["shot_id"].is_string());
    assert_eq!(events[1]["reason"], "level");
    let attachment = events[1]["snippet_attachment_id"]
        .as_str()
        .expect("snippet")
        .to_owned();
    let (mime, wav) = store
        .attachment("rows", &attachment)
        .expect("read")
        .expect("stored");
    assert_eq!(mime, "audio/wav");
    assert_eq!(&wav[0..4], b"RIFF");
    let row: (String, i64, String) = c
        .query_row("SELECT kind,t_us,meta_json FROM attachment", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .expect("one attachment");
    assert_eq!((row.0.as_str(), row.1), ("audio_snippet", 2_990_000));
    let meta: Value = serde_json::from_str(&row.2).expect("meta");
    assert_eq!(meta["rate_hz"], 48_000, "{meta}");
    let episodes = store
        .session_rows("rows", query::Rows::Episodes)
        .expect("episodes")
        .expect("session");
    assert_eq!(episodes[0]["quality"]["valid_samples"], 100);
    // Saving the same snapshot again keeps the snippet link.
    writer.save(state, Vec::new()).await.expect("again");
    assert_eq!(
        count(
            &c,
            "SELECT count(*) FROM sound_event WHERE snippet_attachment_id IS NOT NULL"
        ),
        1
    );
    let meta = store.session_meta("rows").expect("meta").expect("session");
    assert_eq!(meta["counts"]["attachments"], 1);
    assert!(meta["ended_utc"].is_string());
    writer.delete("rows".into()).await.expect("deleted");
    for table in [
        "session",
        "shot",
        "shot_metric",
        "episode",
        "sound_event",
        "attachment",
        "series",
        "phase",
        "audit_entry",
    ] {
        assert_eq!(
            count(&c, &format!("SELECT count(*) FROM {table}")),
            0,
            "{table}"
        );
    }
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-SCO-006: the metrics, the correction and the target of a stored
/// session use its effective projectile, and the recompute job agrees.
#[tokio::test]
async fn fr_sco_006_a_stored_session_uses_its_effective_projectile() {
    let path = temp_path("projectile");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let mut hold = Vec::new();
    for (id, projectile_mm) in [("default", None), ("wide", Some(5.6))] {
        // The hold at 8.3 mm scores 9 with 4.5 mm and 10 with 5.6 mm.
        let mut state = snapshot(id, "ended", vec![legacy_shot(1, 1_000_000, 8.3, 90)]);
        state.projectile_mm = projectile_mm;
        let points = (0..=150)
            .map(|i| point(i * 10_000, 8.3, i as u64, 0, i == 0))
            .collect();
        writer.save(state, points).await.expect("saved");
        writer.recompute(id.into(), 750).await.expect("recomputed");
        let detail = store.session(id).expect("read").expect("session");
        assert_eq!(
            detail["target"]["default_projectile_diameter_mm"],
            projectile_mm.unwrap_or(4.5)
        );
        let read = store.session_metrics(id, 750).expect("read").expect("rows");
        let stored = &detail["snapshot"]["shots"][0];
        hold.push((stored["score_int"].as_i64(), stored["metrics"].clone()));
        assert_eq!(stored["metrics"], read["rows"][0]["metrics"], "{id}");
    }
    assert_eq!((hold[0].0, hold[1].0), (Some(9), Some(10)));
    assert_ne!(hold[0].1, hold[1].1, "the hold metrics use the projectile");
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-DATA-007: the recompute job re-derives scores, counted values,
/// totals and metrics from stored data and stamps `computed_with`.
#[tokio::test]
async fn fr_data_007_fr_sco_009_recompute_rederives_scores_totals_and_metrics() {
    let path = temp_path("recompute");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    // A stored score that the current core computes differently.
    let mut state = snapshot(
        "recompute",
        "running",
        vec![legacy_shot(1, 1_000_000, 0.0, 50)],
    );
    state.summary = Some(serde_json::from_value(json!({
        "by_kind": {"practice": {"shots": 1, "total_int": 5, "total_tenths": 50, "inner_tens": 0, "out_of_window": 0}},
        "phases": [], "series": [], "ring_counts": {}, "best_match_series": null, "worst_match_series": null,
        "deleted_shots": 0, "unscored_shots": 0, "out_of_window_shots": 0, "rejected": {},
        "active_us": 2000000, "paused_us": 0, "issf_conform": true, "nonconformities": []
    })).expect("summary"));
    let points = (0..=150)
        .map(|i| point(i * 10_000, 0.0, i as u64, 0, i == 0))
        .collect();
    writer.save(state.clone(), points).await.expect("saved");
    assert!(writer
        .recompute("recompute".into(), 1000)
        .await
        .expect_err("active")
        .contains("active"));
    assert!(writer
        .recompute("missing".into(), 1000)
        .await
        .expect_err("missing")
        .contains("not found"));
    state.status = "ended".into();
    writer.save(state, Vec::new()).await.expect("ended");
    let result = writer
        .recompute("recompute".into(), 750)
        .await
        .expect("recomputed");
    assert_eq!(result["changed_shots"], json!([1]));
    assert_eq!(result["computed_with"], oosst_core::VERSION);
    let detail = store.session("recompute").expect("read").expect("session");
    let shot = &detail["snapshot"]["shots"][0];
    assert_eq!(
        (shot["score_tenths"].clone(), shot["counted_tenths"].clone()),
        (json!(109), json!(109))
    );
    assert_eq!(shot["metrics"]["control_ms"], 750);
    assert_eq!(
        detail["snapshot"]["summary"]["by_kind"]["practice"]["total_tenths"],
        109
    );
    let c = Connection::open(&path).expect("reader");
    assert!(count(&c, "SELECT count(*) FROM shot_metric") > 0);
    assert_eq!(count(&c, "SELECT score_tenths FROM shot"), 109);
    assert_eq!(
        count(
            &c,
            "SELECT count(*) FROM audit_entry WHERE action='rescore'"
        ),
        1
    );
    // A second run changes nothing (deterministic, A15).
    let again = writer
        .recompute("recompute".into(), 750)
        .await
        .expect("again");
    assert_eq!(again["changed_shots"], json!([]));
    let after = store.session("recompute").expect("read").expect("session");
    assert_eq!(after["snapshot"]["shots"], detail["snapshot"]["shots"]);
    drop(writer);
    drop(store);
    cleanup(&path);
}

#[tokio::test]
async fn fr_ses_005_excluded_status_is_stored_with_audit_and_totals() {
    let path = temp_path("exclude");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let mut state = snapshot(
        "exclude",
        "ended",
        vec![
            legacy_shot(1, 1_000_000, 0.0, 104),
            legacy_shot(2, 2_000_000, 1.0, 95),
        ],
    );
    state.summary = Some(serde_json::from_value(json!({
        "by_kind": {"practice": {"shots": 2, "total_int": 19, "total_tenths": 199, "inner_tens": 1, "out_of_window": 0}},
        "phases": [], "series": [], "ring_counts": {}, "best_match_series": null, "worst_match_series": null,
        "deleted_shots": 0, "unscored_shots": 0, "out_of_window_shots": 0, "rejected": {},
        "active_us": 2000000, "paused_us": 0, "issf_conform": true, "nonconformities": []
    })).expect("summary"));
    writer.save(state, Vec::new()).await.expect("saved");
    let exclude = |excluded| exclusion::ShotExclusion {
        shot_number: 2,
        excluded,
    };
    let result = writer
        .exclude_shot("exclude".into(), exclude(true))
        .await
        .expect("excluded");
    assert_eq!(result["status"], "excluded");
    let detail = store.session("exclude").expect("read").expect("session");
    let snapshot = &detail["snapshot"];
    assert_eq!(snapshot["shots"].as_array().map(Vec::len), Some(2));
    assert_eq!(snapshot["shots"][1]["status"], "excluded");
    assert_eq!(snapshot["shots"][1]["counted_tenths"], 0);
    let practice = &snapshot["summary"]["by_kind"]["practice"];
    assert_eq!(
        (practice["shots"].clone(), practice["total_tenths"].clone()),
        (json!(1), json!(104))
    );
    assert_eq!(snapshot["summary"]["excluded_shots"], 1);
    let c = Connection::open(&path).expect("reader");
    let row: (String, i64) = c
        .query_row(
            "SELECT status,counted_tenths FROM shot WHERE number=2",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .expect("shot row");
    assert_eq!(row, ("excluded".to_owned(), 0));
    assert!(writer
        .exclude_shot("exclude".into(), exclude(true))
        .await
        .expect_err("twice")
        .starts_with("Invalid"));
    writer
        .exclude_shot("exclude".into(), exclude(false))
        .await
        .expect("included");
    let detail = store.session("exclude").expect("read").expect("session");
    assert_eq!(detail["snapshot"]["shots"][1]["counted_tenths"], 95);
    assert_eq!(
        detail["snapshot"]["summary"]["by_kind"]["practice"]["total_tenths"],
        199
    );
    let actions: Vec<String> = c
        .prepare("SELECT action FROM audit_entry ORDER BY ref")
        .expect("audit")
        .query_map([], |r| r.get(0))
        .expect("rows")
        .collect::<Result<_, _>>()
        .expect("actions");
    assert_eq!(actions, vec!["exclude", "include"]);
    assert!(writer
        .exclude_shot("missing".into(), exclude(true))
        .await
        .expect_err("missing")
        .contains("not found"));
    drop(writer);
    drop(store);
    cleanup(&path);
}

#[tokio::test]
async fn fr_shot_005_fingerprints_are_stored_in_the_default_equipment_profile() {
    let path = temp_path("prints");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    assert_eq!(store.fingerprints().expect("empty"), json!({}));
    let prints = json!({"air": {"terms": [], "version": 1}});
    writer
        .save_fingerprints(prints.clone())
        .await
        .expect("stored");
    assert_eq!(store.fingerprints().expect("read"), prints);
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-SES-002: a cancelled or discarded session is deleted while its aim
/// chunk is open; the next session still records.
#[tokio::test]
async fn fr_ses_002_deleting_the_recording_session_keeps_the_writer_usable() {
    let path = temp_path("delete-open");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let points = |offset: i64| -> Vec<RecordedPoint> {
        (0..20)
            .map(|i| point(offset + i * 10_000, 0.1, i as u64, offset, i == 0))
            .collect()
    };
    writer
        .save(snapshot("first", "running", Vec::new()), points(0))
        .await
        .expect("first");
    writer.delete("first".into()).await.expect("deleted");
    writer
        .save(snapshot("second", "running", Vec::new()), points(0))
        .await
        .expect("second session records");
    let c = Connection::open(&path).expect("reader");
    assert_eq!(count(&c, "SELECT count(*) FROM stream"), 1);
    assert_eq!(count(&c, "SELECT sum(n) FROM stream_chunk"), 21);
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// The calibration rows of a migrated library: (equipment, target,
/// version reason, version params) per profile, ordered by target and
/// equipment.
fn calibration_rows(c: &Connection) -> Vec<(String, String, String, Value)> {
    c.prepare(
        "SELECT p.equipment_id,p.target_id,v.reason,v.params_json FROM calibration_profile p
        JOIN calibration_version v ON v.id=p.current_version_id ORDER BY p.target_id,p.equipment_id",
    )
    .expect("query")
    .query_map([], |r| {
        Ok((
            r.get(0)?,
            r.get(1)?,
            r.get(2)?,
            serde_json::from_str(&r.get::<_, String>(3)?).expect("params"),
        ))
    })
    .expect("rows")
    .collect::<Result<_, _>>()
    .expect("calibration rows")
}

/// Checks that each session has its profile and one version-zero event,
/// and that its shots and `aim.*` chunks carry that version.
fn assert_sessions_resolve_to_version_zero(c: &Connection) {
    assert_eq!(
        count(
            c,
            "SELECT count(*) FROM session WHERE calibration_profile_id IS NULL"
        ),
        0
    );
    assert_eq!(
        count(
            c,
            "SELECT count(*) FROM session s WHERE (SELECT count(*) FROM calibration_event e
            JOIN calibration_profile p ON p.current_version_id=e.version_id
            WHERE e.session_id=s.id AND e.t_us=0 AND p.id=s.calibration_profile_id)!=1"
        ),
        0
    );
    assert_eq!(
        count(
            c,
            "SELECT count(*) FROM shot t JOIN session s ON s.id=t.session_id
            JOIN calibration_profile p ON p.id=s.calibration_profile_id
            WHERE t.calib_version_id IS NOT p.current_version_id"
        ),
        0
    );
    assert_eq!(
        count(
            c,
            "SELECT count(*) FROM stream_chunk k JOIN stream m ON m.id=k.stream_id
            JOIN session s ON s.id=m.session_id JOIN calibration_profile p ON p.id=s.calibration_profile_id
            WHERE m.kind LIKE 'aim.%' AND k.calib_version_id IS NOT p.current_version_id"
        ),
        0
    );
}

/// FR-DATA-001, FR-CAL-015, NFR-DATA-001: version 5 adds the calibration
/// tables. Each equipment × target pair of the stored sessions gets one
/// profile with an `import` version zero, from the newest session settings
/// of the pair. Tested on the version-2 fixture and on a version-4 library.
#[test]
fn fr_data_001_calibration_tables_migrate_from_previous_version() {
    let defaults =
        serde_json::to_value(oosst_core::geometry::CalibrationParams::default()).expect("defaults");
    // The version-2 fixture: all sessions use the default equipment.
    let path = temp_path("calibration-v2");
    std::fs::write(&path, V2_FIXTURE).expect("fixture");
    let (store, writer) = HistoryStore::open(path.clone()).expect("migrated");
    let c = Connection::open(&path).expect("v5");
    assert_eq!(
        count(&c, "SELECT count(*) FROM schema_migration WHERE version=5"),
        1
    );
    let default_id: String = c
        .query_row(
            "SELECT id FROM equipment_profile ORDER BY created_utc,id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .expect("default equipment");
    let rows = calibration_rows(&c);
    let pairs: Vec<(&str, &str)> = rows
        .iter()
        .map(|(e, t, _, _)| (e.as_str(), t.as_str()))
        .collect();
    assert_eq!(
        pairs,
        [
            (default_id.as_str(), "issf_10m_air_pistol"),
            (default_id.as_str(), "issf_10m_air_rifle")
        ]
    );
    for (_, _, reason, params) in &rows {
        assert_eq!(reason, "import");
        assert_eq!(params, &defaults);
    }
    assert_eq!(
        count(
            &c,
            "SELECT count(*) FROM calibration_version WHERE parent_id IS NOT NULL"
        ),
        0
    );
    assert_sessions_resolve_to_version_zero(&c);
    assert_eq!(
        c.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .expect("check"),
        "ok"
    );
    drop((store, writer, c));
    cleanup(&path);

    // A version-4 library with a second equipment profile and stored
    // calibration settings in the newest pistol session.
    let path = temp_path("calibration-v4");
    std::fs::write(&path, V2_FIXTURE).expect("fixture");
    {
        let mut c = Connection::open(&path).expect("v2");
        schema::migrate_to(&mut c, &path, 2, 4).expect("v4");
        c.execute_batch(
            "INSERT INTO equipment_profile(id,name,gun_type,created_utc,updated_utc)
                VALUES('rifle-kit','Rifle','air_rifle','2026-11-09T12:00:00.000Z','2026-11-09T12:00:00.000Z');
            UPDATE session SET equipment_id='rifle-kit' WHERE target_id='issf_10m_air_rifle';
            UPDATE session SET settings_json=json_set(settings_json,
                '$.av_offset_us',12000,'$.calibration.zero_mm',json('[1.5,-0.5]'),
                '$.calibration.scale_mode','locked','$.calibration.scale_locked_px_per_mm',2.5,
                '$.calibration.roll_deg',1.25,'$.orientation.mirror_h',json('true'))
                WHERE id='v2-native';",
        )
        .expect("v4 data");
    }
    let (store, writer) = HistoryStore::open(path.clone()).expect("migrated");
    let c = Connection::open(&path).expect("v5");
    assert!(path
        .parent()
        .expect("folder")
        .join("backups/pre-migration-v4.db")
        .exists());
    let rows = calibration_rows(&c);
    assert_eq!(rows.len(), 2);
    let (equipment, target, _, pistol) = &rows[0];
    assert_eq!(
        (equipment.as_str(), target.as_str()),
        (default_id.as_str(), "issf_10m_air_pistol")
    );
    assert_eq!(pistol["av_offset_us"], 12000);
    assert_eq!(pistol["zero_mm"], json!([1.5, -0.5]));
    assert_eq!(pistol["scale"]["mode"], "locked");
    assert_eq!(pistol["scale"]["s_locked"], 2.5);
    assert_eq!(pistol["roll_deg"], 1.25);
    assert_eq!(pistol["orientation"]["mirror_h"], true);
    let (equipment, target, _, rifle) = &rows[1];
    assert_eq!(
        (equipment.as_str(), target.as_str()),
        ("rifle-kit", "issf_10m_air_rifle")
    );
    assert_eq!(rifle, &defaults);
    assert_sessions_resolve_to_version_zero(&c);
    // Versions are immutable.
    assert!(c
        .execute("UPDATE calibration_version SET reason='manual'", [])
        .is_err());
    drop((store, writer, c));
    cleanup(&path);
}

/// FR-SHOT-008, A12: the migration to version 6 gives the stored shots the
/// interpolation record keys, with `null` because no record exists.
#[test]
fn fr_shot_008_migration_adds_interpolation_record_keys() {
    let path = temp_path("interp-migrate");
    std::fs::write(&path, V2_FIXTURE).expect("fixture");
    let (store, writer) = HistoryStore::open(path.clone()).expect("migrated");
    let c = Connection::open(&path).expect("v6");
    let shots = count(&c, "SELECT count(*) FROM shot");
    assert!(shots > 0);
    assert_eq!(
        count(
            &c,
            "SELECT count(*) FROM shot WHERE json_type(interp_json,'$.seq_a')='null'
            AND json_type(interp_json,'$.seq_b')='null' AND json_type(interp_json,'$.weight')='null'
            AND json_type(interp_json,'$.pos_approx') IN ('true','false')"
        ),
        shots
    );
    assert_eq!(
        count(&c, "SELECT count(*) FROM schema_migration WHERE version=6"),
        1
    );
    drop((store, writer, c));
    cleanup(&path);
}

/// FR-NET-003, A12: the migration to version 7 adds `paired_client`
/// (docs/16 §4.5). The table holds the SHA-256 of each client token and
/// refuses the role `owner`.
#[test]
fn fr_net_003_paired_client_migration() {
    let path = temp_path("paired-client-migrate");
    let mut c = Connection::open(&path).expect("v6");
    schema::migrate_to(&mut c, &path, 0, 6).expect("v6");
    // Version 8 and later add other tables; this test checks step 7.
    schema::migrate_to(&mut c, &path, 6, 7).expect("v7");
    drop(c);
    let c = Connection::open(&path).expect("v7");
    let version: u32 = c
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("version");
    assert_eq!(version, 7);
    const { assert!(LATEST_VERSION >= 7) };
    assert_eq!(
        count(&c, "SELECT count(*) FROM schema_migration WHERE version=7"),
        1
    );
    assert!(path
        .parent()
        .expect("folder")
        .join("backups/pre-migration-v6.db")
        .exists());
    let columns: Vec<String> = c
        .prepare("SELECT name FROM pragma_table_info('paired_client') ORDER BY cid")
        .expect("columns")
        .query_map([], |row| row.get(0))
        .expect("columns")
        .collect::<Result<_, _>>()
        .expect("columns");
    assert_eq!(
        columns,
        [
            "client_id",
            "client_name",
            "role",
            "token_hash",
            "created_utc",
            "last_seen_utc"
        ]
    );
    let insert = |id: &str, role: &str, hash: &[u8]| {
        c.execute(
            "INSERT INTO paired_client VALUES(?1,'Tablet',?2,?3,'2026-11-13T00:00:00.000Z','2026-11-13T00:00:00.000Z')",
            params![id, role, hash],
        )
    };
    assert!(insert("a", "coach", &[1; 32]).is_ok());
    assert!(insert("b", "viewer", &[2; 32]).is_ok());
    // Never `owner`, only a 32-byte hash, and one row for each hash.
    assert!(insert("c", "owner", &[3; 32]).is_err());
    assert!(insert("d", "coach", &[4; 16]).is_err());
    assert!(insert("e", "viewer", &[1; 32]).is_err());
    drop(c);
    cleanup(&path);
}

/// FR-NET-003, A12, Q-PI-4: the migration to version 12 lets
/// `paired_client` hold the role `owner` of a claimed owner client, and
/// keeps the stored clients.
#[test]
fn fr_net_003_paired_client_owner_migration() {
    let path = temp_path("paired-owner-migrate");
    let mut c = Connection::open(&path).expect("v11");
    schema::migrate_to(&mut c, &path, 0, 11).expect("v11");
    c.execute(
        "INSERT INTO paired_client VALUES('a','Tablet','coach',?1,'2026-11-13T00:00:00.000Z','2026-11-14T00:00:00.000Z')",
        params![[1u8; 32].as_slice()],
    )
    .expect("coach row");
    schema::migrate_to(&mut c, &path, 11, 12).expect("v12");
    drop(c);
    let c = Connection::open(&path).expect("v12");
    const { assert!(LATEST_VERSION >= 12) };
    assert_eq!(
        count(&c, "SELECT count(*) FROM schema_migration WHERE version=12"),
        1
    );
    let kept: (String, String, Vec<u8>, String) = c
        .query_row(
            "SELECT client_name, role, token_hash, last_seen_utc FROM paired_client WHERE client_id='a'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .expect("kept row");
    assert_eq!(
        kept,
        (
            "Tablet".to_owned(),
            "coach".to_owned(),
            vec![1; 32],
            "2026-11-14T00:00:00.000Z".to_owned()
        )
    );
    let insert = |id: &str, role: &str, hash: &[u8]| {
        c.execute(
            "INSERT INTO paired_client VALUES(?1,'Phone',?2,?3,'2026-12-20T00:00:00.000Z','2026-12-20T00:00:00.000Z')",
            params![id, role, hash],
        )
    };
    assert!(insert("o", "owner", &[2; 32]).is_ok());
    // Other roles, a short hash and a used hash are still refused.
    assert!(insert("x", "admin", &[3; 32]).is_err());
    assert!(insert("y", "viewer", &[4; 16]).is_err());
    assert!(insert("z", "viewer", &[1; 32]).is_err());
    drop(c);
    cleanup(&path);
}

/// FR-MOD-005, A12: the migration to version 8 adds `mode_preset`
/// (docs/16 §4.2). The table holds only `custom` and `imported` presets;
/// the built-in presets stay in the application bundle.
#[test]
fn fr_mod_005_mode_preset_migration() {
    let path = temp_path("mode-preset-migrate");
    let mut c = Connection::open(&path).expect("v7");
    schema::migrate_to(&mut c, &path, 0, 7).expect("v7");
    // Version 9 and later add other tables; this test checks step 8.
    schema::migrate_to(&mut c, &path, 7, 8).expect("v8");
    drop(c);
    let c = Connection::open(&path).expect("v8");
    let version: u32 = c
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("version");
    assert_eq!(version, 8);
    const { assert!(LATEST_VERSION >= 8) };
    assert_eq!(
        count(&c, "SELECT count(*) FROM schema_migration WHERE version=8"),
        1
    );
    assert!(path
        .parent()
        .expect("folder")
        .join("backups/pre-migration-v7.db")
        .exists());
    let columns: Vec<(String, String, bool)> = c
        .prepare("SELECT name,type,\"notnull\" FROM pragma_table_info('mode_preset') ORDER BY cid")
        .expect("columns")
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("columns")
        .collect::<Result<_, _>>()
        .expect("columns");
    let expected = [
        ("id", "TEXT", false),
        ("name", "TEXT", true),
        ("source", "TEXT", true),
        ("json", "TEXT", true),
        ("created_utc", "TEXT", true),
        ("updated_utc", "TEXT", true),
    ];
    assert_eq!(
        columns,
        expected
            .iter()
            .map(|(name, kind, required)| ((*name).to_owned(), (*kind).to_owned(), *required))
            .collect::<Vec<_>>()
    );
    let insert = |id: &str, source: &str| {
        c.execute(
            "INSERT INTO mode_preset VALUES(?1,'Mine',?2,'{}','2026-11-17T00:00:00.000Z','2026-11-17T00:00:00.000Z')",
            params![id, source],
        )
    };
    assert!(insert("custom_a", "custom").is_ok());
    assert!(insert("custom_b", "imported").is_ok());
    assert!(insert("custom_c", "builtin").is_err());
    assert!(insert("custom_a", "custom").is_err());
    drop(c);
    cleanup(&path);
}

/// FR-COACH-005, A12: the migration to version 9 adds `annotation`
/// (docs/16 §4.3). The author role is `shooter`, `coach` or `viewer`. The
/// annotations of a session go with the session.
#[test]
fn fr_coach_005_annotation_migration() {
    let path = temp_path("annotation-migrate");
    let mut c = Connection::open(&path).expect("v8");
    schema::migrate_to(&mut c, &path, 0, 8).expect("v8");
    drop(c);
    let (store, writer) = HistoryStore::open(path.clone()).expect("migrated");
    let c = Connection::open(&path).expect("v9");
    let version: u32 = c
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("version");
    // The store migrates to the latest version, through version 9.
    assert_eq!(version, LATEST_VERSION);
    assert_eq!(
        count(&c, "SELECT count(*) FROM schema_migration WHERE version=9"),
        1
    );
    assert!(path
        .parent()
        .expect("folder")
        .join("backups/pre-migration-v8.db")
        .exists());
    let columns: Vec<(String, String, bool)> = c
        .prepare("SELECT name,type,\"notnull\" FROM pragma_table_info('annotation') ORDER BY cid")
        .expect("columns")
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("columns")
        .collect::<Result<_, _>>()
        .expect("columns");
    let expected = [
        ("id", "TEXT", false),
        ("session_id", "TEXT", true),
        ("shot_id", "TEXT", false),
        ("t_us", "INTEGER", false),
        ("author_role", "TEXT", true),
        ("client_name", "TEXT", true),
        ("text", "TEXT", true),
        ("created_utc", "TEXT", true),
    ];
    assert_eq!(
        columns,
        expected
            .iter()
            .map(|(name, kind, required)| ((*name).to_owned(), (*kind).to_owned(), *required))
            .collect::<Vec<_>>()
    );
    c.execute_batch(
        "PRAGMA foreign_keys=ON;
        INSERT INTO session(id,title,target_id,input_mode,status,duration_us,snapshot_json,target_json,core_version)
        VALUES('s1','Notes','issf_10m_air_rifle','simulator','ended',0,'{}','{}','test');",
    )
    .expect("session");
    let insert = |id: &str, role: &str| {
        c.execute(
            "INSERT INTO annotation VALUES(?1,'s1',NULL,5,?2,'Coach iPad','flinch','2026-11-18T00:00:00.000Z')",
            params![id, role],
        )
    };
    assert!(insert("a1", "shooter").is_ok());
    assert!(insert("a2", "coach").is_ok());
    assert!(insert("a3", "viewer").is_ok());
    assert!(insert("a4", "owner").is_err());
    assert!(insert("a1", "coach").is_err());
    c.execute("DELETE FROM session WHERE id='s1'", [])
        .expect("delete");
    assert_eq!(count(&c, "SELECT count(*) FROM annotation"), 0);
    drop((store, writer, c));
    cleanup(&path);
}

/// FR-REP-001: the History list has the discipline and the session mode
/// (preset) of each session, so the scope filters can use them.
#[tokio::test]
async fn fr_rep_001_session_list_has_discipline_and_mode() {
    let path = temp_path("rep-001-scope");
    let (store, writer) = HistoryStore::open(path.clone()).expect("open");
    let mut match_session = snapshot("scope-match", "ended", Vec::new());
    match_session.discipline_id = Some("issf_10m_air_pistol_men".into());
    match_session.preset_id = Some("match_60".into());
    match_session.preset_name = Some("Match 60".into());
    writer.save(match_session, Vec::new()).await.expect("match");
    writer
        .save(snapshot("scope-free", "ended", Vec::new()), Vec::new())
        .await
        .expect("free");
    let sessions = store.sessions().expect("list");
    let rows: std::collections::BTreeMap<&str, &Value> = sessions
        .as_array()
        .expect("list")
        .iter()
        .map(|row| (row["id"].as_str().expect("id"), row))
        .collect();
    assert_eq!(
        rows["scope-match"]["discipline_id"],
        "issf_10m_air_pistol_men"
    );
    assert_eq!(rows["scope-match"]["preset_id"], "match_60");
    assert_eq!(rows["scope-match"]["preset_name"], "Match 60");
    assert_eq!(rows["scope-free"]["discipline_id"], Value::Null);
    assert_eq!(rows["scope-free"]["preset_id"], Value::Null);
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-MET-008: the episode rows have the docs/11 §3.1 hold metrics of a
/// stored non-shot episode, over its last C ms and its whole duration.
#[tokio::test]
async fn fr_met_008_episodes_api_returns_hold_metrics() {
    let path = temp_path("episode-metrics");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let mut state = snapshot("episode-metrics", "ended", Vec::new());
    let episode = |id, t_start_us, t_end_us, kind| EpisodeView {
        id,
        t_start_us,
        t_end_us,
        kind,
        shot_ids: Vec::new(),
        valid_samples: 100,
        end_reason: EpisodeEndReason::PostShot,
        preview: false,
    };
    state.episodes = vec![
        episode(1, 0, 1_000_000, EpisodeKind::Shot),
        episode(2, 2_000_000, 5_000_000, EpisodeKind::NonShot),
    ];
    // Episode 1: stationary. Episode 2: a circle of radius 2 mm for 2 s,
    // then of radius 1 mm for 1 s (docs/11 §7 MV15).
    let mut points: Vec<RecordedPoint> = (0..=100)
        .map(|i| point(i * 10_000, 0.0, i as u64, 0, i == 0))
        .collect();
    points.extend((0..=300).map(|i| {
        let t_us = 2_000_000 + i * 10_000;
        let radius = if i < 200 { 2.0 } else { 1.0 };
        let angle = i as f64 / 100.0 * std::f64::consts::TAU;
        let mut recorded = point(t_us, 0.0, 1000 + i as u64, 2_000_000, i == 0);
        recorded.point.x_mm = radius * libm::cos(angle);
        recorded.point.y_mm = radius * libm::sin(angle);
        recorded
    }));
    writer.save(state, points).await.expect("saved");
    let rows = store
        .session_rows("episode-metrics", query::Rows::Episodes)
        .expect("episodes")
        .expect("session");
    assert_eq!(rows[0]["metrics"], serde_json::Value::Null);
    let metrics = &rows[1]["metrics"];
    assert_eq!(metrics["duration_s"], 3.0);
    let mr = |part: &str| metrics[part]["hold_mr_mm"].as_f64().expect("hold_mr_mm");
    assert!((mr("last") - 1.0).abs() <= 0.01, "{}", mr("last"));
    assert!((mr("whole") - 1.667).abs() <= 0.01, "{}", mr("whole"));
    assert!((mr("steadiest") - 1.0).abs() <= 0.01, "{metrics}");
    assert_eq!(metrics["control_ms"], 1000);
    assert!(metrics["whole"]["hold_ellipse_area_mm2"].is_number());
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// Stationary at the centre up to 0.6 s, then 10 mm/s along x (y = −x);
/// the shot at 1.0 s. S2 is 14.14 mm/s over 250 ms and 11.31 mm/s over
/// 500 ms.
fn metric_settings_session(id: &str) -> (Snapshot, Vec<RecordedPoint>) {
    let state = snapshot(id, "ended", vec![legacy_shot(1, 1_000_000, 4.0, 50)]);
    let points = (0..=150)
        .map(|i| {
            let t = i * 10_000;
            let x = (t - 600_000).max(0) as f64 / 100_000.0;
            point(t, x, i as u64, 0, i == 0)
        })
        .collect();
    (state, points)
}

fn s2(rows: &serde_json::Value) -> f64 {
    rows["rows"][0]["metrics"]["s2_mm_s"].as_f64().expect("s2")
}

/// FR-MET-002: History and the recompute job use the `metrics.*` values of
/// the stored session settings and the requested control time.
#[tokio::test]
async fn fr_met_002_history_uses_stored_metric_settings() {
    let path = temp_path("metric-settings");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let (state, points) = metric_settings_session("metric-settings");
    let mut settings = Settings::default();
    settings.metrics.s2_window_ms = 500;
    let request = SaveRequest {
        points,
        settings: Arc::new(settings),
        ..SaveRequest::new(state)
    };
    writer.commit(request).await.expect("saved");
    let rows = store
        .session_metrics("metric-settings", 2000)
        .expect("read")
        .expect("session");
    assert_eq!(rows["control_ms"], 2000);
    assert!((s2(&rows) - 11.31).abs() < 0.2, "{}", s2(&rows));
    writer
        .recompute("metric-settings".into(), 2000)
        .await
        .expect("recomputed");
    let detail = store
        .session("metric-settings")
        .expect("read")
        .expect("session");
    let shot = &detail["snapshot"]["shots"][0]["metrics"];
    assert_eq!(shot["control_ms"], 2000);
    assert!(
        (shot["s2_mm_s"].as_f64().expect("s2") - 11.31).abs() < 0.2,
        "{shot}"
    );
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-MET-002: a session without stored settings uses the schema defaults.
#[tokio::test]
async fn fr_met_002_missing_settings_json_uses_defaults() {
    let path = temp_path("metric-defaults");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let (state, points) = metric_settings_session("metric-defaults");
    let mut settings = Settings::default();
    settings.metrics.s2_window_ms = 500;
    let request = SaveRequest {
        points,
        settings: Arc::new(settings),
        ..SaveRequest::new(state)
    };
    writer.commit(request).await.expect("saved");
    Connection::open(&path)
        .expect("writer")
        .execute("UPDATE session SET settings_json=NULL", [])
        .expect("cleared");
    let rows = store
        .session_metrics("metric-defaults", 1000)
        .expect("read")
        .expect("session");
    assert!((s2(&rows) - 14.14).abs() < 0.2, "{}", s2(&rows));
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-REP-003: the shot detail has the audio envelope of the shot window in
/// 10 ms buckets (dBFS) and the sound decisions in the window.
#[tokio::test]
async fn fr_rep_003_shot_detail_has_audio_envelope_and_events() {
    use oosst_core::stream::{AudioEnvRecord, Timed};
    let path = temp_path("shot-audio");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let mut state = snapshot(
        "shot-audio",
        "ended",
        vec![legacy_shot(1, 1_000_000, 0.0, 100)],
    );
    let event = |id, t_us: i64, accepted: bool, reason: Option<&str>| SoundEventView {
        id,
        t_us,
        source: SoundSource::Audio,
        accepted,
        reason: reason.map(str::to_owned),
        message: String::new(),
        shot_id: accepted.then_some(0),
        x_mm: None,
        y_mm: None,
        pos_approx: false,
        interp: None,
        promoted: false,
        t_onset_us: Some(t_us - 5_000),
        av_offset_us: None,
        candidate_id: None,
        features: None,
        similarity: None,
        fire_kind: None,
        fire_mode: None,
        similarity_dry: None,
        similarity_live: None,
        envelope: None,
        gate_input: None,
        gate_reason: None,
    };
    state.sound_events = vec![
        event(0, 1_000_000, true, None),
        event(1, 1_200_000, false, Some("level")),
        // Outside the window (after the post-shot window).
        event(2, 9_000_000, false, Some("level")),
    ];
    let points = (0..=160)
        .map(|i| point(i * 10_000, 0.0, i as u64, 0, i == 0))
        .collect();
    let mut request = SaveRequest {
        points,
        ..SaveRequest::new(state)
    };
    // 1 kHz envelope over 3 s; full scale at 1.0 s.
    request.streams.audio_env = (0..3000)
        .map(|i: i64| Timed {
            t_us: i * 1000,
            record: AudioEnvRecord {
                level: if i == 1000 { u16::MAX } else { 655 },
            },
        })
        .collect();
    writer.commit(request).await.expect("saved");
    let detail = store.shot("shot-audio", 1).expect("read").expect("shot");
    let audio = &detail["audio"];
    let envelope = audio["envelope"].as_array().expect("envelope");
    let window_ms = (1_000_000 + oosst_core::trace::post_shot_us()) / 1000;
    assert!(
        envelope.len() as i64 <= window_ms / 10 + 1,
        "{}",
        envelope.len()
    );
    let level_at = |t_us: i64| {
        envelope
            .iter()
            .find(|p| p["t_us"].as_i64() == Some(t_us))
            .and_then(|p| p["level_dbfs"].as_f64())
            .expect("bucket")
    };
    assert!(level_at(1_000_000).abs() < 1e-9);
    assert!((level_at(500_000) + 40.0).abs() < 0.1);
    let events = audio["events"].as_array().expect("events");
    assert_eq!(events.len(), 2, "{events:?}");
    assert_eq!(events[0]["decision"], "accepted");
    assert_eq!(events[1]["reason"], "level");
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-REP-003: without an audio envelope stream the shot detail has
/// `audio` = `null`.
#[tokio::test]
async fn fr_rep_003_shot_detail_without_audio() {
    let path = temp_path("shot-no-audio");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let state = snapshot(
        "shot-no-audio",
        "ended",
        vec![legacy_shot(1, 1_000_000, 0.0, 100)],
    );
    let points = (0..=160)
        .map(|i| point(i * 10_000, 0.0, i as u64, 0, i == 0))
        .collect();
    writer.save(state, points).await.expect("saved");
    let detail = store.shot("shot-no-audio", 1).expect("read").expect("shot");
    assert!(detail.get("audio").is_some(), "{detail}");
    assert_eq!(detail["audio"], serde_json::Value::Null);
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-REP-004, FR-PAR-004: the traces of several shots, each in a window
/// around its shot time.
#[tokio::test]
async fn fr_rep_004_traces_route_returns_windowed_traces() {
    let path = temp_path("traces");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let state = snapshot(
        "traces",
        "ended",
        vec![
            legacy_shot(1, 1_000_000, 0.5, 100),
            legacy_shot(2, 2_000_000, 1.0, 100),
        ],
    );
    let points = (0..=300)
        .map(|i| point(i * 10_000, 0.5, i as u64, 0, i == 0))
        .collect();
    writer.save(state, points).await.expect("saved");
    let traces = store
        .traces("traces", &[2, 1], 300, 200)
        .expect("read")
        .expect("session");
    let list = traces["traces"].as_array().expect("traces");
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["number"], 2);
    assert_eq!(list[0]["x_mm"], 1.0);
    let times: Vec<i64> = list[0]["points"]
        .as_array()
        .expect("points")
        .iter()
        .map(|p| p["t_us"].as_i64().expect("t"))
        .collect();
    assert_eq!(times.first(), Some(&1_700_000));
    assert_eq!(times.last(), Some(&2_200_000));
    assert_eq!(times.len(), 51);
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-REP-004: an unknown shot is an error; an unknown session is `None`.
#[tokio::test]
async fn fr_rep_004_traces_route_rejects_unknown_and_too_many() {
    let path = temp_path("traces-unknown");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let state = snapshot(
        "traces-unknown",
        "ended",
        vec![legacy_shot(1, 1_000_000, 0.5, 100)],
    );
    writer.save(state, Vec::new()).await.expect("saved");
    let error = store
        .traces("traces-unknown", &[1, 9], 1000, 500)
        .expect_err("unknown shot");
    assert!(error.contains("not found"), "{error}");
    assert!(store
        .traces("missing", &[1], 1000, 500)
        .expect("read")
        .is_none());
    assert!(super::traces_query_error(&[1; 201], 1000, 500).is_some());
    assert!(super::traces_query_error(&[1], 10_001, 500).is_some());
    assert!(super::traces_query_error(&[], 1000, 500).is_some());
    assert!(super::traces_query_error(&[1, 2], 1000, 500).is_none());
    drop(writer);
    drop(store);
    cleanup(&path);
}

fn episode_session(id: &str) -> (Snapshot, Vec<RecordedPoint>) {
    let mut state = snapshot(id, "ended", vec![legacy_shot(1, 1_000_000, 0.0, 100)]);
    let episode = |id, t_start_us, t_end_us, kind| EpisodeView {
        id,
        t_start_us,
        t_end_us,
        kind,
        shot_ids: Vec::new(),
        valid_samples: 100,
        end_reason: EpisodeEndReason::PostShot,
        preview: false,
    };
    state.episodes = vec![
        episode(1, 0, 1_500_000, EpisodeKind::Shot),
        episode(2, 2_000_000, 4_000_000, EpisodeKind::NonShot),
    ];
    let mut points: Vec<RecordedPoint> = (0..=150)
        .map(|i| point(i * 10_000, 0.0, i as u64, 0, i == 0))
        .collect();
    points.extend((0..=200).map(|i| {
        point(
            2_000_000 + i * 10_000,
            0.5,
            1000 + i as u64,
            2_000_000,
            i == 0,
        )
    }));
    (state, points)
}

/// FR-REP-005: the episode route returns the samples and the metrics of a
/// stored non-shot episode.
#[tokio::test]
async fn fr_rep_005_episode_route_returns_points_and_metrics() {
    let path = temp_path("episode-route");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let (state, points) = episode_session("episode-route");
    writer.save(state, points).await.expect("saved");
    let detail = store
        .episode("episode-route", 2)
        .expect("read")
        .expect("episode");
    assert_eq!(detail["episode"]["number"], 2);
    assert_eq!(detail["points"].as_array().map(Vec::len), Some(201));
    assert_eq!(detail["metrics"]["duration_s"], 2.0);
    assert!(detail["metrics"]["last"]["hold_mr_mm"].is_number());
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-REP-005: a shot episode and an unknown episode are not found.
#[tokio::test]
async fn fr_rep_005_episode_route_refuses_shot_and_unknown_episodes() {
    let path = temp_path("episode-refuse");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let (state, points) = episode_session("episode-refuse");
    writer.save(state, points).await.expect("saved");
    assert!(store.episode("episode-refuse", 1).expect("read").is_none());
    assert!(store.episode("episode-refuse", 9).expect("read").is_none());
    assert!(store.episode("missing", 2).expect("read").is_none());
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// Two shots; shot 1 is an audio shot. The aim moves along x at 2 mm/s, so
/// a later shot time gives another position.
fn delay_session(id: &str, status: &str) -> (Snapshot, Vec<RecordedPoint>) {
    let mut audio = legacy_shot(1, 1_000_000, 2.0, 50);
    audio.source = Some("audio".into());
    let camera = legacy_shot(2, 2_000_000, 4.0, 50);
    let state = snapshot(id, status, vec![audio, camera]);
    let points = (0..=250)
        .map(|i| {
            let mut recorded = point(i * 10_000, 0.0, i as u64, 0, i == 0);
            recorded.point.x_mm = i as f64 * 0.02;
            recorded.point.y_mm = 0.0;
            recorded
        })
        .collect();
    (state, points)
}

/// FR-PAR-014: a delay change moves the audio shots, takes their position
/// from the stored samples, rescores them and stores the delay.
#[tokio::test]
async fn fr_par_014_delay_change_moves_audio_shots_and_rescores() {
    let path = temp_path("delay");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let (state, points) = delay_session("delay", "ended");
    writer.save(state, points).await.expect("saved");
    let result = writer
        .shot_delay("delay".into(), 20_000, None)
        .await
        .expect("delay");
    assert_eq!(result["delay_us"], 20_000);
    assert_eq!(result["moved"], serde_json::json!([1]));
    assert_eq!(result["skipped"], serde_json::json!([2]));
    let detail = store.session("delay").expect("read").expect("session");
    let shot = &detail["snapshot"]["shots"][0];
    assert_eq!(shot["t_us"], 1_020_000);
    assert!(
        (shot["x_mm"].as_f64().expect("x") - 2.04).abs() < 1e-6,
        "{shot}"
    );
    // Without a fire kind the delay applies to both fire kinds.
    assert_eq!(
        detail["snapshot"]["shot_delays_us"],
        serde_json::json!({"dry": 20_000, "live": 20_000})
    );
    assert_eq!(detail["snapshot"]["shots"][1]["t_us"], 2_000_000);
    let c = Connection::open(&path).expect("reader");
    // The shot row has the new time too.
    assert_eq!(count(&c, "SELECT min(t_shot_us) FROM shot"), 1_020_000);
    assert!(
        count(
            &c,
            "SELECT count(*) FROM audit_entry WHERE action='rescore'"
        ) >= 1
    );
    // A second change uses the stored delay as the old value.
    let again = writer
        .shot_delay("delay".into(), 0, None)
        .await
        .expect("back");
    assert_eq!(again["moved"], serde_json::json!([1]));
    let detail = store.session("delay").expect("read").expect("session");
    assert_eq!(detail["snapshot"]["shots"][0]["t_us"], 1_000_000);
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-PAR-014: each shot keeps its own old delay. A shot without a sample
/// at the new time stays, and the next change moves it by the difference to
/// the delay that its time has, with and without a stored onset.
#[tokio::test]
async fn fr_par_014_a_skipped_shot_keeps_its_own_delay() {
    for onset in [true, false] {
        let path = temp_path("delay-skipped");
        let (store, writer) = HistoryStore::open(path.clone()).expect("database");
        let (mut state, points) = delay_session("delay", "ended");
        // The trace ends at 2.5 s, so the shot at 2.495 s has no sample 15 ms
        // later. It still has one 5 ms earlier.
        let mut late = (*state.shots[0]).clone();
        (late.id, late.number, late.t_us) = (2, 3, 2_495_000);
        state.shots.push(Arc::new(late));
        if onset {
            for shot in state.shots.iter_mut().map(Arc::make_mut) {
                shot.t_onset_us = Some(shot.t_us - 14_000);
                shot.av_offset_us = Some(14_000);
            }
        }
        writer.save(state, points).await.expect("saved");
        let times = || -> Vec<i64> {
            let detail = store.session("delay").expect("read").expect("session");
            let shots = detail["snapshot"]["shots"].as_array().expect("shots");
            shots
                .iter()
                .map(|s| s["t_us"].as_i64().expect("t"))
                .collect()
        };
        let set = |delay_us| writer.shot_delay("delay".into(), delay_us, None);
        let result = set(15_000).await.expect("delay");
        assert_eq!(result["skipped"], serde_json::json!([2, 3]), "{result}");
        assert_eq!(times(), [1_015_000, 2_000_000, 2_495_000]);
        // Back to 0: the skipped shot has the delay 0 already.
        let result = set(0).await.expect("back");
        assert_eq!(result["moved"], serde_json::json!([1]), "{result}");
        assert_eq!(times(), [1_000_000, 2_000_000, 2_495_000], "onset {onset}");
        set(-5_000).await.expect("earlier");
        assert_eq!(times(), [995_000, 2_000_000, 2_490_000], "onset {onset}");
        drop((store, writer));
        cleanup(&path);
    }
}

/// FR-SHOT-008, docs/09 §7 step 5: the shot row has the time, the onset
/// and the A/V offset of the shot. A later write follows a new shot time,
/// and keeps the onset and the offset when the session state no longer has
/// them.
#[tokio::test]
async fn fr_shot_008_shot_row_keeps_the_onset_and_the_av_offset() {
    let path = temp_path("shot-times");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let row = |c: &Connection| -> (i64, i64, i64) {
        c.query_row(
            "SELECT t_shot_us,t_onset_us,av_offset_us FROM shot",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("shot row")
    };
    let shot = ShotView {
        source: Some("audio".into()),
        t_onset_us: Some(1_485_000),
        av_offset_us: Some(14_000),
        ..legacy_shot(1, 1_500_000, 0.5, 100)
    };
    let state = |shot: ShotView| snapshot("shot-times", "running", vec![shot]);
    writer
        .save(state(shot.clone()), Vec::new())
        .await
        .expect("save");
    let c = Connection::open(&path).expect("reader");
    assert_eq!(row(&c), (1_500_000, 1_485_000, 14_000));
    let moved = ShotView {
        t_us: 1_502_000,
        t_onset_us: None,
        av_offset_us: None,
        ..shot
    };
    writer.save(state(moved), Vec::new()).await.expect("save");
    assert_eq!(row(&c), (1_502_000, 1_485_000, 14_000));
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-PAR-014: a shot without a stored sample at the new time is skipped.
#[tokio::test]
async fn fr_par_014_skips_shots_without_onset_or_samples() {
    let path = temp_path("delay-skip");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let (mut state, points) = delay_session("delay-skip", "ended");
    // The last stored sample is at 2.5 s: 2.49 s + 20 ms has no sample.
    Arc::make_mut(&mut state.shots[0]).t_us = 2_490_000;
    writer.save(state, points).await.expect("saved");
    let result = writer
        .shot_delay("delay-skip".into(), 20_000, None)
        .await
        .expect("delay");
    assert_eq!(result["moved"], serde_json::json!([]));
    assert_eq!(result["skipped"], serde_json::json!([1, 2]));
    let detail = store.session("delay-skip").expect("read").expect("session");
    assert_eq!(detail["snapshot"]["shots"][0]["t_us"], 2_490_000);
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-PAR-014: an active session is refused.
#[tokio::test]
async fn fr_par_014_refuses_active_session_and_range() {
    let path = temp_path("delay-active");
    let (_store, writer) = HistoryStore::open(path.clone()).expect("database");
    let (state, points) = delay_session("delay-active", "running");
    writer.save(state, points).await.expect("saved");
    let error = writer
        .shot_delay(
            "delay-active".into(),
            1000,
            Some(oosst_core::audio::FireKind::Live),
        )
        .await
        .expect_err("active");
    assert!(error.contains("active"), "{error}");
    assert!(super::delay::delay_error(20_001).is_some());
    assert!(super::delay::delay_error(-20_000).is_none());
    drop(writer);
    cleanup(&path);
}

/// FR-HIST-002: the progress route gives one entry per session with the
/// mean of each stored shot metric of the valid shots.
#[tokio::test]
async fn fr_hist_002_progress_route_entries() {
    let path = temp_path("progress");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    for (id, values) in [("progress-a", [4.0, 6.0]), ("progress-b", [8.0, 10.0])] {
        let mut shots = vec![
            legacy_shot(1, 1_000_000, 0.0, 104),
            legacy_shot(2, 2_000_000, 1.0, 98),
        ];
        for (index, (shot, value)) in shots.iter_mut().zip(values).enumerate() {
            shot.metrics = Some(json!({
                "aiming_time_s": value, "control_ms": 1000,
                "dir_deg": ([350.0, 20.0][index]), "rel_dir_deg": ([0.0, 180.0][index]),
            }));
        }
        let mut state = snapshot(id, "ended", shots);
        state.shooter_id = Some("ana".into());
        state.fire_mode = Some(oosst_core::audio::SessionFireMode::Dry);
        writer.save(state, Vec::new()).await.expect("saved");
    }
    let entries = store.progress().expect("progress");
    let list = entries.as_array().expect("entries");
    assert_eq!(list.len(), 2);
    let a = list.iter().find(|e| e["id"] == "progress-a").expect("a");
    assert_eq!(a["shots"], 2);
    assert_eq!(a["total_tenths"], 202);
    assert_eq!(a["shooter_id"], "ana");
    assert_eq!(a["fire_mode"], "dry");
    assert_eq!(a["metrics"]["aiming_time_s"], 5.0);
    // The mean direction; opposite directions have none (docs/11 §4).
    let direction = a["metrics"]["dir_deg"].as_f64().expect("dir_deg");
    assert!((direction - 5.0).abs() < 1e-9, "{direction}");
    assert!(a["metrics"]["rel_dir_deg"].is_null(), "{}", a["metrics"]);
    assert!(a["date"].as_str().is_some_and(|d| d.len() == 10));
    // FR-HIST-004 "Progress route": the start time of the session.
    let started = a["started_utc"].as_str().expect("started_utc");
    assert!(
        started.starts_with(a["date"].as_str().unwrap_or("-")),
        "{started}"
    );
    assert!(started.ends_with('Z') && started.contains('T'), "{started}");
    assert_eq!(a["complete"], true);
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-HIST-001: the session list has the shooter and the fire mode.
#[tokio::test]
async fn fr_hist_001_session_list_has_shooter_and_fire_mode() {
    let path = temp_path("list-shooter");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let mut state = snapshot(
        "list-shooter",
        "ended",
        vec![legacy_shot(1, 1_000_000, 0.0, 100)],
    );
    state.shooter_id = Some("ana".into());
    state.fire_mode = Some(oosst_core::audio::SessionFireMode::Air);
    writer.save(state, Vec::new()).await.expect("saved");
    let sessions = store.sessions().expect("list");
    assert_eq!(sessions[0]["shooter_id"], "ana");
    assert_eq!(sessions[0]["fire_mode"], "air");
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-SCO-008, A12: the migration to version 10 adds `target_definition`
/// (docs/16 §4.2). The version starts at 1; a custom target id is unique.
#[test]
fn fr_sco_008_target_definition_migration() {
    let path = temp_path("target-migrate");
    let mut c = Connection::open(&path).expect("v9");
    schema::migrate_to(&mut c, &path, 0, 9).expect("v9");
    drop(c);
    let (_store, _writer) = HistoryStore::open(path.clone()).expect("migrated");
    let c = Connection::open(&path).expect("v10");
    assert_eq!(
        count(&c, "SELECT count(*) FROM schema_migration WHERE version=10"),
        1
    );
    let insert = |id: &str, version: i64| {
        c.execute(
            "INSERT INTO target_definition(id,name,json,version,created_utc,updated_utc)
             VALUES(?1,'Club','{}',?2,'2026-11-21T00:00:00Z','2026-11-21T00:00:00Z')",
            params![id, version],
        )
    };
    assert!(insert("custom_a", 1).is_ok());
    assert!(insert("custom_b", 0).is_err());
    assert!(insert("custom_a", 2).is_err());
    drop(c);
    cleanup(&path);
}

/// NFR-PERF-007 (docs/05): a stored 90-minute session opens in Replay in
/// 2 s or less: the session detail, the shot rows with their metrics and
/// the trace of the first shot. The session has 100 Hz samples for
/// 90 minutes and 60 shots, one per 90 s episode.
#[tokio::test]
async fn nfr_perf_007_ninety_minute_session_opens_within_two_seconds() {
    let path = temp_path("ninety");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    const EPISODE_US: i64 = 90_000_000;
    let mut shots = Vec::new();
    let mut running = snapshot("ninety", "running", Vec::new());
    for episode in 0..60_i64 {
        let start = episode * EPISODE_US;
        let points: Vec<_> = (0..9_000_i64)
            .map(|i| {
                let t_us = start + i * 10_000;
                let x_mm = libm::sin(t_us as f64 / 700_000.0) * 3.0;
                point(t_us, x_mm, (episode * 9_000 + i) as u64, start, i == 0)
            })
            .collect();
        let t_shot = start + 60_000_000;
        shots.push(ShotView {
            episode_start_us: start,
            ..legacy_shot(episode as usize + 1, t_shot, 0.5, 100)
        });
        running.shots = shots.iter().cloned().map(Arc::new).collect();
        running.elapsed_us = start + EPISODE_US;
        writer.save(running.clone(), points).await.expect("save");
    }
    running.status = "ended".into();
    writer.save(running, Vec::new()).await.expect("end");

    let started = std::time::Instant::now();
    let detail = store.session("ninety").expect("detail").expect("session");
    let metrics = store
        .session_metrics("ninety", 1000)
        .expect("metrics")
        .expect("rows");
    let first = store
        .shot_with_control("ninety", 1, 1000)
        .expect("shot")
        .expect("first shot");
    let opened = started.elapsed();
    eprintln!("90-minute session opens in {opened:?}");
    assert_eq!(
        detail["snapshot"]["shots"].as_array().map(Vec::len),
        Some(60)
    );
    assert_eq!(metrics["rows"].as_array().map(Vec::len), Some(60));
    // The first episode up to the shot and the follow-through: 60 s+ at 100 Hz.
    let points = first["points"].as_array().map_or(0, Vec::len);
    assert!(points > 6_000, "{points} points");
    assert!(opened <= std::time::Duration::from_secs(2), "{opened:?}");
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-NET-010: a stored snapshot without the shot list fields loads with
/// 0 (A12, no migration), and a recovered session keeps its revision.
#[tokio::test]
async fn fr_net_010_stored_snapshot_keeps_the_shot_revision() {
    let mut old = serde_json::to_value(snapshot("old", "ended", Vec::new())).expect("json");
    let fields = old.as_object_mut().expect("object");
    assert!(fields.remove("shots_revision").is_some());
    assert!(fields.remove("shots_offset").is_some());
    let loaded: Snapshot = serde_json::from_value(old).expect("old snapshot loads");
    assert_eq!((loaded.shots_revision, loaded.shots_offset), (0, 0));

    let path = temp_path("revision");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let mut running = snapshot(
        "revision-test",
        "running",
        vec![legacy_shot(1, 1_000_000, 1.0, 108)],
    );
    running.shots_revision = 7;
    writer.save(running, Vec::new()).await.expect("committed");
    writer.close().await.expect("closed");
    drop(store);
    let (reopened, writer) = HistoryStore::open(path.clone()).expect("reopen");
    let detail = reopened
        .session("revision-test")
        .expect("session")
        .expect("exists");
    assert_eq!(detail["snapshot"]["status"], "recovered");
    assert_eq!(detail["snapshot"]["shots_revision"], 7);
    assert_eq!(detail["snapshot"]["shots_offset"], 0);
    drop(writer);
    drop(reopened);
    cleanup(&path);
}

/// FR-SHOT-005 "Stored fingerprints are converted", FR-SHOT-015, A12: the
/// migration to version 11 adds `shot.fire_mode` and converts the
/// fingerprints of each equipment profile with the live fire mode of its
/// gun type. A retired template is kept.
#[test]
fn fr_shot_005_version_11_converts_the_fingerprints() {
    let path = temp_path("fingerprint-migrate");
    let mut c = Connection::open(&path).expect("v10");
    schema::migrate_to(&mut c, &path, 0, 10).expect("v10");
    for (id, gun) in [("p1", "air_pistol"), ("p2", "pistol_22")] {
        c.execute(
            "INSERT INTO equipment_profile(id,name,gun_type,fingerprints_json,created_utc,updated_utc)
             VALUES(?1,'Pistol',?2,?3,'2026-12-01T00:00:00Z','2026-12-01T00:00:00Z')",
            params![
                id,
                gun,
                r#"{"dry":{"shots":5},"air":{"shots":6},"cartridge":{"shots":7}}"#
            ],
        )
        .expect("profile");
    }
    drop(c);
    let (_store, _writer) = HistoryStore::open(path.clone()).expect("migrated");
    let c = Connection::open(&path).expect("v11");
    let prints = |id: &str| -> Value {
        let text: String = c
            .query_row(
                "SELECT fingerprints_json FROM equipment_profile WHERE id=?1",
                [id],
                |row| row.get(0),
            )
            .expect("row");
        serde_json::from_str(&text).expect("json")
    };
    assert_eq!(
        prints("p1"),
        json!({"dry": {"shots": 5}, "live": {"shots": 6},
            "retired": {"cartridge": {"shots": 7}}})
    );
    assert_eq!(prints("p2")["live"], json!({"shots": 7}));
    assert_eq!(prints("p2")["retired"], json!({"air": {"shots": 6}}));
    assert_eq!(
        count(
            &c,
            "SELECT count(*) FROM pragma_table_info('shot') WHERE name='fire_mode'"
        ),
        1
    );
    drop(c);
    cleanup(&path);
}

/// FR-SHOT-015 "Labels in History and older sessions": a shot of a
/// session stored before the shot labels reads with the session fire
/// mode; a shot with its own fire mode keeps it and stores it.
#[tokio::test]
async fn fr_shot_015_older_session_shots_read_with_the_session_fire_mode() {
    let path = temp_path("older-labels");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let mut state = snapshot("older", "ended", vec![legacy_shot(1, 1_000_000, 0.0, 100)]);
    state.fire_mode = Some(oosst_core::audio::SessionFireMode::Air);
    writer.save(state, Vec::new()).await.expect("saved");
    let mut labelled = snapshot(
        "labelled",
        "ended",
        vec![ShotView {
            fire_mode: Some(oosst_core::audio::FireMode::Dry),
            ..legacy_shot(1, 1_000_000, 0.0, 100)
        }],
    );
    labelled.fire_mode = Some(oosst_core::audio::SessionFireMode::Dry);
    writer.save(labelled, Vec::new()).await.expect("saved");
    let detail = store.session("older").expect("detail").expect("session");
    assert_eq!(detail["snapshot"]["shots"][0]["fire_mode"], "air");
    let detail = store.session("labelled").expect("detail").expect("session");
    assert_eq!(detail["snapshot"]["shots"][0]["fire_mode"], "dry");
    let c = Connection::open(&path).expect("open");
    assert_eq!(
        count(&c, "SELECT count(*) FROM shot WHERE fire_mode='dry'"),
        1
    );
    assert_eq!(
        count(&c, "SELECT count(*) FROM shot WHERE fire_mode IS NULL"),
        1
    );
    drop(c);
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-PAR-014 "Older session with one delay": the one stored delay of a
/// session stored before this change applies to both fire kinds.
#[test]
fn fr_par_014_older_session_delay_applies_to_both_fire_kinds() {
    let mut older = snapshot("delay", "ended", Vec::new());
    older.shot_delay_us = Some(1000);
    assert_eq!(
        older.stored_shot_delays(),
        Some(crate::session_actor::view::ShotDelays {
            dry: 1000,
            live: 1000
        })
    );
    older.shot_delays_us = Some(crate::session_actor::view::ShotDelays {
        dry: 1000,
        live: 4000,
    });
    assert_eq!(older.stored_shot_delays().map(|d| d.live), Some(4000));
    assert_eq!(
        snapshot("none", "ended", Vec::new()).stored_shot_delays(),
        None
    );
}

/// FR-PAR-014 "Delay of one fire kind": only the shots of that fire kind
/// move; the shots of the other fire kind are not in the answer.
#[tokio::test]
async fn fr_par_014_delay_of_one_fire_kind() {
    use oosst_core::audio::{FireKind, FireMode, SessionFireMode};
    let path = temp_path("delay-kind");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let (mut state, points) = delay_session("delay-kind", "ended");
    let mut dry = legacy_shot(1, 1_000_000, 2.0, 50);
    dry.source = Some("audio".into());
    dry.fire_mode = Some(FireMode::Dry);
    let mut live = legacy_shot(2, 1_500_000, 3.0, 50);
    live.source = Some("audio".into());
    live.fire_mode = Some(FireMode::Air);
    state.shots = vec![Arc::new(dry), Arc::new(live)];
    state.fire_mode = Some(SessionFireMode::Mixed);
    writer.save(state, points).await.expect("saved");
    let result = writer
        .shot_delay("delay-kind".into(), 20_000, Some(FireKind::Live))
        .await
        .expect("delay");
    assert_eq!(result["fire_kind"], "live");
    assert_eq!(result["moved"], serde_json::json!([2]));
    assert_eq!(result["skipped"], serde_json::json!([]));
    let detail = store.session("delay-kind").expect("read").expect("session");
    assert_eq!(detail["snapshot"]["shots"][0]["t_us"], 1_000_000);
    assert_eq!(detail["snapshot"]["shots"][1]["t_us"], 1_520_000);
    assert_eq!(
        detail["snapshot"]["shot_delays_us"],
        serde_json::json!({"dry": 0, "live": 20_000})
    );
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-SHOT-016 "Change of the shot delay": the correction is for the live
/// shot only, and only with the stored setting of the session.
#[tokio::test]
async fn fr_shot_016_a_delay_change_corrects_only_live_shots_with_the_setting() {
    use oosst_core::audio::{FireMode, SessionFireMode};
    // The aim jumps 60 mm up at 1.52 s. The new shot time is 1.515 s.
    for (setting, fire_mode, y_mm) in [
        ("true", FireMode::Air, 0.0),
        ("true", FireMode::Dry, 30.0),
        ("false", FireMode::Air, 30.0),
    ] {
        let id = format!("delay-recoil-{setting}-{fire_mode:?}");
        let path = temp_path(&id);
        let (store, writer) = HistoryStore::open(path.clone()).expect("database");
        let (mut state, mut points) = delay_session(&id, "ended");
        for recorded in &mut points[152..] {
            recorded.point.y_mm += 60.0;
        }
        let mut shot = legacy_shot(1, 1_500_000, 3.0, 50);
        shot.source = Some("audio".into());
        shot.fire_mode = Some(fire_mode);
        state.shots = vec![Arc::new(shot)];
        state.fire_mode = Some(SessionFireMode::Mixed);
        writer.save(state, points).await.expect("saved");
        Connection::open(&path)
            .expect("connection")
            .execute(
                "UPDATE session SET settings_json=json_set(coalesce(settings_json,'{}'),
                 '$.trace',json('{\"recoil_correction\":' || ?1 || '}'))",
                [setting],
            )
            .expect("settings");
        writer
            .shot_delay(id.clone(), 15_000, None)
            .await
            .expect("delay");
        let detail = store.session(&id).expect("read").expect("session");
        let shot = &detail["snapshot"]["shots"][0];
        let y = shot["y_mm"].as_f64().expect("y");
        assert!((y - y_mm).abs() < 1e-3, "{setting} {fire_mode:?}: {y}");
        drop(writer);
        drop(store);
        cleanup(&path);
    }
}

/// FR-PAR-014 "History shows the delay in use": without a change after the
/// fact, the session detail has the delays of the stored settings.
#[tokio::test]
async fn fr_par_014_the_detail_has_the_delays_of_the_stored_settings() {
    let path = temp_path("delay-settings");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let (state, points) = delay_session("delay-settings", "ended");
    writer.save(state, points).await.expect("saved");
    let used = || {
        let detail = store.session("delay-settings").expect("read");
        detail.expect("session")["shot_delays_us"].clone()
    };
    assert_eq!(used(), serde_json::json!({"dry": 0, "live": 0}));
    Connection::open(&path)
        .expect("connection")
        .execute(
            "UPDATE session SET settings_json=json_set(coalesce(settings_json,'{}'),
             '$.shot',json('{\"delay_us\":{\"dry\":500,\"live\":4000}}'))",
            [],
        )
        .expect("settings");
    assert_eq!(used(), serde_json::json!({"dry": 500, "live": 4000}));
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-PAR-014 "Older session with one delay": the shots of an `air`
/// session stored before the shot labels are live; a change for `live`
/// starts from the one stored delay and moves all its audio shots.
#[tokio::test]
async fn fr_par_014_older_session_change_for_live_moves_all_audio_shots() {
    use oosst_core::audio::{FireKind, SessionFireMode};
    let path = temp_path("delay-older");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let (mut state, points) = delay_session("delay-older", "ended");
    state.fire_mode = Some(SessionFireMode::Air);
    state.shot_delay_us = Some(1000);
    writer.save(state, points).await.expect("saved");
    let used = store.session("delay-older").expect("read");
    let used = used.expect("session")["shot_delays_us"].clone();
    assert_eq!(used, serde_json::json!({"dry": 1000, "live": 1000}));
    let dry = writer
        .shot_delay("delay-older".into(), 5000, Some(FireKind::Dry))
        .await
        .expect("dry");
    assert_eq!(dry["moved"], serde_json::json!([]));
    assert_eq!(dry["skipped"], serde_json::json!([]));
    let result = writer
        .shot_delay("delay-older".into(), 20_000, Some(FireKind::Live))
        .await
        .expect("live");
    assert_eq!(result["moved"], serde_json::json!([1]));
    assert_eq!(result["skipped"], serde_json::json!([2]));
    let detail = store
        .session("delay-older")
        .expect("read")
        .expect("session");
    assert_eq!(detail["snapshot"]["shots"][0]["t_us"], 1_019_000);
    assert_eq!(detail["snapshot"]["shots"][0]["fire_mode"], "air");
    assert_eq!(
        detail["snapshot"]["shot_delays_us"],
        serde_json::json!({"dry": 5000, "live": 20_000})
    );
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-SCO-005, FR-HIST-003: the session list and the progress entries have
/// the totals and the series of the match shots, with the counted values.
/// The sighters are in the training volume only.
#[tokio::test]
async fn fr_hist_003_sighters_are_not_in_the_totals() {
    use oosst_core::session::{resummarize, Shot, ShotKind};
    let path = temp_path("progress-sighters");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let stored_shot = |number: usize, kind: ShotKind, counted: u32| ShotView {
        kind,
        counted_int: counted / 10,
        counted_tenths: counted,
        series_index: 1 + u32::from(number > 13),
        ..legacy_shot(number, number as i64 * 1_000_000, 0.0, 100)
    };
    // 3 sighters, a series of 10, and a series of 2 with 1 shot out of the
    // window that counts as 0.
    let shots: Vec<ShotView> = (1..=15)
        .map(|number| match number {
            1..=3 => stored_shot(number, ShotKind::Sighter, 100),
            15 => stored_shot(number, ShotKind::Match, 0),
            _ => stored_shot(number, ShotKind::Match, 100),
        })
        .collect();
    let core: Vec<Shot> = shots.iter().map(|s| recompute::core_shot(s, 0)).collect();
    let engine = oosst_core::session::SessionSummary {
        by_kind: Default::default(),
        phases: Vec::new(),
        series: Vec::new(),
        ring_counts: Default::default(),
        best_match_series: None,
        worst_match_series: None,
        deleted_shots: 0,
        unscored_shots: 0,
        excluded_shots: 0,
        out_of_window_shots: 0,
        rejected: Default::default(),
        active_us: 0,
        paused_us: 0,
        issf_conform: true,
        nonconformities: Vec::new(),
    };
    let mut session = snapshot("sighters", "ended", shots);
    session.summary = Some(resummarize(&engine, &core));
    writer.save(session, Vec::new()).await.expect("saved");
    let progress = store.progress().expect("progress");
    let entry = &progress[0];
    assert_eq!(entry["shots"], 15, "the training volume");
    assert_eq!(entry["result_shots"], 12);
    assert_eq!(entry["total_tenths"], 1100);
    assert_eq!(entry["series_tenths"], json!([1000, 100]));
    // FR-SCO-010: the same values in whole points.
    assert_eq!(entry["total_int"], 110);
    assert_eq!(entry["series_int"], json!([100, 10]));
    assert_eq!(entry["average_int"].as_f64(), Some(110.0 / 12.0));
    let sessions = store.sessions().expect("sessions");
    assert_eq!(sessions[0]["analysis"]["shots"], 12);
    assert_eq!(sessions[0]["analysis"]["total_tenths"], 1100);
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-SES-007, FR-HIST-003: a crash leaves a session without a summary. Its
/// series come from the series numbers of the shots, here 5 shots each. A
/// session without series numbers has series of 10 shots.
#[tokio::test]
async fn fr_ses_007_a_recovered_session_keeps_its_series() {
    let path = temp_path("recovered-series");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let shots = |series: fn(usize) -> u32| -> Vec<ShotView> {
        (1..=12)
            .map(|number| ShotView {
                series_index: series(number),
                ..legacy_shot(number, number as i64 * 1_000_000, 0.0, 100)
            })
            .collect()
    };
    let numbered = snapshot("numbered", "recovered", shots(|n| (n as u32 - 1) / 5 + 1));
    let oldest = snapshot("oldest", "recovered", shots(|_| 0));
    writer.save(numbered, Vec::new()).await.expect("saved");
    writer.save(oldest, Vec::new()).await.expect("saved");
    let progress = store.progress().expect("progress");
    let entry = |id: &str| {
        let entries = progress.as_array().expect("entries").iter();
        entries.clone().find(|entry| entry["id"] == id).cloned()
    };
    let entry_of = |id| entry(id).expect("entry");
    assert_eq!(
        entry_of("numbered")["series_tenths"],
        json!([500, 500, 200])
    );
    assert_eq!(entry_of("numbered")["series_int"], json!([50, 50, 20]));
    assert_eq!(entry_of("oldest")["series_tenths"], json!([1000, 200]));
    let detail = store.session("numbered").expect("read").expect("session");
    assert_eq!(detail["analysis"]["series_tenths"], json!([500, 500, 200]));
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-HIST-004 "Progress route", docs/11 §2.5: the recoil of a cartridge
/// shot is not in the mean of the follow-through values. The other values
/// of the shot count. A shot without a label has the mode of the session.
#[tokio::test]
async fn fr_hist_004_recoil_is_not_in_the_follow_through_means() {
    use oosst_core::audio::{FireMode, SessionFireMode};
    let path = temp_path("progress-recoil");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let shots = |modes: [Option<FireMode>; 2]| -> Vec<ShotView> {
        let mut shots = vec![
            legacy_shot(1, 1_000_000, 0.0, 100),
            legacy_shot(2, 2_000_000, 0.0, 100),
        ];
        for ((shot, mode), value) in shots.iter_mut().zip(modes).zip([2.0, 80.0]) {
            shot.fire_mode = mode;
            shot.metrics = Some(json!({"followthrough_mm": value, "aiming_time_s": value}));
        }
        shots
    };
    let labels = shots([Some(FireMode::Dry), Some(FireMode::Cartridge)]);
    let mut mixed = snapshot("mixed", "ended", labels);
    mixed.fire_mode = Some(SessionFireMode::Mixed);
    let mut older = snapshot("older", "ended", shots([None, None]));
    older.fire_mode = Some(SessionFireMode::Cartridge);
    writer.save(mixed, Vec::new()).await.expect("saved");
    writer.save(older, Vec::new()).await.expect("saved");
    let progress = store.progress().expect("progress");
    let metrics = |id: &str| {
        let mut entries = progress.as_array().expect("entries").iter();
        entries.find(|entry| entry["id"] == id).expect("entry")["metrics"].clone()
    };
    assert_eq!(metrics("mixed")["followthrough_mm"], 2.0);
    assert_eq!(metrics("mixed")["aiming_time_s"], 41.0);
    assert!(metrics("older").get("followthrough_mm").is_none());
    assert_eq!(metrics("older")["aiming_time_s"], 41.0);
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-SHOT-015 "Labels in History and older sessions": the progress
/// entries have `dry_shots`, and the training volume counts each shot by
/// its label; an older session counts with its session fire mode.
#[tokio::test]
async fn fr_shot_015_progress_counts_the_dry_shots() {
    use oosst_core::audio::{FireMode, SessionFireMode};
    let path = temp_path("progress-labels");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    let shots = |count: usize, mode: Option<FireMode>, first: usize| -> Vec<ShotView> {
        (0..count)
            .map(|i| ShotView {
                fire_mode: mode,
                ..legacy_shot(first + i, (first + i) as i64 * 1_000_000, 0.0, 100)
            })
            .collect()
    };
    let mut labelled = shots(30, Some(FireMode::Dry), 1);
    labelled.extend(shots(10, Some(FireMode::Air), 31));
    let mut mixed = snapshot("labels-new", "ended", labelled);
    mixed.fire_mode = Some(SessionFireMode::Mixed);
    writer.save(mixed, Vec::new()).await.expect("saved");
    let mut older = snapshot("labels-old", "ended", shots(20, None, 1));
    older.fire_mode = Some(SessionFireMode::Air);
    writer.save(older, Vec::new()).await.expect("saved");
    let entries = store.progress().expect("progress");
    let entry = |id: &str| {
        entries
            .as_array()
            .expect("entries")
            .iter()
            .find(|entry| entry["id"] == id)
            .cloned()
            .expect("entry")
    };
    assert_eq!(entry("labels-new")["dry_shots"], 30);
    assert_eq!(entry("labels-new")["shots"], 40);
    assert_eq!(entry("labels-old")["dry_shots"], 0);
    let parsed: Vec<oosst_core::progress::ProgressEntry> =
        serde_json::from_value(entries.clone()).expect("core entries");
    let today = entry("labels-new")["date"]
        .as_str()
        .expect("date")
        .to_owned();
    let volume = oosst_core::progress::training_volume(&parsed, &today, 26);
    // 30 dry; 10 live plus the 20 shots of the older `air` session.
    assert!((volume.dry_pct - 50.0).abs() < 1e-9, "{volume:?}");
    assert!((volume.live_pct - 50.0).abs() < 1e-9, "{volume:?}");
    drop(writer);
    drop(store);
    cleanup(&path);
}

/// FR-DET-008 (A9): the stored settings of a session convert with the
/// image width of the session frames, so the px values stay the same; a
/// session without a raw frame converts with 1280 px.
#[tokio::test]
async fn fr_det_008_stored_session_settings_convert_with_the_session_width() {
    let path = temp_path("session-units");
    let (store, writer) = HistoryStore::open(path.clone()).expect("database");
    for (id, raw_frame) in [
        (
            "units-640",
            Some(RawFrame {
                width_px: 640,
                height_px: 480,
                auto_px_per_mm: 2.0,
            }),
        ),
        ("units-none", None),
    ] {
        let (state, points) = metric_settings_session(id);
        let request = SaveRequest {
            points,
            raw_frame,
            ..SaveRequest::new(state)
        };
        writer.commit(request).await.expect("saved");
    }
    let connection = Connection::open(&path).expect("reader");
    connection
        .execute(
            "UPDATE session SET settings_json=json_set(json_remove(settings_json,
                '$.gate.jump_pct','$.d1.r_min_pct'),'$.gate.jump_px',12,'$.d1.r_min_px',10)",
            [],
        )
        .expect("former keys");
    let settings = stored_session_settings(&connection, "units-640")
        .expect("read")
        .expect("parses");
    assert_eq!(settings.gate.jump_pct, 1.875);
    assert_eq!(settings.gate.jump_px(640), 12.0);
    assert_eq!(settings.d1.r_min_px(640), 10.0, "the former default stays");
    let settings = stored_session_settings(&connection, "units-none")
        .expect("read")
        .expect("parses");
    assert_eq!(settings.gate.jump_pct, 0.9375);
    assert_eq!(settings.d1.r_min_px(1280), 10.0);
    drop(connection);
    drop(writer);
    drop(store);
    cleanup(&path);
}
