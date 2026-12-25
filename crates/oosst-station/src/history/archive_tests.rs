//! Tests of the `.oosst` import as a copy (FR-DATA-005, docs/16 §7,
//! Q-DATA-12).

use super::*;

/// The version-1 library of the first station release (NFR-DATA-001).
const V1_FIXTURE: &[u8] = include_bytes!("../../../../testdata/storage/history-v1.db");

fn temp_path(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("temp folder");
    folder.join("oosst.db")
}

fn count(connection: &Connection, sql: &str, id: &str) -> i64 {
    connection
        .query_row(sql, [id], |row| row.get(0))
        .expect("count")
}

/// Design decision 2: a later column that refers to a session row must be
/// in `ID_COLUMNS`, or a copy points into the source session.
#[test]
fn fr_data_005_every_id_column_is_mapped_or_a_library_reference() {
    let mut connection = Connection::open_in_memory().expect("memory");
    schema::migrate(&mut connection, Path::new(":memory:"), 0).expect("schema");
    let mut tables = vec!["session".to_owned()];
    tables.extend(session_tables(&connection, "main").expect("tables"));
    tables.extend(GRANDCHILDREN.iter().map(|(table, _)| (*table).to_owned()));
    let mut checked = 0;
    for table in &tables {
        for column in columns(&connection, "main", table).expect("columns") {
            if column.ends_with("_id") {
                checked += 1;
                assert!(
                    is_id_column(table, &column) || LIBRARY_REFERENCES.contains(&column.as_str()),
                    "{table}.{column} is not in ID_COLUMNS or LIBRARY_REFERENCES"
                );
            }
        }
    }
    assert!(checked > 20, "{checked} columns");
}

/// NFR-REL-017: a session file of a running session gives a recovered
/// session. No later start of the station changes it, and the background
/// work does not wait for it.
#[test]
fn nfr_rel_017_the_file_of_a_running_session_is_a_recovered_session() {
    let path = temp_path("archive-running");
    std::fs::write(&path, V1_FIXTURE).expect("fixture");
    let mut connection = Connection::open(&path).expect("library");
    let version = schema::check(&connection).expect("check");
    schema::migrate(&mut connection, &path, version).expect("migrate");
    let id = "01a1b256-0762-7213-94cc-9b31fb14ea9c";
    connection
        .execute("UPDATE session SET status='running' WHERE id=?1", [id])
        .expect("running");
    let out = path.with_file_name("session.oosst");
    std::fs::write(&out, export(&path, id, false).expect("export")).expect("file");
    assert_eq!(check_file(&out).expect("file"), id);
    let answer = import(&mut connection, &out, id, OnConflict::Copy).expect("import");
    let copy = answer["id"].as_str().expect("new id");
    let status: String = connection
        .query_row("SELECT status FROM session WHERE id=?1", [copy], |row| {
            row.get(0)
        })
        .expect("stored");
    assert_eq!(status, "recovered");
    drop(connection);
    if let Some(folder) = path.parent() {
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// Design risk 2: a version-1 session keeps its trace in `aim_sample`
/// (no `id` column). The copy has the samples under the new session id.
#[test]
fn fr_data_005_copy_of_a_version_1_session_keeps_its_aim_samples() {
    let path = temp_path("archive-copy-v1");
    std::fs::write(&path, V1_FIXTURE).expect("fixture");
    let mut connection = Connection::open(&path).expect("library");
    let version = schema::check(&connection).expect("check");
    schema::migrate(&mut connection, &path, version).expect("migrate");
    let id = "01a1b256-0762-7213-94cc-9b31fb14ea9c";
    let samples = count(
        &connection,
        "SELECT count(*) FROM aim_sample WHERE session_id=?1",
        id,
    );
    assert!(samples > 0);
    let out = path.with_file_name("session.oosst");
    std::fs::write(&out, export(&path, id, false).expect("export")).expect("file");
    assert_eq!(check_file(&out).expect("file"), id);
    connection
        .execute("UPDATE session SET title='Changed' WHERE id=?1", [id])
        .expect("change");

    let answer = import(&mut connection, &out, id, OnConflict::Copy).expect("copy");
    assert_eq!(answer["status"], "copied", "{answer}");
    let copy = answer["id"].as_str().expect("new id");
    assert_ne!(copy, id);
    assert_eq!(
        count(
            &connection,
            "SELECT count(*) FROM aim_sample WHERE session_id=?1",
            copy
        ),
        samples
    );
    assert_eq!(
        count(
            &connection,
            "SELECT count(*) FROM shot WHERE session_id=?1",
            copy
        ),
        count(
            &connection,
            "SELECT count(*) FROM shot WHERE session_id=?1",
            id
        )
    );
    let title: String = connection
        .query_row("SELECT title FROM session WHERE id=?1", [id], |row| {
            row.get(0)
        })
        .expect("stored");
    assert_eq!(title, "Changed");
    // The temporary id map does not stay.
    let maps = count(
        &connection,
        "SELECT count(*) FROM temp.sqlite_master WHERE name=?1",
        "id_map",
    );
    assert_eq!(maps, 0);
    drop(connection);
    if let Some(folder) = path.parent() {
        let _ = std::fs::remove_dir_all(folder);
    }
}
