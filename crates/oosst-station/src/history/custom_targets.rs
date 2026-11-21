//! Custom targets (FR-SCO-008; docs/16 §4.2, docs/17 §4.3). The writer
//! thread stores the rows. Reads use read-only connections. The REST
//! handler validates each document with the core before it sends a write,
//! so the table holds only valid documents.

use super::{error, schema::NOW_UTC, HistoryStore};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde_json::{json, Value};

const COLUMNS: &str = "id,name,json,version,created_utc,updated_utc";

/// A row as JSON: `{id, name, version, created_utc, updated_utc, target}`.
fn record(row: &Row<'_>) -> rusqlite::Result<Value> {
    let text: String = row.get(2)?;
    Ok(json!({
        "id": row.get::<_, String>(0)?,
        "name": row.get::<_, String>(1)?,
        "version": row.get::<_, i64>(3)?,
        "created_utc": row.get::<_, String>(4)?,
        "updated_utc": row.get::<_, String>(5)?,
        "target": serde_json::from_str::<Value>(&text).unwrap_or(Value::Null),
    }))
}

fn read(connection: &Connection, id: &str) -> Result<Option<Value>, String> {
    connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM target_definition WHERE id=?1"),
            [id],
            record,
        )
        .optional()
        .map_err(error)
}

/// Stores a new custom target (version 1) and returns its row.
pub(super) fn insert(
    connection: &Connection,
    id: &str,
    name: &str,
    json: &str,
) -> Result<Value, String> {
    connection
        .execute(
            &format!(
                "INSERT INTO target_definition(id,name,json,version,created_utc,updated_utc)
                VALUES(?1,?2,?3,1,{NOW_UTC},{NOW_UTC})"
            ),
            params![id, name, json],
        )
        .map_err(error)?;
    read(connection, id)?.ok_or_else(|| "The new target was not stored".to_owned())
}

/// Replaces the document and the name and adds 1 to the version. Returns
/// `Null` for an unknown id.
pub(super) fn update(
    connection: &Connection,
    id: &str,
    name: &str,
    json: &str,
) -> Result<Value, String> {
    let changed = connection
        .execute(
            &format!(
                "UPDATE target_definition SET name=?2,json=?3,version=version+1,
                updated_utc={NOW_UTC} WHERE id=?1"
            ),
            params![id, name, json],
        )
        .map_err(error)?;
    if changed == 0 {
        return Ok(Value::Null);
    }
    read(connection, id).map(Option::unwrap_or_default)
}

/// Deletes a custom target. Returns true when the row existed. Saved
/// sessions keep their copy in `session.target_json`.
pub(super) fn delete(connection: &Connection, id: &str) -> Result<Value, String> {
    connection
        .execute("DELETE FROM target_definition WHERE id=?1", [id])
        .map(|count| Value::Bool(count > 0))
        .map_err(error)
}

impl HistoryStore {
    /// The custom targets, ordered by name.
    pub fn custom_targets(&self) -> Result<Vec<Value>, String> {
        let connection = self.reader()?;
        let rows = connection
            .prepare(&format!(
                "SELECT {COLUMNS} FROM target_definition ORDER BY name COLLATE NOCASE,id"
            ))
            .map_err(error)?
            .query_map([], record)
            .map_err(error)?
            .collect::<Result<_, _>>()
            .map_err(error);
        rows
    }
}
