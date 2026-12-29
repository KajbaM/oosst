//! The state of a library after a start of the station.

use super::{delete, error, schema, stored};
use rusqlite::{params, Connection};

/// Brings a library to the state after a start of the station. No session
/// is open, and no undo window is open: a confirmed discard or History
/// delete whose window a crash cut short still deletes the session
/// (docs/12 §2, FR-REP-008).
pub(super) fn settle(connection: &mut Connection) -> Result<(), String> {
    let discarded: Vec<String> = connection
        .prepare("SELECT id FROM session WHERE status='discarded'")
        .map_err(error)?
        .query_map([], |row| row.get(0))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    for id in discarded {
        delete(connection, &id)?;
    }
    recover_interrupted(connection)
}

/// Interrupted sessions become `recovered` (docs/12 §2, NFR-REL-001). A
/// session whose data cannot be read keeps its data: it must not stop the
/// start of the station. Such data can have a wrong type, or be a text
/// that is not UTF-8.
pub(super) fn recover_interrupted(connection: &Connection) -> Result<(), String> {
    type Text = rusqlite::Result<String>;
    let interrupted: Vec<(i64, Text, Text)> = connection
        .prepare(
            "SELECT rowid,id,snapshot_json FROM session
            WHERE status IN ('created','running','paused')",
        )
        .map_err(error)?
        .query_map([], |row| Ok((row.get(0)?, row.get(1), row.get(2))))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    for (row, id, text) in interrupted {
        let session = id.map_err(error).and_then(|id| {
            let text = text.map_err(|problem| format!("session {id}: {problem}"))?;
            stored::parse(connection, &id, &text).map(|snapshot| (id, snapshot))
        });
        // `None` keeps the stored data.
        let text = match session {
            Ok((id, mut snapshot)) => {
                snapshot.status = "recovered".to_owned();
                end_open_intervals(connection, &id, snapshot.now_us)?;
                Some(stored::text(&snapshot)?)
            }
            Err(problem) => {
                tracing::warn!(%problem, "interrupted session not recovered");
                None
            }
        };
        connection
            .execute(
                &format!(
                    "UPDATE session SET status='recovered',
                    snapshot_json=coalesce(?1,snapshot_json),
                    ended_utc=coalesce(ended_utc,updated_utc,{}) WHERE rowid=?2",
                    schema::NOW_UTC
                ),
                params![text, row],
            )
            .map_err(error)?;
    }
    Ok(())
}

/// Ends the open pause and the open phase of an interrupted session at its
/// last stored time, as the engine does for a recovered session
/// (FR-SES-002).
pub(super) fn end_open_intervals(
    connection: &Connection,
    id: &str,
    now_us: i64,
) -> Result<(), String> {
    for table in ["pause_interval", "phase"] {
        connection
            .execute(
                &format!(
                    "UPDATE {table} SET t_end_us=max(t_start_us,?1)
                     WHERE session_id=?2 AND t_end_us IS NULL"
                ),
                params![now_us, id],
            )
            .map_err(error)?;
    }
    Ok(())
}
