//! `.oosst` session files (FR-DATA-004, FR-DATA-005; docs/16 §7).
//!
//! A session file is a SQLite file with the library schema and exactly one
//! session with its rows and its dependencies (shooter, equipment profile,
//! calibration profile with versions, custom target). Export copies the
//! rows with `ATTACH`. Import checks the file, then adds the rows in one
//! transaction on the writer connection. An import as a copy gives the
//! session and each of its rows a new id (`21` Q-DATA-12).

use super::{error, file_values, schema};
use rusqlite::types::ValueRef;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

/// Columns of the session row that only the library uses; they do not
/// change the identity of a session. `updated_utc` is the time of the last
/// write: the session actor saves the session that it holds every
/// `storage.stream_flush_ms`, also when nothing changed (FR-DATA-005).
const LIBRARY_ONLY: [&str; 2] = ["discard_after_utc", "updated_utc"];

/// Rows that hang on a session child, not on the session: `(table, filter)`.
/// `?1` is the session id; `{s}` is the source schema.
const GRANDCHILDREN: [(&str, &str); 2] = [
    (
        "shot_metric",
        "shot_id IN (SELECT id FROM {s}.shot WHERE session_id=?1)",
    ),
    (
        "stream_chunk",
        "stream_id IN (SELECT id FROM {s}.stream WHERE session_id=?1)",
    ),
];

/// Columns that hold the id of a row of the same session: `(table,
/// column)`; `*` matches every table. The `id` column of a session row is
/// mapped too. A copy maps these columns to the new ids (docs/16 §7).
const ID_COLUMNS: [(&str, &str); 11] = [
    ("*", "session_id"),
    ("shot", "series_id"),
    ("shot", "episode_id"),
    ("shot", "sound_event_id"),
    ("series", "phase_id"),
    ("episode", "shot_id"),
    ("sound_event", "shot_id"),
    ("sound_event", "snippet_attachment_id"),
    ("annotation", "shot_id"),
    ("shot_metric", "shot_id"),
    ("stream_chunk", "stream_id"),
];

/// Columns that refer to library rows or to catalogue ids, not to rows of
/// the session. A copy keeps them.
const LIBRARY_REFERENCES: [&str; 8] = [
    "shooter_id",
    "equipment_id",
    "target_id",
    "calibration_profile_id",
    "calib_version_id",
    "version_id",
    "profile_id",
    "discipline_id",
];

/// JSON columns with a top-level `session_id`: `(table, column)`. A copy
/// writes the new session id into them.
const JSON_SESSION_ID: [(&str, &str); 2] = [
    ("session", "snapshot_json"),
    ("audit_entry", "payload_json"),
];

/// The error of an import that would replace the session that runs in
/// Live (FR-DATA-005, A5). The API answers 409.
pub const ACTIVE: &str = "The session is active in Live. End the session, then replace it.";

/// The conflict choice of an import (FR-DATA-005, docs/16 §7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnConflict {
    /// A different stored session gives the `conflict` answer.
    Ask,
    /// The file overwrites the stored session.
    Replace,
    /// The file overwrites the stored session only while the session has
    /// this `updated_utc` and is not deleted. Each other state, also a
    /// library without the session, gives the `conflict` answer (FR-HUB-007).
    Update(String),
    /// The file becomes a new session with new ids (Q-DATA-12).
    Copy,
}

fn is_id_column(table: &str, column: &str) -> bool {
    column == "id"
        || ID_COLUMNS
            .iter()
            .any(|(t, c)| (*t == "*" || *t == table) && *c == column)
}

/// The calibration profiles of a session: its own one and the ones of its
/// calibration events. A target swap adds the profile of the new target
/// (docs/12 §3.4).
macro_rules! session_profiles {
    () => {
        "SELECT calibration_profile_id FROM {s}.session WHERE id=?1 UNION
        SELECT v.profile_id FROM {s}.calibration_version v JOIN {s}.calibration_event e
            ON e.version_id=v.id WHERE e.session_id=?1"
    };
}

