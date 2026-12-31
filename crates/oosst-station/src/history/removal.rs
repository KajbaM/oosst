//! Delete a saved session from History with an undo window (FR-REP-008,
//! docs/16 §4.6). The delete is deferred: the row gets
//! `status='discarded'` and `discard_after_utc`. The snapshot keeps the
//! earlier status, so a restore in the window puts it back. A writer timer
//! deletes the expired rows; the station deletes the rest at startup.
//!
//! A discard of the current session (`session.discard`) also writes
//! `status='discarded'`, but its snapshot status is `discarded` too. The
//! session actor deletes those rows, so the timer and the restore skip them.

use super::{error, schema::NOW_UTC};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::time::Duration;

/// The status in the snapshot, or NULL when the data is not valid JSON. The
/// function `json_extract` alone gives an error for the whole statement.
const SNAPSHOT_STATUS: &str =
    "CASE WHEN json_valid(snapshot_json) THEN json_extract(snapshot_json,'$.status') END";

/// Marks an ended or recovered session as deleted until `window` expires.
/// Returns `{id, discard_after_utc, undo_ms}`.
pub(super) fn mark_deleted(
    connection: &Connection,
    id: &str,
    window: Duration,
) -> Result<Value, String> {
    let changed = connection
        .execute(
            "UPDATE session SET status='discarded',
            discard_after_utc=strftime('%Y-%m-%dT%H:%M:%fZ','now',?2)
            WHERE id=?1 AND status IN ('ended','recovered')",
            params![id, format!("+{:.3} seconds", window.as_secs_f64())],
        )
        .map_err(error)?;
    if changed == 0 {
        let status: Option<String> = connection
            .query_row("SELECT status FROM session WHERE id=?1", [id], |row| {
                row.get(0)
            })
            .optional()
            .map_err(error)?;
        return Err(match status.as_deref() {
            None | Some("discarded") => "Session not found".to_owned(),
            Some(_) => "Session is active: end it before you delete it".to_owned(),
        });
    }
    let after: String = connection
        .query_row(
            "SELECT discard_after_utc FROM session WHERE id=?1",
            [id],
            |row| row.get(0),
        )
        .map_err(error)?;
    Ok(json!({"id": id, "discard_after_utc": after,
        "undo_ms": u64::try_from(window.as_millis()).unwrap_or(u64::MAX)}))
}

/// Puts the earlier status back while the undo window is open. Returns
/// `{id, status}`.
pub(super) fn restore(connection: &Connection, id: &str) -> Result<Value, String> {
    let changed = connection
        .execute(
            &format!(
                "UPDATE session SET status={SNAPSHOT_STATUS},
                discard_after_utc=NULL
                WHERE id=?1 AND status='discarded'
                AND {SNAPSHOT_STATUS} IN ('ended','recovered')
                AND discard_after_utc>{NOW_UTC}"
            ),
            [id],
        )
        .map_err(error)?;
    if changed == 0 {
        return Err("Session not found".to_owned());
    }
    let status: String = connection
        .query_row("SELECT status FROM session WHERE id=?1", [id], |row| {
            row.get(0)
        })
        .map_err(error)?;
    Ok(json!({"id": id, "status": status}))
}

/// True for a session deleted from History whose rows are still in the
/// library. The user sees it in no list.
pub(super) fn can_restore(connection: &Connection, id: &str) -> Result<bool, String> {
    connection
        .query_row(
            &format!(
                "SELECT status='discarded' AND {SNAPSHOT_STATUS} IN ('ended','recovered')
                FROM session WHERE id=?1"
            ),
            [id],
            |row| row.get(0),
        )
        .map_err(error)
}

/// The sessions deleted from History whose undo window has expired.
pub(super) fn expired(connection: &Connection) -> Result<Vec<String>, String> {
    connection
        .prepare(&format!(
            "SELECT id FROM session WHERE status='discarded'
            AND {SNAPSHOT_STATUS} IN ('ended','recovered')
            AND discard_after_utc<={NOW_UTC}"
        ))
        .map_err(error)?
        .query_map([], |row| row.get(0))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)
}

