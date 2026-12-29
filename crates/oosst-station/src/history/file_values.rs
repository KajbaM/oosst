//! The check of the values in a session file (FR-DATA-005, docs/16 §7).
//!
//! SQLite stores a value of each type in each column. The station reads a
//! column with one type, and one session that it cannot read stops the
//! complete session list. Thus the import refuses a file with such a value.
//! A target definition of a file gets the same check as a custom target,
//! because the scoring expects a valid one.

use super::{aim, archive::quoted, archive::refused, error};
use crate::Snapshot;
use rusqlite::types::ValueRef;
use rusqlite::Connection;

struct Column {
    name: String,
    /// The declared type in capital letters.
    kind: String,
    required: bool,
}

/// True when a column with the declared type `kind` can have `value`.
/// SQLite stores a real number without a fraction as an integer. A column
/// of another type can have each value.
fn has_type(kind: &str, value: ValueRef<'_>) -> bool {
    match (kind, value) {
        (_, ValueRef::Null)
        | ("INTEGER", ValueRef::Integer(_))
        | ("REAL", ValueRef::Real(_) | ValueRef::Integer(_))
        | ("BLOB", ValueRef::Blob(_)) => true,
        (_, ValueRef::Text(bytes)) if std::str::from_utf8(bytes).is_err() => false,
        ("TEXT", ValueRef::Text(_)) => true,
        ("INTEGER" | "REAL" | "BLOB" | "TEXT", _) => false,
        _ => true,
    }
}

/// True for a column that holds a JSON text.
fn is_json(name: &str) -> bool {
    name == "json" || name.ends_with("_json")
}

/// True when `value` of the column `column` of `table` is not JSON, or not
/// a valid target definition.
fn wrong_json(table: &str, column: &str, value: ValueRef<'_>) -> bool {
    let ValueRef::Text(bytes) = value else {
        return false;
    };
    match (table, column) {
        ("session", "target_json") | ("target_definition", "json") => {
            !std::str::from_utf8(bytes).is_ok_and(|text| oosst_core::Target::load(text).is_ok())
        }
        _ if is_json(column) => serde_json::from_slice::<serde::de::IgnoredAny>(bytes).is_err(),
        _ => false,
    }
}

fn tables(connection: &Connection) -> rusqlite::Result<Vec<String>> {
    connection
        .prepare(
            "SELECT name FROM sqlite_master WHERE type='table'
            AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )?
        .query_map([], |row| row.get(0))?
        .collect()
}

fn columns(connection: &Connection, table: &str) -> rusqlite::Result<Vec<Column>> {
    connection
        .prepare("SELECT name,upper(type),\"notnull\"!=0 OR pk!=0 FROM pragma_table_info(?1)")?
        .query_map([table], |row| {
            Ok(Column {
                name: row.get(0)?,
                kind: row.get(1)?,
                required: row.get(2)?,
            })
        })?
        .collect()
}

/// The first column of `table` with a value that the station cannot read.
fn wrong_column(connection: &Connection, table: &str) -> rusqlite::Result<Option<String>> {
    let columns = columns(connection, table)?;
    let name = table;
    let names: Vec<String> = columns.iter().map(|column| column.name.clone()).collect();
    let table = quoted(&[table.to_owned()]);
    let mut statement = connection.prepare(&format!("SELECT {} FROM {table}", quoted(&names)))?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        for (index, column) in columns.iter().enumerate() {
            let value = row.get_ref(index)?;
            if !has_type(&column.kind, value)
                || (column.required && value == ValueRef::Null)
                || wrong_json(name, &column.name, value)
            {
                return Ok(Some(column.name.clone()));
            }
        }
    }
    Ok(None)
}

/// Refuses a file with a damaged page or index, and a file with a value
/// that its column cannot have: a wrong type, a text that is not UTF-8 or
/// not JSON, a wrong target definition, or no value in a required column.
pub(super) fn check_values(connection: &Connection) -> Result<(), String> {
    let unreadable = |problem| refused(&error(problem));
    let integrity: String = connection
        .query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))
        .map_err(unreadable)?;
    if integrity != "ok" {
        return Err(refused(&format!(
            "the file is damaged: {integrity}. Export the session again from History"
        )));
    }
    for table in tables(connection).map_err(unreadable)? {
        if let Some(column) = wrong_column(connection, &table).map_err(unreadable)? {
            return Err(refused(&format!(
                "the file is damaged: {table}.{column} has a wrong value. \
                Export the session again from History"
            )));
        }
    }
    Ok(())
}

/// Refuses a session with a wrong target definition of a target swap. The
/// recompute after the import scores the shots with each definition.
pub(super) fn check_faces(snapshot: &Snapshot) -> Result<(), String> {
    for face in &snapshot.faces {
        oosst_core::Target::load(&face.target.to_string()).map_err(|problem| {
            refused(&format!(
                "the file is damaged: the target {} has a wrong value ({problem}). \
                Export the session again from History",
                face.target_id
            ))
        })?;
    }
    Ok(())
}

/// Refuses a file with a stream chunk that does not decode. The file has
/// the current schema.
pub(super) fn check_chunks(connection: &Connection) -> Result<(), String> {
    let unreadable = |problem| refused(&error(problem));
    let mut statement = connection
        .prepare(
            "SELECT s.kind,s.rate_hz,c.data FROM stream_chunk c JOIN stream s ON s.id=c.stream_id
            ORDER BY c.stream_id,c.chunk_index",
        )
        .map_err(unreadable)?;
    let mut rows = statement.query([]).map_err(unreadable)?;
    while let Some(row) = rows.next().map_err(unreadable)? {
        let kind: String = row.get(0).map_err(unreadable)?;
        let rate_hz: Option<f64> = row.get(1).map_err(unreadable)?;
        let data: Vec<u8> = row.get(2).map_err(unreadable)?;
        aim::check_chunk(&kind, rate_hz, &data).map_err(|problem| {
            refused(&format!(
                "the file is damaged: a part of the stream {kind} does not decode ({problem}). \
                Export the session again from History"
            ))
        })?;
    }
    Ok(())
}
