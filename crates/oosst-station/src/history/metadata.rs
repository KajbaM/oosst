//! Change the title, notes, tags, conditions and the shooter of a stored
//! session (FR-SES-008, FR-SES-013; docs/16 §4.3, docs/17 §4.4). The history writer applies
//! the change to the stored snapshot and to the session columns in one
//! transaction. The session actor changes the session that it holds (A5).

use super::{error, schema::NOW_UTC};
use oosst_core::session::SessionMetaPatch;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

/// The shooter of a session: the id and the name at the time of the change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionShooterName {
    pub id: String,
    pub name: String,
}

/// A change of the session data. A field without a value stays.
#[derive(Clone, Debug, Default)]
pub struct MetaUpdate {
    pub meta: SessionMetaPatch,
    /// `Some(None)` removes the shooter (FR-SES-013).
    pub shooter: Option<Option<SessionShooterName>>,
}

impl From<SessionMetaPatch> for MetaUpdate {
    fn from(meta: SessionMetaPatch) -> Self {
        Self {
            meta,
            shooter: None,
        }
    }
}

impl MetaUpdate {
    /// Applies the change to `snapshot`. The caller validates it.
    pub fn apply(self, snapshot: &mut crate::Snapshot) {
        snapshot.apply_meta(self.meta);
        if let Some(shooter) = self.shooter {
            (snapshot.shooter_id, snapshot.shooter_name) =
                shooter.map(|shooter| (shooter.id, shooter.name)).unzip();
        }
    }
}

/// Applies `update` to the stored session `id`. Returns `{id, title,
/// notes, tags, conditions, shooter_id, shooter_name}`. The caller
/// validates the update.
pub(super) fn run(
    connection: &mut Connection,
    id: &str,
    update: MetaUpdate,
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
    let mut snapshot = super::stored::parse(&transaction, id, &text)?;
    update.apply(&mut snapshot);
    transaction
        .execute(
            &format!(
                "UPDATE session SET snapshot_json=?2,title=?3,notes=?4,tags_json=?5,
                conditions_json=?6,shooter_id=?7,updated_utc={NOW_UTC} WHERE id=?1"
            ),
            params![
                id,
                super::stored::text(&snapshot)?,
                snapshot.title,
                snapshot.notes,
                serde_json::to_string(&snapshot.tags).map_err(error)?,
                serde_json::to_string(&snapshot.conditions).map_err(error)?,
                snapshot.shooter_id,
            ],
        )
        .map_err(error)?;
    transaction.commit().map_err(error)?;
    Ok(snapshot.meta_json())
}