#[cfg(test)]
mod tests {
    use super::super::{query::SessionFilter, HistoryStore, RecordedPoint};
    use crate::session_actor::view::AuditRecord;
    use crate::Snapshot;
    use oosst_core::trace::TracePoint;
    use rusqlite::Connection;
    use serde_json::json;
    use std::{
        path::{Path, PathBuf},
        time::{Duration, Instant},
    };

    const TABLES: [&str; 3] = ["shot", "stream", "audit_entry"];

    fn temp_path(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&folder).expect("temp folder");
        folder.join("oosst.db")
    }

    fn cleanup(path: &Path) {
        if let Some(folder) = path.parent() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }

    fn snapshot(id: &str, status: &str) -> Snapshot {
        Snapshot {
            session_id: Some(id.into()),
            status: status.into(),
            title: format!("Test {id}"),
            target_id: "issf_10m_air_pistol".into(),
            input_mode: "simulator".into(),
            elapsed_us: 2_000_000,
            shots: vec![serde_json::from_value(json!({
                "id": 0, "episode_start_us": 0, "t_us": 150_000, "timing_approx": false,
                "number": 1, "x_mm": 0.0, "y_mm": 0.0, "score_int": 10, "score_tenths": 105,
                "inner_ten": true, "counted_int": 10, "counted_tenths": 105,
            }))
            .expect("shot")],
            audit: vec![AuditRecord {
                action: oosst_core::session::AuditAction::Undo,
                shot_id: 0,
                t_us: 160_000,
                applied_unix_ms: 1_700_000_000_000,
            }],
            ..Default::default()
        }
    }

    /// A session with a shot, an `aim.v1` stream, an audit entry and
    /// `status`.
    async fn stored(writer: &super::super::HistoryWriter, id: &str, status: &str) {
        let points = (0..20)
            .map(|i| RecordedPoint {
                raw: None,
                episode_start_us: 0,
                point: TracePoint {
                    x_mm: 0.1,
                    y_mm: -0.1,
                    t_us: i * 10_000,
                    seq: i as u64,
                    break_before: i == 0,
                    interpolated_join: false,
                },
            })
            .collect();
        writer
            .save(snapshot(id, "running"), points)
            .await
            .expect("running");
        if status != "running" {
            writer
                .save(snapshot(id, status), Vec::new())
                .await
                .expect("status");
        }
    }

    /// Row counts of the session in `TABLES`, plus its chunks and the
    /// session row.
    fn counts(path: &Path, id: &str) -> Vec<i64> {
        let c = Connection::open(path).expect("reader");
        let count = |sql: &str| -> i64 { c.query_row(sql, [id], |row| row.get(0)).expect(sql) };
        let mut counts: Vec<i64> = TABLES
            .iter()
            .map(|table| count(&format!("SELECT count(*) FROM {table} WHERE session_id=?1")))
            .collect();
        counts.push(count(
            "SELECT count(*) FROM stream_chunk WHERE stream_id IN
            (SELECT id FROM stream WHERE session_id=?1)",
        ));
        counts.push(count("SELECT count(*) FROM session WHERE id=?1"));
        counts
    }

    fn listed(store: &HistoryStore, id: &str) -> bool {
        let simple = store.sessions().expect("sessions");
        let filtered = store
            .list_sessions(&SessionFilter::default())
            .expect("list");
        let in_simple = simple
            .as_array()
            .expect("array")
            .iter()
            .any(|session| session["id"] == id);
        let in_filtered = filtered["sessions"]
            .as_array()
            .expect("array")
            .iter()
            .any(|session| session["id"] == id);
        assert_eq!(in_simple, in_filtered, "the two lists differ");
        in_simple
    }

    /// FR-REP-008: the delete hides the session at once; a restore in the
    /// undo window brings it back with all its rows and its status.
    #[tokio::test]
    async fn fr_rep_008_delete_hides_the_session_and_restore_brings_back_all_rows() {
        let path = temp_path("history-delete");
        let (store, writer) = HistoryStore::open(path.clone()).expect("database");
        stored(&writer, "kept", "ended").await;
        let before = counts(&path, "kept");
        assert!(before.iter().all(|count| *count > 0), "{before:?}");
        assert!(listed(&store, "kept"));

        let deleted = writer
            .delete_from_history("kept".into(), Duration::from_secs(10))
            .await
            .expect("deleted");
        assert_eq!(deleted["undo_ms"], 10_000);
        assert!(deleted["discard_after_utc"].is_string());
        assert!(!listed(&store, "kept"));
        assert_eq!(counts(&path, "kept"), before, "the rows stay in the window");
        // A second delete finds no session.
        let again = writer
            .delete_from_history("kept".into(), Duration::from_secs(10))
            .await;
        assert!(again.is_err_and(|e| e.contains("not found")));

        let restored = writer
            .restore_to_history("kept".into())
            .await
            .expect("restored");
        assert_eq!(restored["status"], "ended");
        assert!(listed(&store, "kept"));
        assert_eq!(counts(&path, "kept"), before);
        let detail = store.session("kept").expect("read").expect("session");
        assert_eq!(
            detail["snapshot"]["shots"].as_array().map(Vec::len),
            Some(1)
        );
        drop(writer);
        drop(store);
        cleanup(&path);
    }

    /// FR-REP-008: after the undo window the writer timer deletes the
    /// session with all its rows. A restore then finds no session.
    #[tokio::test]
    async fn fr_rep_008_the_writer_timer_deletes_the_session_after_the_undo_window() {
        let path = temp_path("history-delete-timer");
        let (store, writer) = HistoryStore::open(path.clone()).expect("database");
        stored(&writer, "gone", "recovered").await;
        stored(&writer, "other", "ended").await;
        let other = counts(&path, "gone");
        writer
            .delete_from_history("gone".into(), Duration::from_millis(200))
            .await
            .expect("deleted");
        let deadline = Instant::now() + Duration::from_secs(5);
        while counts(&path, "gone").iter().any(|count| *count > 0) {
            assert!(
                Instant::now() < deadline,
                "the timer did not delete the session"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let restore = writer.restore_to_history("gone".into()).await;
        assert!(restore.is_err_and(|e| e.contains("not found")));
        assert_eq!(counts(&path, "other"), other, "other sessions stay");
        drop(writer);
        drop(store);
        cleanup(&path);
    }

    /// FR-REP-008: the station refuses to delete the running or paused
    /// session, and a restore after the window finds no session.
    #[tokio::test]
    async fn fr_rep_008_an_active_session_cannot_be_deleted() {
        let path = temp_path("history-delete-active");
        let (store, writer) = HistoryStore::open(path.clone()).expect("database");
        for status in ["running", "paused"] {
            stored(&writer, status, status).await;
            let result = writer
                .delete_from_history(status.into(), Duration::from_secs(10))
                .await;
            assert!(result.is_err_and(|e| e.contains("active")), "{status}");
            assert!(listed(&store, status), "{status}");
        }
        let unknown = writer
            .delete_from_history("unknown".into(), Duration::from_secs(10))
            .await;
        assert!(unknown.is_err_and(|e| e.contains("not found")));
        drop(writer);
        drop(store);
        cleanup(&path);
    }

    /// FR-REP-008: a restart in the undo window deletes the session.
    #[tokio::test]
    async fn fr_rep_008_a_restart_in_the_undo_window_deletes_the_session() {
        let path = temp_path("history-delete-restart");
        {
            let (store, writer) = HistoryStore::open(path.clone()).expect("database");
            stored(&writer, "crash", "ended").await;
            writer
                .delete_from_history("crash".into(), Duration::from_secs(60))
                .await
                .expect("deleted");
            writer.close().await.expect("closed");
            drop(store);
        }
        let (store, writer) = HistoryStore::open(path.clone()).expect("reopened");
        assert!(counts(&path, "crash").iter().all(|count| *count == 0));
        drop(writer);
        drop(store);
        cleanup(&path);
    }
}