/// Dependencies of a session: `(table, filter)`.
const DEPENDENCIES: [(&str, &str); 5] = [
    (
        "shooter",
        "id=(SELECT shooter_id FROM {s}.session WHERE id=?1)",
    ),
    (
        "equipment_profile",
        concat!(
            "id IN (SELECT equipment_id FROM {s}.session WHERE id=?1 UNION
            SELECT equipment_id FROM {s}.calibration_profile WHERE id IN (",
            session_profiles!(),
            "))"
        ),
    ),
    (
        "target_definition",
        "id IN (SELECT target_id FROM {s}.session WHERE id=?1 UNION
            SELECT target_id FROM {s}.shot WHERE session_id=?1)",
    ),
    (
        "calibration_profile",
        concat!("id IN (", session_profiles!(), ")"),
    ),
    (
        "calibration_version",
        concat!("profile_id IN (", session_profiles!(), ")"),
    ),
];

fn columns(connection: &Connection, schema_name: &str, table: &str) -> Result<Vec<String>, String> {
    connection
        .prepare("SELECT name FROM pragma_table_info(?1, ?2) ORDER BY cid")
        .map_err(error)?
        .query_map(params![table, schema_name], |row| row.get(0))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)
}

/// A column list with each name in double quotes (`index` is a keyword).
pub(super) fn quoted(names: &[String]) -> String {
    names
        .iter()
        .map(|name| format!("\"{}\"", name.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(",")
}

/// The tables of the library `main` with a `session_id` column, except
/// `session`. The list never comes from a session file: a file could name
/// each table of the library, for example `paired_client`, and add a client
/// (FR-DATA-005, `session-file-limits`).
fn session_tables(connection: &Connection) -> Result<Vec<String>, String> {
    let tables: Vec<String> = connection
        .prepare(
            "SELECT name FROM main.sqlite_master WHERE type='table'
             AND name NOT LIKE 'sqlite_%' AND name!='session' ORDER BY name",
        )
        .map_err(error)?
        .query_map([], |row| row.get(0))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    let mut out = Vec::new();
    for table in tables {
        if columns(connection, "main", &table)?
            .iter()
            .any(|name| name == "session_id")
        {
            out.push(table);
        }
    }
    // Parents first, so the deferred foreign keys hold at the commit.
    out.sort_by_key(|table| match table.as_str() {
        "shot" | "stream" | "episode" | "phase" => 0,
        _ => 1,
    });
    Ok(out)
}

/// Copies the rows of `table` that match `filter` from `from` to `to`.
fn copy(
    connection: &Connection,
    from: &str,
    to: &str,
    table: &str,
    filter: &str,
    id: &str,
) -> Result<usize, String> {
    let source = columns(connection, from, table)?;
    let shared: Vec<String> = columns(connection, to, table)?
        .into_iter()
        .filter(|name| source.contains(name))
        .collect();
    if shared.is_empty() {
        return Ok(0);
    }
    let list = quoted(&shared);
    let filter = filter.replace("{s}", from);
    connection
        .execute(
            &format!("INSERT OR IGNORE INTO {to}.{table}({list}) SELECT {list} FROM {from}.{table} WHERE {filter}"),
            [id],
        )
        .map_err(error)
}

/// The session file of the session `id` of the library at `library`.
/// Streams of a physiology kind are left out unless `include_physiology`
/// (NFR-SEC-006). The file is made in memory: an export must also work
/// when the disk of the station is full (NFR-REL-014).
pub fn export(library: &Path, id: &str, include_physiology: bool) -> Result<Vec<u8>, String> {
    let mut connection = Connection::open_in_memory().map_err(error)?;
    schema::migrate_copy(&mut connection, 0)?;
    connection
        .execute("ATTACH DATABASE ?1 AS src", [library.to_string_lossy()])
        .map_err(error)?;
    let found: bool = connection
        .query_row(
            "SELECT count(*)=1 FROM src.session WHERE id=?1",
            [id],
            |row| row.get(0),
        )
        .map_err(error)?;
    if !found {
        return Err("Session not found".to_owned());
    }
    let transaction = connection.transaction().map_err(error)?;
    for (table, filter) in DEPENDENCIES {
        copy(&transaction, "src", "main", table, filter, id)?;
    }
    copy(&transaction, "src", "main", "session", "id=?1", id)?;
    for table in session_tables(&transaction)? {
        copy(&transaction, "src", "main", &table, "session_id=?1", id)?;
    }
    for (table, filter) in GRANDCHILDREN {
        copy(&transaction, "src", "main", table, filter, id)?;
    }
    // The stored session is not discarded in the file.
    transaction
        .execute("UPDATE main.session SET discard_after_utc=NULL", [])
        .map_err(error)?;
    if !include_physiology {
        let kinds = physiology_kinds();
        transaction
            .execute_batch(&format!(
                "DELETE FROM main.stream_chunk WHERE stream_id IN
                 (SELECT id FROM main.stream WHERE kind IN ({kinds}));
                 DELETE FROM main.stream WHERE kind IN ({kinds});"
            ))
            .map_err(error)?;
    }
    transaction.commit().map_err(error)?;
    connection
        .execute("DETACH DATABASE src", [])
        .map_err(error)?;
    let file = connection.serialize(rusqlite::MAIN_DB).map_err(error)?;
    Ok(file.to_vec())
}

/// Checks a session file and migrates it in place (it is a temporary copy).
/// Returns the session id.
pub fn check_file(path: &Path) -> Result<String, String> {
    let mut connection = Connection::open(path).map_err(error)?;
    check_objects(&connection)?;
    // A newer schema gives the "install a newer station" text (NFR-DATA-002).
    let version = schema::check(&connection).map_err(|error| refused(&error))?;
    let application: u32 = connection
        .pragma_query_value(None, "application_id", |row| row.get(0))
        .map_err(error)?;
    if version == 0 || application != schema::APPLICATION_ID {
        return Err(not_a_session_file());
    }
    file_values::check_header(&connection, path, version)?;
    file_values::check_values(&connection)?;
    schema::migrate_copy(&mut connection, version)?;
    file_values::check_chunks(&connection)?;
    // The file can come from a running session. In this library nobody
    // records it, so it is a recovered session (NFR-REL-017).
    super::recover_interrupted(&connection)?;
    let ids: Vec<String> = connection
        .prepare("SELECT id FROM session")
        .map_err(error)?
        .query_map([], |row| row.get(0))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    match ids.as_slice() {
        [id] => match super::stored::read(&connection, id) {
            Ok(Some(snapshot)) => file_values::check_faces(&snapshot)
                .and_then(|()| file_values::check_shots(&connection, id, &snapshot))
                .and_then(|()| file_values::check_frame(&connection, id))
                .map(|()| id.clone()),
            Ok(None) => Err(refused("the file has no session")),
            Err(problem) => Err(refused(&problem)),
        },
        _ => Err(refused(&format!(
            "the file has {} sessions, not 1. Export the session again from History",
            ids.len()
        ))),
    }
}

/// The refusal of a file of another kind.
pub fn not_a_session_file() -> String {
    refused("not an OOSST session file. Select a .oosst file that the History Export menu made")
}

/// Refuses the checked file of the session `id` when the caller asked for
/// the session `expected`.
pub fn expect_session(id: String, expected: Option<&str>) -> Result<String, String> {
    match expected {
        Some(expected) if expected != id => Err(refused(&format!(
            "the file has the session {id}, not {expected}"
        ))),
        _ => Ok(id),
    }
}

/// Refuses a file with a view, a trigger or a virtual table that a library
/// does not have. A view can have the name of a table and run a query
/// without an end, and a trigger runs at a write of the migration.
fn check_objects(connection: &Connection) -> Result<(), String> {
    type Object = (String, String, String);
    let objects = |connection: &Connection| -> Result<Vec<Object>, String> {
        connection
            .prepare(
                "SELECT type,name,COALESCE(sql,'') FROM sqlite_master
                WHERE type IN ('view','trigger')
                OR (type='table' AND upper(ltrim(sql)) NOT LIKE 'CREATE TABLE%')",
            )
            .map_err(|problem| refused(&error(problem)))?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .map_err(|problem| refused(&error(problem)))?
            .collect::<Result<_, _>>()
            .map_err(|problem| refused(&error(problem)))
    };
    let found = objects(connection)?;
    if found.is_empty() {
        return Ok(());
    }
    let mut library = Connection::open_in_memory().map_err(error)?;
    schema::migrate_copy(&mut library, 0)?;
    let known = objects(&library)?;
    match found.iter().find(|object| !known.contains(object)) {
        Some((kind, name, _)) => Err(refused(&format!(
            "the file has the {kind} {name:?}, which no OOSST session file has"
        ))),
        None => Ok(()),
    }
}

/// The most bytes of a session file. The file holds the streams; 1 GiB covers
/// long sessions.
pub const MAX_FILE_BYTES: usize = 1 << 30;

/// The prefix of a refused file; the handler answers 400.
pub const REFUSED: &str = "Refused session file: ";

pub(super) fn refused(reason: &str) -> String {
    format!("{REFUSED}{reason}")
}

fn row_hash(row: &rusqlite::Row<'_>, count: usize) -> rusqlite::Result<[u8; 32]> {
    let mut hasher = Sha256::new();
    for index in 0..count {
        match row.get_ref(index)? {
            ValueRef::Null => hasher.update([0u8]),
            ValueRef::Integer(value) => {
                hasher.update([1u8]);
                hasher.update(value.to_le_bytes());
            }
            ValueRef::Real(value) => {
                hasher.update([2u8]);
                hasher.update(value.to_le_bytes());
            }
            ValueRef::Text(bytes) | ValueRef::Blob(bytes) => {
                hasher.update([3u8]);
                hasher.update((bytes.len() as u64).to_le_bytes());
                hasher.update(bytes);
            }
        }
    }
    Ok(hasher.finalize().into())
}

/// The content digest of the session `id` in `schema_name`: the session row
/// without the library-only columns and the rows of every child table.
fn digest(connection: &Connection, schema_name: &str, id: &str) -> Result<[u8; 32], String> {
    let mut parts: Vec<(String, String, Vec<String>)> = vec![(
        "session".to_owned(),
        "id=?1".to_owned(),
        columns(connection, schema_name, "session")?
            .into_iter()
            .filter(|name| !LIBRARY_ONLY.contains(&name.as_str()))
            .collect(),
    )];
    for table in session_tables(connection)? {
        let list = columns(connection, schema_name, &table)?;
        parts.push((table, "session_id=?1".to_owned(), list));
    }
    for (table, filter) in GRANDCHILDREN {
        let list = columns(connection, schema_name, table)?;
        parts.push((table.to_owned(), filter.replace("{s}", schema_name), list));
    }
    let mut total = Sha256::new();
    for (table, filter, list) in parts {
        let mut rows: Vec<[u8; 32]> = connection
            .prepare(&format!(
                "SELECT {} FROM {schema_name}.{table} WHERE {filter}",
                quoted(&list)
            ))
            .map_err(error)?
            .query_map([id], |row| row_hash(row, list.len()))
            .map_err(error)?
            .collect::<Result<_, _>>()
            .map_err(error)?;
        rows.sort_unstable();
        total.update(table.as_bytes());
        total.update((rows.len() as u64).to_le_bytes());
        for row in rows {
            total.update(row);
        }
    }
    Ok(total.finalize().into())
}

fn heading(connection: &Connection, schema_name: &str, id: &str) -> Result<Value, String> {
    connection
        .query_row(
            &format!("SELECT title, started_utc FROM {schema_name}.session WHERE id=?1"),
            [id],
            |row| Ok(json!({"title": row.get::<_, String>(0)?, "started_utc": row.get::<_, String>(1)?})),
        )
        .map_err(error)
}

/// Imports the checked file `path` with the session `id` (FR-DATA-005).
/// Returns `{status: imported|replaced|copied|identical|conflict, id, …}`.
pub fn import(
    connection: &mut Connection,
    path: &Path,
    id: &str,
    on_conflict: OnConflict,
) -> Result<Value, String> {
    // After a panic in an import, the worker continues with this connection,
    // and the former file is still attached. Without one, this step fails.
    let _ = connection.execute("DETACH DATABASE src", []);
    connection
        .execute("ATTACH DATABASE ?1 AS src", [path.to_string_lossy()])
        .map_err(error)?;
    let result = import_attached(connection, id, on_conflict);
    let detached = connection.execute("DETACH DATABASE src", []).map_err(error);
    let value = result?;
    detached?;
    Ok(value)
}

/// Gives a calibration profile of the file the id of the library profile
/// with the same key (equipment, target, distance and print scale). The key
/// is unique in a library, so the library cannot also take the profile of
/// the file. Without this step, the import loses the calibration versions
/// and events of that target. The current version of the library profile
/// stays. The file is a temporary copy.
fn adopt_profiles(connection: &mut Connection) -> Result<(), String> {
    let pairs: Vec<(String, String)> = connection
        .prepare(
            "SELECT f.id,m.id FROM src.calibration_profile f JOIN main.calibration_profile m
            ON m.equipment_id=f.equipment_id AND m.target_id=f.target_id
            AND m.distance_m IS f.distance_m AND m.print_scale IS f.print_scale
            WHERE m.id<>f.id AND f.id NOT IN (SELECT id FROM main.calibration_profile)",
        )
        .map_err(error)?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    if pairs.is_empty() {
        return Ok(());
    }
    let transaction = connection.transaction().map_err(error)?;
    transaction
        .execute_batch(
            "PRAGMA defer_foreign_keys=ON;
            DROP TRIGGER IF EXISTS src.calibration_version_no_update;",
        )
        .map_err(error)?;
    for (old, new) in &pairs {
        for change in [
            "UPDATE src.calibration_profile SET id=?2 WHERE id=?1",
            "UPDATE src.calibration_version SET profile_id=?2 WHERE profile_id=?1",
            "UPDATE src.session SET calibration_profile_id=?2 WHERE calibration_profile_id=?1",
        ] {
            transaction
                .execute(change, params![old, new])
                .map_err(error)?;
        }
    }
    transaction.commit().map_err(error)
}

/// The SQL list of the physiology kinds, for example `'hr.bpm.v1','resp.v1'`.
fn physiology_kinds() -> String {
    oosst_core::stream::StreamKind::ALL
        .into_iter()
        .filter(|kind| kind.is_physiology())
        .map(|kind| format!("'{}'", kind.id()))
        .collect::<Vec<_>>()
        .join(",")
}

/// Adds the physiology streams of the stored session `id` to a file that
/// has none. A normal export leaves them out (NFR-SEC-006), so their
/// absence is no change of the session, and "Replace" must not delete them.
/// The file is a temporary copy.
fn keep_physiology(connection: &mut Connection, id: &str) -> Result<(), String> {
    let streams = format!("session_id=?1 AND kind IN ({})", physiology_kinds());
    let transaction = connection.transaction().map_err(error)?;
    let in_file: bool = transaction
        .query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM src.stream WHERE {streams})"),
            [id],
            |row| row.get(0),
        )
        .map_err(error)?;
    if in_file {
        return Ok(());
    }
    copy(&transaction, "main", "src", "stream", &streams, id)?;
    let chunks = format!("stream_id IN (SELECT id FROM {{s}}.stream WHERE {streams})");
    copy(&transaction, "main", "src", "stream_chunk", &chunks, id)?;
    transaction.commit().map_err(error)
}

