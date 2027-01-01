//! Import and restore of data that an older station wrote (NFR-DATA-002,
//! FR-SCO-009, FR-DATA-005; `import-recompute`): each older schema version
//! imports without data loss, and this core version derives the scores and
//! the metrics again before the answer.

use super::*;
use std::path::Path;

const V1_FIXTURE: &[u8] = include_bytes!("../../../../testdata/storage/history-v1.db");
const V12_FIXTURE: &[u8] = include_bytes!("../../../../testdata/storage/history-v12.db");
/// The ended session of the version-1 library.
const V1_ENDED: &str = "01a1b256-0762-7213-94cc-9b31fb14ea9c";
/// The ended session of the version-12 library with 30 shots.
const V12_ENDED: &str = "01a29887-2e8a-717e-b455-61b65fe4bb96";

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    folder
}

/// Writes a session file of schema version `version` to `path`: the
/// session `id` of `fixture`, which the core 0.1.0 derived.
fn old_file(path: &Path, fixture: &[u8], id: &str, version: u32) {
    std::fs::write(path, fixture).expect("fixture");
    let mut connection = Connection::open(path).expect("file");
    connection
        .execute_batch("PRAGMA foreign_keys=ON;")
        .expect("cascade");
    // The version-1 tables have no cascade.
    for sql in [
        "DELETE FROM shot WHERE session_id!=?1",
        "DELETE FROM aim_sample WHERE session_id!=?1",
        "DELETE FROM session WHERE id!=?1",
    ] {
        connection.execute(sql, [id]).expect("one session");
    }
    let from = schema::check(&connection).expect("version");
    schema::migrate_to(&mut connection, path, from, version).expect("older version");
    if version >= 2 {
        connection
            .execute("UPDATE session SET computed_with='0.1.0'", [])
            .expect("older core");
    }
    connection
        .execute_batch("PRAGMA journal_mode=DELETE;")
        .expect("one file");
}

/// The inputs of the shots of session `id`: number, time and position.
fn inputs(path: &Path, id: &str) -> Vec<(i64, i64, f64, f64)> {
    Connection::open(path)
        .expect("library")
        .prepare("SELECT number,t_shot_us,x_mm,y_mm FROM shot WHERE session_id=?1 ORDER BY number")
        .and_then(|mut statement| {
            statement
                .query_map([id], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                })?
                .collect()
        })
        .expect("shots")
}

fn count(path: &Path, sql: &str, id: &str) -> i64 {
    Connection::open(path)
        .expect("library")
        .query_row(sql, [id], |row| row.get(0))
        .expect("count")
}

const COMPUTED: &str = "SELECT count(*) FROM session WHERE id=?1 AND computed_with=";

fn computed_here(path: &Path, id: &str) -> bool {
    count(path, &format!("{COMPUTED}'{}'", oosst_core::VERSION), id) == 1
}

