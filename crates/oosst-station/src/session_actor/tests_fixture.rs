//! Makes the version-12 History fixture (`session-shots-from-rows` task
//! 3.1, FR-DATA-001, NFR-DATA-001). Run it with the code of schema 12 only:
//!
//! ```text
//! OOSST_FIXTURE_OUT=$PWD/testdata/storage \
//!   cargo test -p oosst-station --bin oosst-station make_history_v12_fixture -- --ignored
//! ```
//!
//! It writes `history-v12.db` and `history-v12.expected.json`, the reads of
//! a copy of the library that the schema-12 code opened.

use super::tests::{act, spec};
use super::tests_flush::library;
use super::tests_patch::session;
use super::*;
use crate::history::{correction::ShotCorrection, exclusion::ShotExclusion, HistoryStore};
use crate::session_api::default_target;
use oosst_core::correction::CorrectionScope;
use std::path::Path;

/// A camera session with `shots` shots, saved with a full write. The
/// session ends when `end` is true; else it stays `running`.
async fn recorded(
    writer: &history::HistoryWriter,
    title: &str,
    shots: u32,
    end: bool,
    delete_second: bool,
) -> String {
    let (events, _) = broadcast::channel(1 << 16);
    let mut actor = Actor::new(events);
    actor.recording = true;
    actor
        .new_session(spec(title, &default_target(), "camera"))
        .expect("session");
    let origin = actor.clock_origin.expect("session clock");
    session(&mut actor, origin, shots);
    if delete_second {
        let id = actor.snapshot.shots[1].id;
        actor
            .action("shot.delete", &json!({"shot_id": id}))
            .expect("delete");
    }
    if end {
        act(&mut actor, "session.end").expect("end");
    }
    let mut saved = Saved::default();
    commit_history(&mut actor, Some(writer), &mut saved)
        .await
        .expect("full write");
    actor.snapshot.session_id.clone().expect("session id")
}

/// The reads of the library at `path`: the session list, and the detail
/// and the stored snapshot of each session.
pub(super) async fn reads(path: &Path) -> Value {
    let (store, writer) = HistoryStore::open(path.to_path_buf()).expect("library");
    let sessions = store.sessions().expect("list");
    let mut details = serde_json::Map::new();
    let mut snapshots = serde_json::Map::new();
    for entry in sessions.as_array().expect("sessions") {
        let id = entry["id"].as_str().expect("id").to_owned();
        details.insert(
            id.clone(),
            store.session(&id).expect("detail").expect("stored"),
        );
        let snapshot = writer
            .stored_snapshot(id.clone())
            .await
            .expect("read")
            .expect("stored");
        snapshots.insert(id, serde_json::to_value(&snapshot).expect("json"));
    }
    drop((store, writer));
    json!({"sessions": sessions, "details": details, "snapshots": snapshots})
}

#[tokio::test]
#[ignore = "makes the version-12 fixture; run with OOSST_FIXTURE_OUT at schema 12 only"]
async fn make_history_v12_fixture() {
    let out = std::path::PathBuf::from(std::env::var("OOSST_FIXTURE_OUT").expect("out folder"));
    let path = library("fixture-v12");
    let (store, writer) = HistoryStore::open(path.clone()).expect("library");
    // 1. Ended, 30 shots, the second shot deleted in Live, then a
    //    correction of the last shot and an exclusion in History.
    let ended = recorded(&writer, "Ended 30 shots", 30, true, true).await;
    writer
        .correct_shot(
            ended.clone(),
            ShotCorrection {
                shot_number: 30,
                x_mm: 0.0,
                y_mm: 0.0,
                scope: CorrectionScope::Session,
            },
        )
        .await
        .expect("correction");
    writer
        .exclude_shot(
            ended,
            ShotExclusion {
                shot_number: 7,
                excluded: true,
            },
        )
        .await
        .expect("exclusion");
    // 2. Running at the next open: the open recovers it.
    recorded(&writer, "Recovered 5 shots", 5, false, false).await;
    // 3. Ended, 8 shots; its shot row 5 goes away by SQL below.
    let missing = recorded(&writer, "Missing shot row", 8, true, false).await;
    drop((store, writer));
    let (store, writer) = HistoryStore::open(path.clone()).expect("reopen");
    // 4. Running in the file.
    recorded(&writer, "Running 6 shots", 6, false, false).await;
    drop((store, writer));
    let connection = rusqlite::Connection::open(&path).expect("library");
    let version: u32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("version");
    assert_eq!(version, 12, "run with the code of schema 12 only");
    connection
        .execute(
            "DELETE FROM shot WHERE session_id=?1 AND number=5",
            [&missing],
        )
        .expect("remove a shot row");
    connection
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")
        .expect("compact");
    drop(connection);
    std::fs::copy(&path, out.join("history-v12.db")).expect("fixture");
    let copy = library("fixture-v12-read");
    std::fs::copy(&path, &copy).expect("copy");
    let expected = reads(&copy).await;
    std::fs::write(
        out.join("history-v12.expected.json"),
        serde_json::to_string_pretty(&expected).expect("json") + "\n",
    )
    .expect("expected");
    for file in [path, copy] {
        let _ = std::fs::remove_dir_all(file.parent().expect("folder"));
    }
}
