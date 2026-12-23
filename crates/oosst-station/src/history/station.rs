//! The persistent station id (FR-NET-004, docs/16 §4.5, docs/17 §3.2).
//! The id is the `app_setting` row with the key `station.id`. The
//! station makes it once. `welcome.data.station.id`, the mDNS TXT record
//! and `GET /api/v1/network` use it.

use super::schema::NOW_UTC;
use rusqlite::{params, Connection};
use serde_json::Value;

/// The `app_setting` key of the station id.
pub const KEY: &str = "station.id";

/// Gives the stored station id. If no id is stored, it stores
/// `candidate` first. A stored value that is not a UUID text is an
/// error: the station does not replace it.
pub fn station_id(connection: &Connection, candidate: &str) -> Result<Value, String> {
    let error = |error: rusqlite::Error| error.to_string();
    connection
        .execute(
            &format!(
                "INSERT INTO app_setting(key,value_json,updated_utc) VALUES(?1,?2,{NOW_UTC})
                ON CONFLICT(key) DO NOTHING"
            ),
            params![KEY, Value::from(candidate).to_string()],
        )
        .map_err(error)?;
    let text: String = connection
        .query_row(
            "SELECT value_json FROM app_setting WHERE key=?1",
            [KEY],
            |row| row.get(0),
        )
        .map_err(error)?;
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::String(id)) if uuid::Uuid::parse_str(&id).is_ok() => Ok(Value::String(id)),
        _ => Err(format!("app_setting {KEY} is not a UUID text: {text}")),
    }
}

/// Writes the station id of the library `from` to the library `to`. The id
/// belongs to the station, not to the content of a backup (FR-NET-004).
/// Without an id in `from`, `to` does not change.
pub fn copy(from: &Connection, to: &Connection) -> Result<(), String> {
    use rusqlite::OptionalExtension;
    let error = |error: rusqlite::Error| error.to_string();
    let text: Option<String> = from
        .query_row(
            "SELECT value_json FROM app_setting WHERE key=?1",
            [KEY],
            |row| row.get(0),
        )
        .optional()
        .map_err(error)?;
    let Some(text) = text else {
        return Ok(());
    };
    to.execute(
        &format!(
            "INSERT INTO app_setting(key,value_json,updated_utc) VALUES(?1,?2,{NOW_UTC})
            ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json,
                updated_utc=excluded.updated_utc"
        ),
        params![KEY, text],
    )
    .map(|_| ())
    .map_err(error)
}

#[cfg(test)]
mod tests {
    use crate::history::HistoryStore;
    use rusqlite::{Connection, OpenFlags};

    #[tokio::test]
    async fn fr_net_004_station_id_is_persistent() {
        let folder =
            std::env::temp_dir().join(format!("oosst-station-id-{}", uuid::Uuid::now_v7()));
        let path = folder.join("oosst.db");
        let candidate = || uuid::Uuid::now_v7().to_string();
        let (store, writer) = HistoryStore::open(path.clone()).expect("library");
        let first = writer.station_id(candidate()).await.expect("id");
        assert!(uuid::Uuid::parse_str(&first).is_ok(), "{first}");
        // Each later call gives the same id.
        assert_eq!(writer.station_id(candidate()).await.expect("id"), first);
        writer.close().await.expect("close");
        drop((store, writer));
        // The id stays after a restart of the station.
        let (_store, writer) = HistoryStore::open(path.clone()).expect("library");
        assert_eq!(writer.station_id(candidate()).await.expect("id"), first);
        let library =
            Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).expect("library");
        let stored: String = library
            .query_row(
                "SELECT value_json FROM app_setting WHERE key='station.id'",
                [],
                |row| row.get(0),
            )
            .expect("row");
        assert_eq!(stored, serde_json::to_string(&first).expect("json"));
        // A damaged value is not replaced: the station reports it.
        writer.close().await.expect("close");
        drop(writer);
        let damaged = Connection::open(&path).expect("library");
        damaged
            .execute(
                "UPDATE app_setting SET value_json='42' WHERE key='station.id'",
                [],
            )
            .expect("update");
        drop(damaged);
        let (_store, writer) = HistoryStore::open(path).expect("library");
        assert!(writer.station_id(candidate()).await.is_err());
        let _ = std::fs::remove_dir_all(folder);
    }
}
