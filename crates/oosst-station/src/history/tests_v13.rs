//! Schema version 13 (`session-shots-from-rows`, ADR-024, FR-DATA-001,
//! FR-DATA-005, NFR-DATA-001): the migration and the import of a
//! version-12 session file keep the shots.
//!
//! `testdata/storage/history-v12.db` is a version-12 library: one ended
//! session with 30 shots (shot 2 deleted in Live, a correction of shot 30
//! and an exclusion of shot 7 in History), one recovered session, one
//! running session, and one ended session of 8 shots without the shot row
//! of shot 5. `history-v12.expected.json` has the reads of a copy of it
//! that the schema-12 code opened: the session list, and the detail and
//! the stored snapshot of each session. The ignored test
//! `make_history_v12_fixture` of the schema-12 code made both files. Find
//! it with `git log -S make_history_v12_fixture`.

use super::*;
use std::path::PathBuf;

const V12_FIXTURE: &[u8] = include_bytes!("../../../../testdata/storage/history-v12.db");
const V12_EXPECTED: &str = include_str!("../../../../testdata/storage/history-v12.expected.json");
/// The ended session with 30 shots, a correction and an exclusion.
const ENDED: &str = "01a29887-2e8a-717e-b455-61b65fe4bb96";
/// The ended session without the shot row of shot 5.
const MISSING_ROW: &str = "01a29887-3090-73cc-a9a5-c1f18cf3ef21";

fn temp_path(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    folder.join("oosst.db")
}