/// NFR-DATA-002: the station imports a session file of each older schema
/// version. The shots and the samples stay, and the session has the values
/// of this core version when the import answers.
#[tokio::test]
async fn nfr_data_002_fr_sco_009_a_file_of_each_older_version_imports() {
    let fixtures = (1..LATEST_VERSION)
        .map(|version| (V1_FIXTURE, V1_ENDED, version))
        .chain([(V12_FIXTURE, V12_ENDED, 12)]);
    for (fixture, id, version) in fixtures {
        let folder = folder("old-import");
        let file = folder.join("session.oosst");
        old_file(&file, fixture, id, version);
        // The same data, migrated and not imported.
        let migrated = folder.join("migrated.db");
        std::fs::copy(&file, &migrated).expect("copy");
        {
            let mut connection = Connection::open(&migrated).expect("copy");
            assert_eq!(schema::check(&connection), Ok(version));
            schema::migrate(&mut connection, &migrated, version).expect("migrate");
        }
        assert!(!computed_here(&migrated, id), "version {version}");

        assert_eq!(archive::check_file(&file).expect("checked"), id);
        let library = folder.join("oosst.db");
        let (store, writer) = HistoryStore::open(library.clone()).expect("library");
        let answer = writer
            .import_session(file.clone(), id.to_owned(), archive::OnConflict::Ask)
            .await
            .expect("import");
        assert_eq!(answer["status"], "imported", "version {version}");
        assert!(computed_here(&library, id), "version {version}");
        let shots = inputs(&library, id);
        assert!(!shots.is_empty());
        assert_eq!(shots, inputs(&migrated, id), "version {version}");
        for table in ["aim_sample", "episode", "stream", "attachment", "series"] {
            let sql = format!("SELECT count(*) FROM {table} WHERE session_id=?1");
            assert_eq!(
                count(&library, &sql, id),
                count(&migrated, &sql, id),
                "{table} of version {version}"
            );
        }
        let metrics = "SELECT count(*) FROM shot_metric WHERE shot_id IN
            (SELECT id FROM shot WHERE session_id=?1)";
        assert!(count(&library, metrics, id) > 0, "version {version}");
        drop((store, writer));
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// Makes a library with the ended session `id`. An older core version
/// derived it, and it stored 5.0 for a shot in the centre.
async fn older_core_library(path: &Path, id: &str) {
    let (store, writer) = HistoryStore::open(path.to_path_buf()).expect("library");
    let shots = vec![super::tests::legacy_shot(1, 1_000_000, 0.0, 50)];
    writer
        .save(super::tests::snapshot(id, "ended", shots), Vec::new())
        .await
        .expect("saved");
    writer.close().await.expect("closed");
    drop((store, writer));
    Connection::open(path)
        .expect("library")
        .execute("UPDATE session SET computed_with='0.0.0-older'", [])
        .expect("older core");
}

/// The score of shot 1 of session `id` in tenths, as History shows it.
fn score(store: &HistoryStore, id: &str) -> Value {
    let detail = store.session(id).expect("read").expect("session");
    detail["snapshot"]["shots"][0]["score_tenths"].clone()
}

const RESCORES: &str = "SELECT count(*) FROM audit_entry WHERE session_id=?1 AND action='rescore'";

/// FR-SCO-009, FR-DATA-005: an import, a replace and a copy of a session of
/// another core version have the scores of this core version in the answer.
/// A second import of the same file changes nothing.
#[tokio::test]
async fn fr_sco_009_an_imported_session_of_another_core_is_rescored() {
    let folder = folder("import-rescore");
    let source = folder.join("source.db");
    older_core_library(&source, "old").await;
    let file = folder.join("session.oosst");
    let bytes = archive::export(&source, "old", false).expect("export");
    std::fs::write(&file, bytes).expect("file");
    let library = folder.join("oosst.db");
    let (store, writer) = HistoryStore::open(library.clone()).expect("library");
    let import = |on_conflict| writer.import_session(file.clone(), "old".into(), on_conflict);

    let answer = import(archive::OnConflict::Ask).await.expect("import");
    assert_eq!(answer, json!({"status": "imported", "id": "old"}));
    assert_eq!(score(&store, "old"), 109);
    assert_eq!(count(&library, RESCORES, "old"), 1);

    // The file has the values of the older core. That is no change of the
    // user, so there is no question, and the stored scores stay.
    let answer = import(archive::OnConflict::Ask).await.expect("again");
    assert_eq!(answer["status"], "identical", "{answer}");
    assert_eq!(score(&store, "old"), 109);
    assert_eq!(count(&library, RESCORES, "old"), 1);

    let answer = import(archive::OnConflict::Copy).await.expect("copy");
    assert_eq!(answer["status"], "copied", "{answer}");
    let copy = answer["id"].as_str().expect("id");
    assert_eq!(score(&store, copy), 109);
    assert!(computed_here(&library, copy));

    let answer = import(archive::OnConflict::Replace).await.expect("replace");
    assert_eq!(answer["status"], "replaced", "{answer}");
    assert_eq!(score(&store, "old"), 109);
    assert_eq!(count(&library, RESCORES, "old"), 1);
    drop((store, writer));
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-DATA-005: a panic in an import leaves the file attached to the
/// connection of the worker. The next import must work without a new start.
#[tokio::test]
async fn fr_data_005_an_import_works_after_an_import_that_stopped() {
    let folder = folder("import-attached");
    let source = folder.join("source.db");
    older_core_library(&source, "one").await;
    let file = folder.join("session.oosst");
    let bytes = archive::export(&source, "one", false).expect("export");
    std::fs::write(&file, bytes).expect("file");
    archive::check_file(&file).expect("checked");
    let library = folder.join("oosst.db");
    let (store, writer) = HistoryStore::open(library.clone()).expect("library");
    writer.close().await.expect("closed");
    drop((store, writer));
    let mut connection = Connection::open(&library).expect("library");
    connection
        .execute("ATTACH DATABASE ':memory:' AS src", [])
        .expect("left attached");
    let answer = archive::import(&mut connection, &file, "one", archive::OnConflict::Ask);
    assert_eq!(answer.expect("import")["status"], "imported");
    drop(connection);
    let _ = std::fs::remove_dir_all(folder);
}

/// FR-SCO-009, FR-DATA-006: after the restore of a backup of another core
/// version, the station recomputes its sessions without a new start.
#[tokio::test]
async fn fr_sco_009_fr_data_006_a_restored_library_is_rescored() {
    let folder = folder("restore-rescore");
    let backups = folder.join("backups");
    std::fs::create_dir_all(&backups).expect("backups");
    let name = "oosst-20261221T101500Z-manual.db";
    older_core_library(&backups.join(name), "old").await;
    let library = folder.join("oosst.db");
    let (store, writer) = HistoryStore::open(library.clone()).expect("library");
    writer
        .restore_backup(library.clone(), name.to_owned())
        .await
        .expect("restored");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !computed_here(&library, "old") && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(computed_here(&library, "old"), "recompute after a restore");
    assert_eq!(score(&store, "old"), 109);
    drop((store, writer));
    let _ = std::fs::remove_dir_all(folder);
}

/// The control time of the stored metrics of shot 1 of session `id`.
fn control_ms(store: &HistoryStore, id: &str) -> Value {
    let detail = store.session(id).expect("read").expect("session");
    detail["snapshot"]["shots"][0]["metrics"]["control_ms"].clone()
}

/// FR-SCO-009 "An automatic recompute is not a change of the user",
/// FR-MET-002, FR-HUB-007: after an update of the software, a session keeps
/// its change time and its control time. An import keeps the control time.
#[tokio::test]
async fn fr_sco_009_an_automatic_recompute_keeps_the_change_time_and_the_control_time() {
    const CHANGED: &str = "2026-11-02T10:11:12.345Z";
    let folder = folder("automatic-recompute");
    let source = folder.join("source.db");
    old_file(&source, V12_FIXTURE, V12_ENDED, 12);
    {
        let (store, writer) = HistoryStore::open(source.clone()).expect("library");
        writer
            .recompute(V12_ENDED.to_owned(), 700)
            .await
            .expect("recompute of the user");
        assert_eq!(control_ms(&store, V12_ENDED), 700);
        writer.close().await.expect("closed");
    }
    Connection::open(&source)
        .expect("library")
        .execute(
            "UPDATE session SET computed_with='0.0.0-older',updated_utc=?1",
            [CHANGED],
        )
        .expect("older core");
    let file = folder.join("session.oosst");
    let bytes = archive::export(&source, V12_ENDED, false).expect("export");
    std::fs::write(&file, bytes).expect("file");

    // The first start after the update.
    let (store, writer) = HistoryStore::open(source.clone()).expect("library");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !computed_here(&source, V12_ENDED) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(computed_here(&source, V12_ENDED), "automatic recompute");
    let (_, updated) = store
        .stored_version(V12_ENDED)
        .expect("read")
        .expect("session");
    assert_eq!(updated, CHANGED);
    assert_eq!(control_ms(&store, V12_ENDED), 700);
    // A recompute that the user starts is a change.
    writer
        .recompute(V12_ENDED.to_owned(), 700)
        .await
        .expect("recompute of the user");
    let (_, updated) = store
        .stored_version(V12_ENDED)
        .expect("read")
        .expect("session");
    assert_ne!(updated, CHANGED);
    drop((store, writer));

    let (store, writer) = HistoryStore::open(folder.join("oosst.db")).expect("library");
    writer
        .import_session(file, V12_ENDED.to_owned(), archive::OnConflict::Ask)
        .await
        .expect("import");
    assert_eq!(control_ms(&store, V12_ENDED), 700);
    drop((store, writer));
    let _ = std::fs::remove_dir_all(folder);
}
