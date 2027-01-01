//! The check of the values in a session file (FR-DATA-005, docs/16 §7).
//!
//! SQLite stores a value of each type in each column. The station reads a
//! column with one type, and one session that it cannot read stops the
//! complete session list. Thus the import refuses a file with such a value.
//! A target definition of a file gets the same check as a custom target,
//! because the scoring expects a valid one.

use super::{aim, archive::quoted, archive::refused, error};
use crate::Snapshot;
use oosst_core::session_stats::SessionShot;
use rusqlite::types::ValueRef;
use rusqlite::Connection;
use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use std::{io::Read, path::Path};

/// The largest number of a session file, 2^53. A browser reads each integer
/// up to it exactly. As a time in µs, it is 285 years, and the station can
/// add two such times without an overflow.
const MAX_NUMBER: i64 = 1 << 53;

fn is_small(value: i64) -> bool {
    (-MAX_NUMBER..=MAX_NUMBER).contains(&value)
}

fn is_small_real(value: f64) -> bool {
    value.abs() <= MAX_NUMBER as f64
}

/// A JSON text in which no number is larger than [`MAX_NUMBER`].
struct SmallNumbers;

impl<'de> Deserialize<'de> for SmallNumbers {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Self)
    }
}

impl<'de> Visitor<'de> for SmallNumbers {
    type Value = Self;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "a JSON value with numbers up to {MAX_NUMBER}")
    }

    fn visit_unit<E: Error>(self) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_bool<E: Error>(self, _: bool) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_str<E: Error>(self, _: &str) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Self, E> {
        is_small(value)
            .then_some(self)
            .ok_or_else(|| E::custom("a number is too large"))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self, E> {
        self.visit_i64(i64::try_from(value).unwrap_or(i64::MAX))
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Self, E> {
        is_small_real(value)
            .then_some(self)
            .ok_or_else(|| E::custom("a number is too large"))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Self, A::Error> {
        while items.next_element::<Self>()?.is_some() {}
        Ok(self)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<Self, A::Error> {
        while fields.next_entry::<Self, Self>()?.is_some() {}
        Ok(self)
    }
}

struct Column {
    name: String,
    /// The declared type in capital letters.
    kind: String,
    required: bool,
}

/// True when a column with the declared type `kind` can have `value`. A
/// number must not be larger than [`MAX_NUMBER`].
/// SQLite stores a real number without a fraction as an integer. A column
/// of another type can have each value.
fn has_type(kind: &str, value: ValueRef<'_>) -> bool {
    match (kind, value) {
        (_, ValueRef::Null) | ("BLOB", ValueRef::Blob(_)) => true,
        ("INTEGER" | "REAL", ValueRef::Integer(value)) => is_small(value),
        ("REAL", ValueRef::Real(value)) => is_small_real(value),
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

/// True when `value` of the column `column` of `table` is not JSON, has a
/// number that is too large, or is not a valid target definition.
fn wrong_json(table: &str, column: &str, value: ValueRef<'_>) -> bool {
    let ValueRef::Text(bytes) = value else {
        return false;
    };
    match (table, column) {
        ("session", "target_json") | ("target_definition", "json") => {
            !std::str::from_utf8(bytes).is_ok_and(|text| oosst_core::Target::load(text).is_ok())
        }
        _ if is_json(column) => serde_json::from_slice::<SmallNumbers>(bytes).is_err(),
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
/// not JSON, a number that is too large, a wrong target definition, or no
/// value in a required column.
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

/// Refuses a file with a damaged header. `PRAGMA integrity_check` does not
/// read these fields:
///
/// - The write version (byte 18): SQLite reads the file, but each write fails.
/// - The text encoding (bytes 56 to 59): SQLite reads the file, but cannot
///   attach it to the library, which is UTF-8 (1).
/// - The schema version: the migration would do its steps again, or would
///   leave out the missing ones.
pub(super) fn check_header(
    connection: &Connection,
    path: &Path,
    version: u32,
) -> Result<(), String> {
    let unreadable = |problem| refused(&error(problem));
    let mut header = [0; 100];
    std::fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut header))
        .map_err(error)?;
    // The migration writes one row for each version. A file of version 1
    // can have no table or no row.
    let table: bool = connection
        .query_row(
            "SELECT count(*)>0 FROM sqlite_master WHERE type='table' AND name='schema_migration'",
            [],
            |row| row.get(0),
        )
        .map_err(unreadable)?;
    let migrated: Option<u32> = if table {
        connection
            .query_row("SELECT max(version) FROM schema_migration", [], |row| {
                row.get(0)
            })
            .map_err(unreadable)?
    } else {
        None
    };
    let field = if !matches!(header[18], 1 | 2) {
        "write version"
    } else if header[56..60] != [0, 0, 0, 1] {
        "text encoding"
    } else if migrated.unwrap_or(1) != version {
        "schema version"
    } else {
        return Ok(());
    };
    Err(refused(&format!(
        "the file is damaged: wrong {field} in the header. Export the session again from History"
    )))
}

/// Refuses a session with a frame size of its samples that the recompute
/// cannot read.
pub(super) fn check_frame(connection: &Connection, id: &str) -> Result<(), String> {
    aim::raw_frame(connection, id)
        .map(|_| ())
        .map_err(|problem| {
            refused(&format!(
                "the file is damaged: stream.meta_json has a wrong frame size ({problem}). \
            Export the session again from History"
            ))
        })
}

/// Refuses a session with a shot that the statistics cannot read, for
/// example a shot number above 32 bits, and a phase with such an index.
/// The station and the UI give each shot to the core in this form.
pub(super) fn check_shots(
    connection: &Connection,
    id: &str,
    snapshot: &Snapshot,
) -> Result<(), String> {
    let damaged = |place: &str, problem: &str| {
        refused(&format!(
            "the file is damaged: {place} has a wrong value ({problem}). \
            Export the session again from History"
        ))
    };
    for shot in &snapshot.shots {
        serde_json::to_value(shot)
            .and_then(serde_json::from_value::<SessionShot>)
            .map_err(|problem| damaged("shot.snapshot_json", &error(problem)))?;
    }
    // The reads and the recompute use the control time of the metrics.
    let control_ms = super::correction::stored_control_ms(snapshot);
    super::stored_metric_params(connection, id, control_ms)
        .map_err(|problem| damaged("shot.snapshot_json", &problem))?;
    let wrong: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM phase WHERE \"index\" NOT BETWEEN 0 AND ?1)",
            [u32::MAX],
            |row| row.get(0),
        )
        .map_err(|problem| refused(&error(problem)))?;
    if wrong {
        return Err(damaged("phase.index", "not from 0 to 2^32 - 1"));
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

/// Refuses a file with a stream chunk that does not decode or that has a
/// time that is too large. The file has the current schema.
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
        let checked = aim::check_chunk(&kind, rate_hz, &data).and_then(|(first_us, last_us)| {
            (is_small(first_us) && is_small(last_us))
                .then_some(())
                .ok_or_else(|| "a time is too large".to_owned())
        });
        checked.map_err(|problem| {
            refused(&format!(
                "the file is damaged: a part of the stream {kind} does not decode ({problem}). \
                Export the session again from History"
            ))
        })?;
    }
    Ok(())
}
