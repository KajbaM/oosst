//! Change the title, notes, tags and conditions of a stored session
//! (FR-SES-008; docs/16 §4.3, docs/17 §4.4). The history writer applies
//! the change to the stored snapshot and to the session columns in one
//! transaction. The session actor changes the session that it holds (A5).

use super::{error, schema::NOW_UTC};
use crate::Snapshot;
use oosst_core::session::SessionMetaPatch;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

/// Applies `patch` to the stored session `id`. Returns `{id, title,
/// notes, tags, conditions}`. The caller validates the patch.
pub(super) fn run(
    connection: &mut Connection,
    id: &str,
    patch: SessionMetaPatch,
) -> Result<Value, String> {
    let transaction = connection.transaction().map_err(error)?;
    let (text, status): (String, String) = transaction
        .query_row(
            "SELECT snapshot_json,status FROM session WHERE id=?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(error)?
        .ok_or("Session not found")?;
    if status == "discarded" {
        return Err("Session is discarded".to_owned());
    }
    let mut snapshot: Snapshot = serde_json::from_str(&text).map_err(error)?;
    snapshot.apply_meta(patch);
    transaction
        .execute(
            &format!(
                "UPDATE session SET snapshot_json=?2,title=?3,notes=?4,tags_json=?5,
                conditions_json=?6,updated_utc={NOW_UTC} WHERE id=?1"
            ),
            params![
                id,
                serde_json::to_string(&snapshot).map_err(error)?,
                snapshot.title,
                snapshot.notes,
                serde_json::to_string(&snapshot.tags).map_err(error)?,
                serde_json::to_string(&snapshot.conditions).map_err(error)?,
            ],
        )
        .map_err(error)?;
    transaction.commit().map_err(error)?;
    Ok(snapshot.meta_json())
}
