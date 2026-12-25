//! The selected sensors (FR-SEN-002, docs/16 §4.5): one `app_setting` row
//! for each device, with the key `sensor.selected/<device id>`.

use super::{error, schema::NOW_UTC, HistoryStore};
use crate::sensors::Selection;
use rusqlite::{params, Connection};
use serde_json::Value;
use std::collections::BTreeMap;

const PREFIX: &str = "sensor.selected/";

/// Stores the row of the device `id`; `None` deletes it.
pub(super) fn store(
    connection: &Connection,
    id: &str,
    selection: Option<&Selection>,
) -> Result<Value, String> {
    let key = format!("{PREFIX}{id}");
    let result = match selection {
        None => connection.execute("DELETE FROM app_setting WHERE key=?1", [key]),
        Some(selection) => {
            let text = serde_json::to_string(selection).map_err(|error| error.to_string())?;
            connection.execute(
                &format!(
                    "INSERT INTO app_setting(key,value_json,updated_utc) VALUES(?1,?2,{NOW_UTC})
                    ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json,
                        updated_utc=excluded.updated_utc"
                ),
                params![key, text],
            )
        }
    };
    result.map(|_| Value::Null).map_err(error)
}

impl HistoryStore {
    /// The selected sensors: device id to selection. A row that is not
    /// valid is logged and counts as absent.
    pub fn selected_sensors(&self) -> Result<BTreeMap<String, Selection>, String> {
        let connection = self.reader()?;
        let rows = connection
            .prepare("SELECT key,value_json FROM app_setting WHERE substr(key,1,?2)=?1")
            .map_err(error)?
            .query_map(params![PREFIX, PREFIX.len() as i64], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        Ok(rows
            .into_iter()
            .filter_map(|(key, text)| match serde_json::from_str(&text) {
                Ok(selection) => Some((key.strip_prefix(PREFIX)?.to_owned(), selection)),
                Err(error) => {
                    tracing::warn!(%error, "unreadable row of a selected sensor");
                    None
                }
            })
            .collect())
    }
}