fn cleanup(path: &std::path::Path) {
    if let Some(folder) = path.parent() {
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// The reads of the library at `path`, in the form of
/// `history-v12.expected.json`.
async fn reads(path: &std::path::Path) -> Value {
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
    // Wait for the close. A drop alone lets the writer close the library
    // while the caller reads the file, and on a slow disk the lock of the
    // close is longer than the wait of SQLite.
    writer.close().await.expect("close");
    drop((store, writer));
    json!({"sessions": sessions, "details": details, "snapshots": snapshots})
}

/// The JSON path of the first difference of `a` and `b`, if any.
fn first_difference(a: &Value, b: &Value, path: &str) -> Option<String> {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => a
            .keys()
            .chain(b.keys().filter(|key| !a.contains_key(*key)))
            .find_map(|key| {
                first_difference(
                    a.get(key).unwrap_or(&Value::Null),
                    b.get(key).unwrap_or(&Value::Null),
                    &format!("{path}.{key}"),
                )
            }),
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a
            .iter()
            .zip(b)
            .enumerate()
            .find_map(|(index, (a, b))| first_difference(a, b, &format!("{path}[{index}]"))),
        _ if a == b => None,
        _ => Some(format!("{path}: {a} != {b}")),
    }
}

/// The length of the shot list of each session row, by id.
fn shot_lists(path: &std::path::Path) -> Vec<(String, i64)> {
    Connection::open(path)
        .expect("library")
        .prepare("SELECT id,json_array_length(snapshot_json,'$.shots') FROM session ORDER BY id")
        .and_then(|mut statement| {
            statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect()
        })
        .expect("session rows")
}

fn user_version(path: &std::path::Path) -> u32 {
    Connection::open(path)
        .expect("library")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("version")
}

/// FR-DATA-001 scenario "The migration to version 13 keeps the shots"
/// (`session-shots-from-rows` task 3.2).
#[tokio::test]
async fn fr_data_001_migration_to_version_13_keeps_the_shots() {
    let path = temp_path("v13-migration");
    std::fs::write(&path, V12_FIXTURE).expect("fixture");
    assert_eq!(user_version(&path), 12);
    // This test reads the result of the migration only. Without this line,
    // the writer recomputes the sessions of the earlier core version at the
    // same time (`fr_data_007_recompute_keeps_a_shot_without_a_row`).
    Connection::open(&path)
        .expect("library")
        .execute("UPDATE session SET computed_with=?1", [oosst_core::VERSION])
        .expect("version");
    let read = reads(&path).await;
    assert_eq!(user_version(&path), LATEST_VERSION);
    let backup = path.with_file_name("backups").join("pre-migration-v12.db");
    assert_eq!(user_version(&backup), 12, "pre-migration backup");
    for (id, shots) in shot_lists(&path) {
        let expected = if id == MISSING_ROW { 8 } else { 0 };
        assert_eq!(shots, expected, "shot list of session {id}");
    }
    let expected: Value = serde_json::from_str(V12_EXPECTED).expect("expected reads");
    // The expected reads are from before the shots had `series_size`
    // (FR-SES-007). It is not a stored value: a read takes it from the preset.
    let mut read = read;
    let mut sizes = 0;
    for detail in read["details"]
        .as_object_mut()
        .expect("details")
        .values_mut()
    {
        // The delays of the stored settings (FR-PAR-014) are newer too.
        let delays = detail.as_object_mut().expect("detail");
        let delays = delays.remove("shot_delays_us");
        assert_eq!(delays, Some(json!({"dry": 0, "live": 0})));
        for shot in detail["snapshot"]["shots"].as_array_mut().expect("shots") {
            let size = shot.as_object_mut().expect("shot").remove("series_size");
            sizes += usize::from(size.is_some_and(|size| size == 10));
        }
    }
    assert!(sizes > 0, "shots with the series size of their preset");
    // The session list has the name of the target since FR-REP-013.
    for session in read["sessions"].as_array_mut().expect("sessions") {
        let name = session.as_object_mut().expect("session");
        assert_eq!(
            name.remove("target_name"),
            Some(json!("10 m Air Pistol (ISSF)"))
        );
    }
    assert_eq!(
        first_difference(&read, &expected, "$"),
        None,
        "reads after the migration"
    );
    cleanup(&path);
}

/// FR-DATA-007: after an update, the recompute also reads the session that
/// kept its shot list because a shot row is missing. It writes the missing
/// row, so the empty shot list loses no shot.
#[tokio::test]
async fn fr_data_007_recompute_keeps_a_shot_without_a_row() {
    let path = temp_path("v12-recompute");
    std::fs::write(&path, V12_FIXTURE).expect("fixture");
    let shot_rows = || -> i64 {
        Connection::open(&path)
            .expect("library")
            .query_row(
                "SELECT count(*) FROM shot WHERE session_id=?1",
                [MISSING_ROW],
                |row| row.get(0),
            )
            .expect("shot rows")
    };
    assert_eq!(shot_rows(), 7);
    let (store, writer) = HistoryStore::open(path.clone()).expect("library");
    writer
        .recompute(
            MISSING_ROW.to_owned(),
            oosst_core::metrics::default_control_ms(),
        )
        .await
        .expect("recomputed");
    let read = writer.stored_snapshot(MISSING_ROW.to_owned()).await;
    writer.close().await.expect("close");
    drop((store, writer));
    let lists = shot_lists(&path);
    assert!(lists.contains(&(MISSING_ROW.to_owned(), 0)), "{lists:?}");
    assert_eq!(shot_rows(), 8);
    let read = serde_json::to_value(read.expect("read").expect("stored")).expect("json");
    let expected: Value = serde_json::from_str(V12_EXPECTED).expect("expected reads");
    // The place, the time and the score of each shot are the same.
    let shots = |snapshot: &Value| -> Vec<Vec<Value>> {
        let keys = ["number", "t_us", "x_mm", "y_mm", "score_tenths"];
        let shots = snapshot["shots"].as_array().expect("shots");
        shots
            .iter()
            .map(|shot| keys.iter().map(|key| shot[key].clone()).collect())
            .collect()
    };
    assert_eq!(shots(&read), shots(&expected["snapshots"][MISSING_ROW]));
    cleanup(&path);
}

/// NFR-INST-004 "Restore of an older backup": the copy of the update is in
/// the list with the kind `update`, and a restore of another version-12
/// backup does not replace it. Before, the older data replaced it.
#[tokio::test]
async fn nfr_inst_004_a_restore_keeps_the_copy_of_the_update() {
    let path = temp_path("v12-restore");
    std::fs::write(&path, V12_FIXTURE).expect("fixture");
    let (store, writer) = HistoryStore::open(path.clone()).expect("library");
    let folder = path.with_file_name("backups");
    let update = folder.join("pre-migration-v12.db");
    let before = std::fs::read(&update).expect("copy of the update");
    let older = "oosst-20261101T000000Z-auto.db";
    std::fs::write(folder.join(older), V12_FIXTURE).expect("older backup");
    Connection::open(folder.join(older))
        .expect("backup")
        .execute_batch(&format!(
            "PRAGMA foreign_keys=ON; DELETE FROM session WHERE id!='{ENDED}';"
        ))
        .expect("one session");
    let restored = writer.restore_backup(path.clone(), older.to_owned()).await;
    restored.expect("restored");
    assert_eq!(store.session_count(), Ok(1));
    assert!(std::fs::read(&update).expect("copy") == before);
    // The copy of the update can be restored too.
    let list = backups::list(&path);
    let copy = list.iter().find(|item| item["kind"] == "update");
    let name = copy.expect("in the list")["name"].as_str().expect("name");
    let restored = writer.restore_backup(path.clone(), name.to_owned()).await;
    restored.expect("restored");
    assert_eq!(store.session_count(), Ok(shot_lists(&update).len() as u64));
    assert_eq!(user_version(&update), 12);
    writer.close().await.expect("close");
    drop((store, writer));
    cleanup(&path);
}

/// FR-DATA-005 (`session-shots-from-rows` task 3.4): a version-12 session
/// file imports and reads as before. The file is the fixture with one
/// session, as the export of a version-12 station writes it.
#[test]
fn fr_data_005_import_of_a_version_12_file() {
    let expected: Value = serde_json::from_str(V12_EXPECTED).expect("expected reads");
    for id in [ENDED, MISSING_ROW] {
        let file = temp_path("v12-file").with_file_name("session.oosst");
        std::fs::write(&file, V12_FIXTURE).expect("fixture");
        {
            let connection = Connection::open(&file).expect("file");
            connection
                .execute_batch("PRAGMA foreign_keys=ON;")
                .expect("cascade");
            connection
                .execute("DELETE FROM session WHERE id!=?1", [id])
                .expect("one session");
            connection
                .execute_batch("PRAGMA journal_mode=DELETE;")
                .expect("one file");
        }
        assert_eq!(user_version(&file), 12);
        assert_eq!(archive::check_file(&file).expect("checked"), id);
        assert_eq!(user_version(&file), LATEST_VERSION);
        let library = temp_path("v13-import");
        let mut connection = Connection::open(&library).expect("library");
        schema::migrate(&mut connection, &library, 0).expect("schema");
        let answer =
            archive::import(&mut connection, &file, id, archive::OnConflict::Ask).expect("import");
        assert_eq!(answer["status"], "imported", "{answer}");
        let snapshot = stored::read(&connection, id)
            .expect("read")
            .expect("stored");
        let read = serde_json::to_value(&snapshot).expect("json");
        assert_eq!(
            first_difference(&read, &expected["snapshots"][id], "$"),
            None,
            "session {id}"
        );
        drop(connection);
        cleanup(&file);
        cleanup(&library);
    }
}
