//! Custom and imported session presets (FR-MOD-005; docs/16 §4.2,
//! docs/17 §4.3). The writer thread stores the rows. Reads use read-only
//! connections. The REST handler validates each document with the core
//! before it sends a write, so the table holds only valid documents.

use super::{error, schema::NOW_UTC, HistoryStore};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde_json::{json, Value};

const COLUMNS: &str = "id,name,source,json,created_utc,updated_utc";

/// A validated preset document for a new row.
#[derive(Clone, Debug)]
pub struct NewPreset {
    /// `custom_<uuid>`; the same value as the `id` of the document.
    pub id: String,
    pub name: String,
    /// `custom` or `imported`; the table refuses each other value.
    pub source: &'static str,
    /// The `oosst.preset.v1` document.
    pub json: String,
}

/// A row as JSON: `{id, name, source, created_utc, updated_utc, preset}`.
fn record(row: &Row<'_>) -> rusqlite::Result<Value> {
    let text: String = row.get(3)?;
    Ok(json!({
        "id": row.get::<_, String>(0)?,
        "name": row.get::<_, String>(1)?,
        "source": row.get::<_, String>(2)?,
        "created_utc": row.get::<_, String>(4)?,
        "updated_utc": row.get::<_, String>(5)?,
        "preset": serde_json::from_str::<Value>(&text).unwrap_or(Value::Null),
    }))
}

fn read(connection: &Connection, id: &str) -> Result<Option<Value>, String> {
    connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM mode_preset WHERE id=?1"),
            [id],
            record,
        )
        .optional()
        .map_err(error)
}

/// Stores a new preset and returns its row.
pub(super) fn insert(connection: &Connection, preset: &NewPreset) -> Result<Value, String> {
    connection
        .execute(
            &format!(
                "INSERT INTO mode_preset(id,name,source,json,created_utc,updated_utc)
                VALUES(?1,?2,?3,?4,{NOW_UTC},{NOW_UTC})"
            ),
            params![preset.id, preset.name, preset.source, preset.json],
        )
        .map_err(error)?;
    read(connection, &preset.id)?.ok_or_else(|| "The new preset was not stored".to_owned())
}

/// Replaces the document and the name of a preset. Returns `Null` for an
/// unknown id.
pub(super) fn update(
    connection: &Connection,
    id: &str,
    name: &str,
    json: &str,
) -> Result<Value, String> {
    let changed = connection
        .execute(
            &format!("UPDATE mode_preset SET name=?2,json=?3,updated_utc={NOW_UTC} WHERE id=?1"),
            params![id, name, json],
        )
        .map_err(error)?;
    if changed == 0 {
        return Ok(Value::Null);
    }
    read(connection, id).map(Option::unwrap_or_default)
}

/// Deletes a preset. Returns true when the row existed. Stored sessions
/// keep their copy in `session.mode_preset_json`.
pub(super) fn delete(connection: &Connection, id: &str) -> Result<Value, String> {
    connection
        .execute("DELETE FROM mode_preset WHERE id=?1", [id])
        .map(|count| Value::Bool(count > 0))
        .map_err(error)
}

impl HistoryStore {
    /// The custom and imported presets, ordered by name.
    pub fn mode_presets(&self) -> Result<Vec<Value>, String> {
        let connection = self.reader()?;
        let rows = connection
            .prepare(&format!(
                "SELECT {COLUMNS} FROM mode_preset ORDER BY name COLLATE NOCASE,id"
            ))
            .map_err(error)?
            .query_map([], record)
            .map_err(error)?
            .collect::<Result<_, _>>()
            .map_err(error);
        rows
    }

    /// One custom or imported preset.
    pub fn mode_preset(&self, id: &str) -> Result<Option<Value>, String> {
        read(&self.reader()?, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Snapshot;

    /// FR-MOD-005: a stored session keeps its copy of a custom preset in
    /// `mode_preset_json`. The save request carries the copy. A later
    /// delete of the preset does not change it.
    #[tokio::test]
    async fn fr_mod_005_stored_session_keeps_the_custom_preset() {
        let folder = std::env::temp_dir().join(format!("oosst-presets-{}", uuid::Uuid::now_v7()));
        let path = folder.join("oosst.db");
        let (store, writer) = HistoryStore::open(path.clone()).expect("database");
        let id = crate::presets::custom_id();
        let document = crate::presets::document("free_training").expect("built-in");
        let (preset, json) = crate::presets::checked(document, &id).expect("valid");
        let row = writer
            .preset_create(NewPreset {
                id: id.clone(),
                name: preset.name,
                source: "custom",
                json: json.clone(),
            })
            .await
            .expect("stored");
        assert_eq!(row["preset"]["id"], id.as_str());
        assert_eq!(store.mode_presets().expect("list").len(), 1);
        let session = Snapshot {
            session_id: Some("custom-session".into()),
            status: "ended".into(),
            title: "Custom".into(),
            target_id: "issf_10m_air_pistol".into(),
            input_mode: "simulator".into(),
            preset_id: Some(id.clone()),
            ..Default::default()
        };
        writer
            .commit(super::super::SaveRequest {
                preset_json: Some(json.clone()),
                ..super::super::SaveRequest::new(session)
            })
            .await
            .expect("session");
        assert!(writer.preset_delete(id.clone()).await.expect("deleted"));
        assert!(!writer.preset_delete(id.clone()).await.expect("no error"));
        assert!(store.mode_preset(&id).expect("read").is_none());
        let stored: String = Connection::open(&path)
            .expect("database")
            .query_row(
                "SELECT mode_preset_json FROM session WHERE id='custom-session'",
                [],
                |row| row.get(0),
            )
            .expect("copy");
        assert_eq!(stored, json);
        drop((writer, store));
        let _ = std::fs::remove_dir_all(folder);
    }
}
