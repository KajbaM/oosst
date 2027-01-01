//! The collection journal of a hub (FR-HUB-007, docs/16 §4.5). For each
//! session that the hub took from a station, one `app_setting` row holds the
//! `updated_utc` of the station session and of the hub copy at that time.
//! Thus the hub finds a session that changed on the station, a copy that the
//! user changed on the hub, and a copy that the user deleted.
//!
//! The rows are in the library, so a restored backup has the journal that
//! belongs to its sessions.

use super::{error, schema::NOW_UTC, HistoryStore};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// The start of the `app_setting` keys: `hub.collected/<station>/<session>`.
const PREFIX: &str = "hub.collected/";

/// One session of the journal.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// `updated_utc` of the session on the station.
    pub station_utc: String,
    /// `updated_utc` of the hub copy after the import. `None` for a
    /// conflict: the hub did not take the session of the station.
    pub hub_utc: Option<String>,
}

fn key(station_id: &str, session_id: &str) -> String {
    format!("{PREFIX}{station_id}/{session_id}")
}

/// Stores the journal row of `session_id` of `station_id`; `None` deletes it.
pub(super) fn store(
    connection: &Connection,
    station_id: &str,
    session_id: &str,
    entry: Option<&Entry>,
) -> Result<Value, String> {
    let key = key(station_id, session_id);
    let Some(entry) = entry else {
        return connection
            .execute("DELETE FROM app_setting WHERE key=?1", [key])
            .map(|_| Value::Null)
            .map_err(error);
    };
    let text = serde_json::to_string(entry).map_err(|error| error.to_string())?;
    connection
        .execute(
            &format!(
                "INSERT INTO app_setting(key,value_json,updated_utc) VALUES(?1,?2,{NOW_UTC})
                ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json,
                    updated_utc=excluded.updated_utc"
            ),
            params![key, text],
        )
        .map(|_| Value::Null)
        .map_err(error)
}

impl HistoryStore {
    /// The journal of `station_id`: session id to entry. A row that is not
    /// valid is logged and counts as absent.
    pub fn collected(&self, station_id: &str) -> Result<BTreeMap<String, Entry>, String> {
        let prefix = key(station_id, "");
        let start = i64::try_from(prefix.chars().count() + 1).map_err(|error| error.to_string())?;
        let connection = self.reader()?;
        let rows = connection
            .prepare(
                "SELECT substr(key,?2),value_json FROM app_setting WHERE substr(key,1,?2-1)=?1",
            )
            .map_err(error)?
            .query_map(params![prefix, start], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        Ok(rows
            .into_iter()
            .filter_map(|(session, text)| match serde_json::from_str(&text) {
                Ok(entry) => Some((session, entry)),
                Err(error) => {
                    tracing::warn!(%session, %error, "unreadable row in the collection journal");
                    None
                }
            })
            .collect())
    }

    /// The status and `updated_utc` of the session row `id`, without a read
    /// of its content: a damaged session has them too.
    pub fn stored_version(&self, id: &str) -> Result<Option<(String, String)>, String> {
        self.reader()?
            .query_row(
                "SELECT status,updated_utc FROM session WHERE id=?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fr_hub_007_the_journal_is_in_the_library() {
        let folder = std::env::temp_dir().join(format!("oosst-journal-{}", uuid::Uuid::now_v7()));
        let path = folder.join("oosst.db");
        let (store, writer) = HistoryStore::open(path.clone()).expect("library");
        let entry = |station: &str, hub: Option<&str>| Entry {
            station_utc: station.to_owned(),
            hub_utc: hub.map(str::to_owned),
        };
        let write = |station: &str, session: &str, entry: Entry| {
            writer.collected(station.to_owned(), session.to_owned(), entry)
        };
        write("s-1", "a", entry("t1", Some("t1"))).await.expect("a");
        write("s-1", "a", entry("t2", None)).await.expect("a again");
        write("s-1", "b", entry("t3", Some("t4"))).await.expect("b");
        // A longer station id with the same start is another station.
        write("s-10", "c", entry("t5", None)).await.expect("c");
        let journal = store.collected("s-1").expect("journal");
        assert_eq!(
            journal.into_iter().collect::<Vec<_>>(),
            [
                ("a".to_owned(), entry("t2", None)),
                ("b".to_owned(), entry("t3", Some("t4"))),
            ]
        );
        let forget = writer.forget_collected("s-1".to_owned(), "a".to_owned());
        forget.await.expect("forget");
        let left = store.collected("s-1").expect("journal");
        assert_eq!(left.into_keys().collect::<Vec<_>>(), ["b"]);
        assert_eq!(store.stored_version("a").expect("version"), None);
        writer.close().await.expect("close");
        drop((store, writer));
        let (store, _writer) = HistoryStore::open(path).expect("library");
        assert_eq!(store.collected("s-10").expect("journal").len(), 1);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// A note of the coach changes the session, so a hub collects it again.
    #[tokio::test]
    async fn fr_hub_007_a_note_changes_the_time_of_the_session() {
        use super::super::annotations::{AnnotationChange, NewAnnotation};
        let folder = std::env::temp_dir().join(format!("oosst-note-{}", uuid::Uuid::now_v7()));
        let (store, writer) = HistoryStore::open(folder.join("oosst.db")).expect("library");
        let snapshot = crate::Snapshot {
            session_id: Some("a".to_owned()),
            status: "ended".to_owned(),
            title: "Lane".to_owned(),
            target_id: "issf_10m_air_pistol".to_owned(),
            input_mode: "simulator".to_owned(),
            ..Default::default()
        };
        writer.save(snapshot, Vec::new()).await.expect("save");
        let before = store.stored_version("a").expect("read").expect("session");
        assert_eq!(before.0, "ended");
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        let note = AnnotationChange::Add(NewAnnotation {
            shot: None,
            t_us: None,
            text: "Good hold".to_owned(),
            author_role: "coach",
            client_name: "Tablet".to_owned(),
        });
        writer.annotate("a".to_owned(), note).await.expect("note");
        let after = store.stored_version("a").expect("read").expect("session");
        assert!(after.1 > before.1, "{before:?} {after:?}");
        let _ = std::fs::remove_dir_all(folder);
    }
}