/// True when the two sessions differ only by the core version that derived
/// their scores and metrics. The automatic recompute after an update keeps
/// `updated_utc`, and each change of the user sets it. So the file of a
/// session from before an update has no question for the user.
fn only_core_differs(connection: &Connection, id: &str) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT m.updated_utc=f.updated_utc
                AND coalesce(m.computed_with,'')<>coalesce(f.computed_with,'')
            FROM main.session m JOIN src.session f ON f.id=m.id WHERE m.id=?1",
            [id],
            |row| row.get(0),
        )
        .map_err(error)
}

fn import_attached(
    connection: &mut Connection,
    id: &str,
    on_conflict: OnConflict,
) -> Result<Value, String> {
    adopt_profiles(connection)?;
    let stored: Option<(String, String)> = connection
        .query_row(
            "SELECT status,updated_utc FROM main.session WHERE id=?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(error)?;
    let exists = stored.is_some();
    if !exists && matches!(on_conflict, OnConflict::Update(_)) {
        return Ok(json!({"status": "conflict", "id": id, "deleted": true}));
    }
    if let Some((status, updated)) = stored {
        keep_physiology(connection, id)?;
        if digest(connection, "main", id)? == digest(connection, "src", id)?
            || (on_conflict == OnConflict::Ask && only_core_differs(connection, id)?)
        {
            return Ok(json!({"status": "identical", "id": id}));
        }
        let ask = match &on_conflict {
            OnConflict::Ask => true,
            OnConflict::Update(known) => status == "discarded" || updated != *known,
            OnConflict::Replace | OnConflict::Copy => false,
        };
        if ask {
            return Ok(json!({
                "status": "conflict",
                "id": id,
                "deleted": super::removal::can_restore(connection, id)?,
                "stored": heading(connection, "main", id)?,
                "file": heading(connection, "src", id)?,
            }));
        }
    }
    let as_copy = exists && on_conflict == OnConflict::Copy;
    let transaction = connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(error)?;
    transaction
        .execute_batch("PRAGMA defer_foreign_keys=ON;")
        .map_err(error)?;
    if exists && !as_copy {
        transaction
            .execute("DELETE FROM main.aim_sample WHERE session_id=?1", [id])
            .map_err(error)?;
        transaction
            .execute("DELETE FROM main.session WHERE id=?1", [id])
            .map_err(error)?;
    }
    for (table, filter) in DEPENDENCIES {
        copy(&transaction, "src", "main", table, filter, id)?;
    }
    let new_id = if as_copy {
        let new_id = fill_id_map(&transaction, id)?;
        insert_session_rows(&transaction, id, copy_mapped)?;
        add_copy_entry(&transaction, &new_id, id)?;
        transaction
            .execute_batch("DROP TABLE temp.id_map;")
            .map_err(error)?;
        new_id
    } else {
        insert_session_rows(&transaction, id, |connection, table, filter, id| {
            copy(connection, "src", "main", table, filter, id)
        })?;
        id.to_owned()
    };
    transaction.commit().map_err(error)?;
    let status = match (exists, as_copy) {
        (_, true) => "copied",
        (true, false) => "replaced",
        (false, false) => "imported",
    };
    Ok(json!({"status": status, "id": new_id}))
}

/// Inserts the session row of `src`, its child rows and their grandchild
/// rows with `insert(connection, table, filter, id)`.
fn insert_session_rows(
    connection: &Connection,
    id: &str,
    insert: impl Fn(&Connection, &str, &str, &str) -> Result<usize, String>,
) -> Result<(), String> {
    insert(connection, "session", "id=?1", id)?;
    for table in session_tables(connection)? {
        let filter = if table == "calibration_event" {
            "session_id=?1 AND version_id IN (SELECT id FROM main.calibration_version)"
        } else {
            "session_id=?1"
        };
        insert(connection, &table, filter, id)?;
    }
    for (table, filter) in GRANDCHILDREN {
        insert(connection, table, &filter.replace("{s}", "src"), id)?;
    }
    Ok(())
}

/// Fills `temp.id_map(old, new)` with a new UUID v7 for the session `id`
/// of `src` and for each row id of its session tables (Q-DATA-12). Returns
/// the new session id.
fn fill_id_map(connection: &Connection, id: &str) -> Result<String, String> {
    connection
        .execute_batch("CREATE TEMP TABLE id_map(old TEXT PRIMARY KEY, new TEXT NOT NULL UNIQUE);")
        .map_err(error)?;
    let mut old = vec![id.to_owned()];
    for table in session_tables(connection)? {
        if !columns(connection, "src", &table)?
            .iter()
            .any(|name| name == "id")
        {
            continue;
        }
        let ids: Vec<String> = connection
            .prepare(&format!("SELECT id FROM src.{table} WHERE session_id=?1"))
            .map_err(error)?
            .query_map([id], |row| row.get(0))
            .map_err(error)?
            .collect::<Result<_, _>>()
            .map_err(error)?;
        old.extend(ids);
    }
    let mut insert = connection
        .prepare("INSERT INTO temp.id_map(old, new) VALUES(?1, ?2)")
        .map_err(error)?;
    for old in &old {
        insert
            .execute([old.as_str(), uuid::Uuid::now_v7().to_string().as_str()])
            .map_err(error)?;
    }
    connection
        .query_row("SELECT new FROM temp.id_map WHERE old=?1", [id], |row| {
            row.get(0)
        })
        .map_err(error)
}

/// Copies the rows of `src.table` that match `filter` to `main.table` with
/// each id column mapped through `temp.id_map` (docs/16 §7).
fn copy_mapped(
    connection: &Connection,
    table: &str,
    filter: &str,
    id: &str,
) -> Result<usize, String> {
    let source = columns(connection, "src", table)?;
    let shared: Vec<String> = columns(connection, "main", table)?
        .into_iter()
        .filter(|name| source.contains(name))
        .collect();
    if shared.is_empty() {
        return Ok(0);
    }
    // A reference column in neither list could point into the source.
    if let Some(name) = shared.iter().find(|name| {
        name.ends_with("_id")
            && !is_id_column(table, name)
            && !LIBRARY_REFERENCES.contains(&name.as_str())
    }) {
        return Err(format!(
            "Copy import: {table}.{name} is not in ID_COLUMNS or LIBRARY_REFERENCES"
        ));
    }
    let map = |value: &str| {
        format!("COALESCE((SELECT m.new FROM temp.id_map m WHERE m.old={value}),{value})")
    };
    let values: Vec<String> = shared
        .iter()
        .map(|name| {
            let column = format!("s.\"{}\"", name.replace('"', "\"\""));
            if is_id_column(table, name) {
                map(&column)
            } else if JSON_SESSION_ID.contains(&(table, name.as_str())) {
                let old = format!("json_extract({column},'$.session_id')");
                format!(
                    "CASE WHEN json_valid({column}) AND json_type({column},'$.session_id')='text' \
                     THEN json_set({column},'$.session_id',{}) ELSE {column} END",
                    map(&old)
                )
            } else {
                column
            }
        })
        .collect();
    connection
        .execute(
            &format!(
                "INSERT INTO main.{table}({}) SELECT {} FROM src.{table} AS s WHERE {filter}",
                quoted(&shared),
                values.join(",")
            ),
            [id],
        )
        .map_err(error)
}

/// Adds the `import_copy` audit entry `{source_id}` to the copy `new_id`.
fn add_copy_entry(connection: &Connection, new_id: &str, source_id: &str) -> Result<(), String> {
    // A copy of a copy has the entry of the source already.
    let jobs: i64 = connection
        .query_row(
            "SELECT count(*) FROM main.audit_entry WHERE session_id=?1 AND ref LIKE 'import_copy:%'",
            [new_id],
            |row| row.get(0),
        )
        .map_err(error)?;
    connection
        .execute(
            &format!(
                "INSERT INTO main.audit_entry(id,session_id,ref,created_utc,actor,action,payload_json)
                VALUES(?1,?2,?3,{},'station','import_copy',?4)",
                schema::NOW_UTC
            ),
            params![
                uuid::Uuid::now_v7().to_string(),
                new_id,
                format!("import_copy:{jobs}"),
                json!({ "source_id": source_id }).to_string()
            ],
        )
        .map_err(error)?;
    Ok(())
}

#[cfg(test)]
#[path = "archive_tests.rs"]
mod tests;
