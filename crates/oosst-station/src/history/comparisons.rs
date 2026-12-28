//! The imported comparison results (FR-REP-012, docs/16 §4.5): one
//! `app_setting` row with the document.

use super::{error, schema::NOW_UTC, HistoryStore};
use oosst_core::comparison::ReferenceResults;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

const KEY: &str = "comparisons.imported";

/// Stores the document; `None` deletes it.
pub(super) fn store(
    connection: &Connection,
    document: Option<&ReferenceResults>,
) -> Result<Value, String> {
    let result = match document {
        None => connection.execute("DELETE FROM app_setting WHERE key=?1", [KEY]),
        Some(document) => {
            let text = serde_json::to_string(document).map_err(|error| error.to_string())?;
            connection.execute(
                &format!(
                    "INSERT INTO app_setting(key,value_json,updated_utc) VALUES(?1,?2,{NOW_UTC})
                    ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json,
                        updated_utc=excluded.updated_utc"
                ),
                params![KEY, text],
            )
        }
    };
    result.map(|_| Value::Null).map_err(error)
}

impl HistoryStore {
    /// The imported document. A row that is not valid is logged and counts
    /// as absent.
    pub fn imported_comparisons(&self) -> Result<Option<ReferenceResults>, String> {
        let text: Option<String> = self
            .reader()?
            .query_row(
                "SELECT value_json FROM app_setting WHERE key=?1",
                [KEY],
                |row| row.get(0),
            )
            .optional()
            .map_err(error)?;
        Ok(text.and_then(|text| {
            ReferenceResults::parse(&text)
                .inspect_err(|error| tracing::warn!(%error, "unreadable comparison results"))
                .ok()
        }))
    }
}
