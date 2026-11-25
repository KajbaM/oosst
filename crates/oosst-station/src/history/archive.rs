//! `.oosst` session files (FR-DATA-004, FR-DATA-005; docs/16 §7).
//!
//! A session file is a SQLite file with the library schema and exactly one
//! session with its rows and its dependencies (shooter, equipment profile,
//! calibration profile with versions, custom target). Export copies the
//! rows with `ATTACH`. Import checks the file, then adds the rows in one
//! transaction on the writer connection.

use super::{error, schema};
use rusqlite::types::ValueRef;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

/// Columns of the session row that only the library uses; they do not
/// change the identity of a session.
const LIBRARY_ONLY: [&str; 1] = ["discard_after_utc"];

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

/// Dependencies of a session: `(table, filter)`.
const DEPENDENCIES: [(&str, &str); 5] = [
    (
        "shooter",
        "id=(SELECT shooter_id FROM {s}.session WHERE id=?1)",
    ),
    (
        "equipment_profile",
        "id=(SELECT equipment_id FROM {s}.session WHERE id=?1)",
    ),
    (
        "target_definition",
        "id=(SELECT target_id FROM {s}.session WHERE id=?1)",
    ),
    (
        "calibration_profile",
        "id=(SELECT calibration_profile_id FROM {s}.session WHERE id=?1)",
    ),
    (
        "calibration_version",
        "profile_id=(SELECT calibration_profile_id FROM {s}.session WHERE id=?1)",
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
fn quoted(names: &[String]) -> String {
    names
        .iter()
        .map(|name| format!("\"{}\"", name.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(",")
}

/// The tables of `schema_name` with a `session_id` column, except `session`.
fn session_tables(connection: &Connection, schema_name: &str) -> Result<Vec<String>, String> {
    let tables: Vec<String> = connection
        .prepare(&format!(
            "SELECT name FROM {schema_name}.sqlite_master WHERE type='table'
             AND name NOT LIKE 'sqlite_%' AND name!='session' ORDER BY name"
        ))
        .map_err(error)?
        .query_map([], |row| row.get(0))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    let mut out = Vec::new();
    for table in tables {
        if columns(connection, schema_name, &table)?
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

/// Writes the session `id` of the library at `library` to a new file `out`.
/// Writes the session file. Streams of a physiology kind are left out
/// unless `include_physiology` (NFR-SEC-006).
pub fn export(
    library: &Path,
    id: &str,
    out: &Path,
    include_physiology: bool,
) -> Result<(), String> {
    let mut connection = Connection::open(out).map_err(error)?;
    schema::migrate(&mut connection, out, 0)?;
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
    for table in session_tables(&transaction, "src")? {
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
        for kind in oosst_core::stream::StreamKind::ALL
            .into_iter()
            .filter(|kind| kind.is_physiology())
        {
            transaction
                .execute(
                    "DELETE FROM main.stream_chunk WHERE stream_id IN
                     (SELECT id FROM main.stream WHERE kind=?1)",
                    [kind.id()],
                )
                .map_err(error)?;
            transaction
                .execute("DELETE FROM main.stream WHERE kind=?1", [kind.id()])
                .map_err(error)?;
        }
    }
    transaction.commit().map_err(error)?;
    connection
        .execute("DETACH DATABASE src", [])
        .map_err(error)?;
    Ok(())
}

/// Checks a session file and migrates it in place (it is a temporary copy).
/// Returns the session id.
pub fn check_file(path: &Path) -> Result<String, String> {
    let mut connection = Connection::open(path).map_err(error)?;
    // A newer schema gives the "install a newer station" text (NFR-DATA-002).
    let version = schema::check(&connection).map_err(|error| refused(&error))?;
    let application: u32 = connection
        .pragma_query_value(None, "application_id", |row| row.get(0))
        .map_err(error)?;
    if version == 0 || application != schema::APPLICATION_ID {
        return Err(refused(
            "not an OOSST session file. Select a .oosst file that the History Export menu made",
        ));
    }
    schema::migrate(&mut connection, path, version)?;
    let ids: Vec<String> = connection
        .prepare("SELECT id FROM session")
        .map_err(error)?
        .query_map([], |row| row.get(0))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    match ids.as_slice() {
        [id] => Ok(id.clone()),
        _ => Err(refused(&format!(
            "the file has {} sessions, not 1. Export the session again from History",
            ids.len()
        ))),
    }
}

/// The prefix of a refused file; the handler answers 400.
pub const REFUSED: &str = "Refused session file: ";

fn refused(reason: &str) -> String {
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
    for table in session_tables(connection, schema_name)? {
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
/// Returns `{status: imported|replaced|identical|conflict, id, …}`.
pub fn import(
    connection: &mut Connection,
    path: &Path,
    id: &str,
    replace: bool,
) -> Result<Value, String> {
    connection
        .execute("ATTACH DATABASE ?1 AS src", [path.to_string_lossy()])
        .map_err(error)?;
    let result = import_attached(connection, id, replace);
    let detached = connection.execute("DETACH DATABASE src", []).map_err(error);
    let value = result?;
    detached?;
    Ok(value)
}

fn import_attached(connection: &mut Connection, id: &str, replace: bool) -> Result<Value, String> {
    let exists = connection
        .query_row("SELECT 1 FROM main.session WHERE id=?1", [id], |_| Ok(()))
        .optional()
        .map_err(error)?
        .is_some();
    if exists {
        if digest(connection, "main", id)? == digest(connection, "src", id)? {
            return Ok(json!({"status": "identical", "id": id}));
        }
        if !replace {
            return Ok(json!({
                "status": "conflict",
                "id": id,
                "stored": heading(connection, "main", id)?,
                "file": heading(connection, "src", id)?,
            }));
        }
    }
    let transaction = connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(error)?;
    transaction
        .execute_batch("PRAGMA defer_foreign_keys=ON;")
        .map_err(error)?;
    if exists {
        transaction
            .execute("DELETE FROM main.aim_sample WHERE session_id=?1", [id])
            .map_err(error)?;
        transaction
            .execute("DELETE FROM main.session WHERE id=?1", [id])
            .map_err(error)?;
    }
    for (table, filter) in DEPENDENCIES {
        // A version joins only a profile that the library has with its id.
        let filter = if table == "calibration_version" {
            format!("{filter} AND profile_id IN (SELECT id FROM main.calibration_profile)")
        } else {
            filter.to_owned()
        };
        copy(&transaction, "src", "main", table, &filter, id)?;
    }
    copy(&transaction, "src", "main", "session", "id=?1", id)?;
    for table in session_tables(&transaction, "src")? {
        let filter = if table == "calibration_event" {
            "session_id=?1 AND version_id IN (SELECT id FROM main.calibration_version)"
        } else {
            "session_id=?1"
        };
        copy(&transaction, "src", "main", &table, filter, id)?;
    }
    for (table, filter) in GRANDCHILDREN {
        copy(&transaction, "src", "main", table, filter, id)?;
    }
    transaction.commit().map_err(error)?;
    Ok(json!({"status": if exists { "replaced" } else { "imported" }, "id": id}))
}
