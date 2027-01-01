//! Tests of the `.oosst` import as a copy (FR-DATA-005, docs/16 §7,
//! Q-DATA-12).

use super::*;
use oosst_core::stream::{AimRecord, TimedCodec};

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
    tables.extend(session_tables(&connection).expect("tables"));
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

/// A library with the version-1 session, and the session file of it after
/// `change`.
fn changed_file(name: &str, change: &str) -> (std::path::PathBuf, Connection, std::path::PathBuf) {
    let path = temp_path(name);
    std::fs::write(&path, V1_FIXTURE).expect("fixture");
    let mut connection = Connection::open(&path).expect("library");
    let version = schema::check(&connection).expect("check");
    schema::migrate(&mut connection, &path, version).expect("migrate");
    let out = path.with_file_name("session.oosst");
    std::fs::write(&out, export(&path, V1_SESSION, false).expect("export")).expect("file");
    Connection::open(&out)
        .and_then(|file| file.execute_batch(change))
        .expect("change the file");
    (path, connection, out)
}

const V1_SESSION: &str = "01a1b256-0762-7213-94cc-9b31fb14ea9c";

/// FR-DATA-005 "File from before an update": the automatic recompute is no
/// change of the user, so the import has no question. A change of the user
/// has a new `updated_utc`.
#[test]
fn fr_data_005_a_file_from_before_an_update_is_identical() {
    let former = "UPDATE session SET computed_with='0.8.0', snapshot_json=
        json_set(snapshot_json,'$.summary.total_tenths',1);";
    let user = "UPDATE session SET updated_utc='2026-01-01T00:00:00.000Z';";
    let other_content = "UPDATE session SET title='Other';";
    for (change, expected) in [
        (former.to_owned(), "identical"),
        (format!("{former}{user}"), "conflict"),
        (other_content.to_owned(), "conflict"),
    ] {
        let (path, mut connection, out) = changed_file("archive-update", &change);
        let before = digest(&connection, "main", V1_SESSION).expect("digest");
        let answer = import(&mut connection, &out, V1_SESSION, OnConflict::Ask).expect("import");
        assert_eq!(answer["status"], expected, "{change}");
        let after = digest(&connection, "main", V1_SESSION).expect("digest");
        assert_eq!(before, after, "{change}");
        drop(connection);
        if let Some(folder) = path.parent() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

/// FR-DATA-005 "Rows of other tables": a prepared file has a
/// `paired_client` row and an `app_setting` row with a `session_id` column.
/// The import adds the session, and no client and no setting.
#[test]
fn fr_data_005_fr_net_003_a_file_adds_no_paired_client() {
    let change = format!(
        "DROP TABLE paired_client;
        CREATE TABLE paired_client(client_id TEXT, client_name TEXT, role TEXT,
            token_hash BLOB, created_utc TEXT, last_seen_utc TEXT, session_id TEXT);
        INSERT INTO paired_client VALUES('x','x','owner',zeroblob(32),'t','t','{V1_SESSION}');
        ALTER TABLE app_setting ADD COLUMN session_id TEXT;
        INSERT INTO app_setting VALUES('x','1','t','{V1_SESSION}');"
    );
    for choice in [OnConflict::Ask, OnConflict::Replace, OnConflict::Copy] {
        let (path, mut connection, out) = changed_file("archive-client", &change);
        let sql = if choice == OnConflict::Ask {
            "PRAGMA foreign_keys=ON; DELETE FROM aim_sample; DELETE FROM session;"
        } else {
            "UPDATE session SET title='Changed';"
        };
        connection.execute_batch(sql).expect("library");
        assert_eq!(check_file(&out).expect("file"), V1_SESSION);
        let answer = import(&mut connection, &out, V1_SESSION, choice.clone()).expect("import");
        assert_ne!(answer["status"], "identical", "{choice:?}");
        assert!(count(&connection, "SELECT count(*) FROM shot WHERE ?1!=''", "x") > 0);
        for (table, key) in [("paired_client", "client_id"), ("app_setting", "key")] {
            let sql = format!("SELECT count(*) FROM {table} WHERE {key}=?1");
            assert_eq!(count(&connection, &sql, "x"), 0, "{table} {choice:?}");
        }
        drop(connection);
        let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
    }
}

/// FR-DATA-005 "Refused file": a view can run a query without an end, and
/// a trigger runs at a write of the migration.
#[test]
fn fr_data_005_a_file_with_a_view_or_a_trigger_is_refused() {
    for (kind, change) in [
        (
            "view",
            "ALTER TABLE session RENAME TO other;
            CREATE VIEW session AS WITH RECURSIVE n(id) AS (SELECT 1 UNION ALL SELECT 1 FROM n)
                SELECT id FROM n;",
        ),
        (
            "trigger",
            "CREATE TRIGGER t AFTER UPDATE ON session BEGIN DELETE FROM shot; END;",
        ),
    ] {
        let (path, connection, out) = changed_file("archive-objects", change);
        let refused = check_file(&out).expect_err(kind);
        assert!(refused.starts_with(REFUSED), "{refused}");
        assert!(refused.contains(kind), "{refused}");
        drop(connection);
        let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
    }
}

/// FR-HUB-007 "Other session in the file": a lane that sends the file of
/// another session cannot replace that session on the hub.
#[test]
fn fr_hub_007_a_file_of_another_session_is_refused() {
    let id = || "a".to_owned();
    assert_eq!(expect_session(id(), None).expect("any"), "a");
    assert_eq!(expect_session(id(), Some("a")).expect("same"), "a");
    let refused = expect_session(id(), Some("b")).expect_err("other");
    assert!(refused.starts_with(REFUSED), "{refused}");
}

/// FR-DATA-005 "File with a damaged header": SQLite opens such a file, and
/// its integrity check finds no problem. The import then failed with a
/// server error.
#[test]
fn fr_data_005_a_file_with_a_damaged_header_is_refused() {
    let (path, mut connection, file) = changed_file("archive-header", "");
    let good = std::fs::read(&file).expect("file");
    assert_eq!(good[63], schema::LATEST_VERSION as u8);
    for (field, offset, values) in [
        ("write version", 18, vec![3, 4, 255]),
        ("text encoding", 59, vec![4, 8, 128]),
        ("schema version", 63, (1..good[63]).collect()),
    ] {
        for value in values {
            let mut bytes = good.clone();
            bytes[offset] = value;
            std::fs::write(&file, bytes).expect("file");
            let answer = check_file(&file).expect_err(field);
            assert!(answer.starts_with(REFUSED), "{field} {value}: {answer}");
            assert!(answer.contains(field), "{field} {value}: {answer}");
        }
    }
    // Each value of each header field gives a refusal or a correct import.
    for offset in 16..100 {
        for value in [0, 1, 2, 4, 128, 255] {
            let mut bytes = good.clone();
            bytes[offset] = value;
            std::fs::write(&file, bytes).expect("file");
            let imported = check_file(&file)
                .and_then(|id| import(&mut connection, &file, &id, OnConflict::Copy).map(|_| ()));
            if let Err(problem) = imported {
                assert!(problem.starts_with(REFUSED), "{offset} {value}: {problem}");
            }
        }
    }
    drop(connection);
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

/// FR-DATA-005 "File with a wrong value": one session with such a
/// value stopped the complete session list, so the import refuses the file.
#[test]
fn fr_data_005_a_file_with_a_wrong_value_is_refused() {
    let path = temp_path("archive-types");
    std::fs::write(&path, V1_FIXTURE).expect("fixture");
    let mut connection = Connection::open(&path).expect("library");
    let version = schema::check(&connection).expect("check");
    schema::migrate(&mut connection, &path, version).expect("migrate");
    let id = "01a1b256-0762-7213-94cc-9b31fb14ea9c";
    let good = export(&path, id, false).expect("export");
    let file = path.with_file_name("session.oosst");
    let stream =
        "INSERT INTO stream(id,session_id,kind,source_json,layout,meta_json,clock_json,created_utc)
        VALUES('s','{id}','{kind}','{}','irregular','{}','{}','2026-12-25T00:00:00Z');
        INSERT INTO stream_chunk(stream_id,chunk_index,t0_us,t1_us,n,codec,data)
        VALUES('s',0,0,1,1,'raw',x'4F534331');";
    let chunk = |t0_us| {
        let data = AimRecord::encode_chunk(t0_us, &[]).expect("chunk");
        let data: String = data.iter().map(|byte| format!("{byte:02X}")).collect();
        stream
            .replace("{id}", id)
            .replace("{kind}", "aim.v1")
            .replace("4F534331", &data)
    };
    for (damage, problem) in [
        (
            "UPDATE session SET summary_json='{'".to_owned(),
            "session.summary_json",
        ),
        (
            "UPDATE session SET target_json='7'".to_owned(),
            "session.target_json",
        ),
        (
            "UPDATE session SET target_json=json_set(target_json,'$.rings[0].diameter_mm',1e300)"
                .to_owned(),
            "session.target_json",
        ),
        (
            "UPDATE session SET snapshot_json=json_set(snapshot_json,'$.faces',json_array(
                json_object('target_id','second','projectile_mm',4.5,
                'target',json_set(target_json,'$.rings[0].diameter_mm',1e9))))"
                .to_owned(),
            "the target second",
        ),
        (
            "UPDATE session SET started_utc=x'FFFF'".to_owned(),
            "session.started_utc",
        ),
        (
            "UPDATE session SET title=CAST(x'41FF' AS TEXT)".to_owned(),
            "session.title",
        ),
        (
            "UPDATE shot SET t_shot_us='late' WHERE rowid=(SELECT min(rowid) FROM shot)".to_owned(),
            "shot.t_shot_us",
        ),
        (
            "UPDATE shot SET t_shot_us=9007199254740993 WHERE rowid=(SELECT min(rowid) FROM shot)"
                .to_owned(),
            "shot.t_shot_us",
        ),
        (
            "UPDATE shot SET x_mm=-1e300 WHERE rowid=(SELECT min(rowid) FROM shot)".to_owned(),
            "shot.x_mm",
        ),
        (
            "UPDATE shot SET snapshot_json=json_set(snapshot_json,'$.t_us',9223372036854775807)
            WHERE rowid=(SELECT min(rowid) FROM shot)"
                .to_owned(),
            "shot.snapshot_json",
        ),
        (
            "UPDATE shot SET snapshot_json=json_set(snapshot_json,'$.number',1000000000000000)
            WHERE rowid=(SELECT min(rowid) FROM shot)"
                .to_owned(),
            "shot.snapshot_json",
        ),
        (
            "UPDATE shot SET snapshot_json=json_set(snapshot_json,'$.metrics',
                json_object('control_ms',7))"
                .to_owned(),
            "below the minimum",
        ),
        (
            "INSERT INTO phase(id,session_id,kind,\"index\",t_start_us,params_json)
            VALUES('p','{id}','match',-1,0,'{}')"
                .replace("{id}", id),
            "phase.index",
        ),
        (
            "UPDATE shot SET id=NULL WHERE rowid=(SELECT max(rowid) FROM shot)".to_owned(),
            "shot.id",
        ),
        (
            stream.replace("{id}", id).replace("{kind}", "aim.v1"),
            "aim.v1",
        ),
        (
            stream.replace("{id}", id).replace("{kind}", "imu.v1"),
            "imu.v1",
        ),
        (
            stream.replace("{id}", id).replace("{kind}", "audio.env.v1"),
            "audio.env.v1",
        ),
        (chunk(1 << 60), "a time is too large"),
        (
            chunk(0) + "UPDATE stream SET meta_json='{\"raw_frame\":{\"width_px\":-1}}'",
            "a wrong frame size",
        ),
    ] {
        std::fs::write(&file, &good).expect("file");
        Connection::open(&file)
            .expect("file")
            .execute_batch(&format!("PRAGMA foreign_keys=OFF; {damage}"))
            .unwrap_or_else(|error| panic!("{damage}: {error}"));
        let answer = check_file(&file).expect_err(&damage);
        assert!(answer.starts_with(REFUSED), "{answer}");
        assert!(answer.contains(problem), "{damage}: {answer}");
    }
    // The same file without damage passes.
    std::fs::write(&file, &good).expect("file");
    assert_eq!(check_file(&file).as_deref(), Ok(id));
    drop(connection);
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}
