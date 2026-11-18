//! Annotations: notes and quick tags on a shot or at a session time
//! (FR-COACH-005; docs/16 §4.3, docs/17 §3.9, §4.4). The history writer
//! adds, edits and deletes the rows. The session actor sends each change
//! of the session that it holds (A5). The core validator checks the text.

use super::{error, query::object, schema::NOW_UTC};
use oosst_core::session::{validate_annotation, MetaError};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

/// The columns of an annotation, with the number of its shot.
macro_rules! select {
    () => {
        "SELECT a.id,a.session_id,a.shot_id,s.number AS shot_number,a.t_us,a.author_role,
            a.client_name,a.text,a.created_utc
        FROM annotation a LEFT JOIN shot s ON s.id=a.shot_id"
    };
}

/// The annotations of session `?1` in the order of creation. `?2` is not
/// null (the parameter form of `query::Rows`).
pub(super) const LIST: &str = concat!(
    select!(),
    " WHERE a.session_id=?1 AND ?2 IS NOT NULL ORDER BY a.created_utc,a.id"
);
const ONE: &str = concat!(select!(), " WHERE a.id=?1");

/// The shot of a new annotation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShotRef {
    /// The shot id of the session state (docs/17 §3.6). The session actor
    /// replaces it with [`ShotRef::Number`] before the write.
    Live(u32),
    /// The shot number in the session.
    Number(u32),
    /// The id of the stored shot row (`GET /api/v1/sessions/{id}/shots`).
    Row(String),
}

/// A new annotation. `author_role` is `shooter`, `coach` or `viewer`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewAnnotation {
    pub shot: Option<ShotRef>,
    pub t_us: Option<i64>,
    pub text: String,
    pub author_role: &'static str,
    pub client_name: String,
}

/// One change of the annotations of a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnnotationChange {
    Add(NewAnnotation),
    /// A new text. The shot and the time do not change.
    Edit {
        id: String,
        text: String,
    },
    Delete {
        id: String,
    },
}

impl AnnotationChange {
    /// The message type on the `notes` channel (docs/17 §3.5).
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Add(_) => "annotation.created",
            Self::Edit { .. } => "annotation.updated",
            Self::Delete { .. } => "annotation.deleted",
        }
    }

    /// Checks the text and the time with the core validator (A2).
    pub fn validate(&self) -> Result<(), MetaError> {
        match self {
            Self::Add(new) => validate_annotation(&new.text, new.t_us),
            Self::Edit { text, .. } => validate_annotation(text, None),
            Self::Delete { .. } => Ok(()),
        }
    }
}

/// Applies `change` to session `session_id` in one transaction. Returns
/// the row of the annotation, or `{id, session_id}` after a delete.
pub(super) fn run(
    connection: &mut Connection,
    session_id: &str,
    change: &AnnotationChange,
) -> Result<Value, String> {
    let transaction = connection.transaction().map_err(error)?;
    let status: String = transaction
        .query_row(
            "SELECT status FROM session WHERE id=?1",
            [session_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(error)?
        .ok_or("Session not found")?;
    if status == "discarded" {
        return Err("Session is discarded".to_owned());
    }
    let id = match change {
        AnnotationChange::Add(new) => {
            let shot_id: Option<String> = match &new.shot {
                None => None,
                Some(ShotRef::Live(_)) => return Err("Invalid shot reference".to_owned()),
                Some(ShotRef::Number(number)) => Some(shot(
                    &transaction,
                    "SELECT id FROM shot WHERE session_id=?1 AND number=?2",
                    session_id,
                    &number,
                )?),
                Some(ShotRef::Row(row)) => Some(shot(
                    &transaction,
                    "SELECT id FROM shot WHERE session_id=?1 AND id=?2",
                    session_id,
                    row,
                )?),
            };
            let id = uuid::Uuid::now_v7().to_string();
            transaction
                .execute(
                    &format!(
                        "INSERT INTO annotation(id,session_id,shot_id,t_us,author_role,client_name,
                            text,created_utc) VALUES(?1,?2,?3,?4,?5,?6,?7,{NOW_UTC})"
                    ),
                    params![
                        id,
                        session_id,
                        shot_id,
                        new.t_us,
                        new.author_role,
                        new.client_name,
                        new.text
                    ],
                )
                .map_err(error)?;
            id
        }
        AnnotationChange::Edit { id, text } => {
            let changed = transaction
                .execute(
                    "UPDATE annotation SET text=?3 WHERE id=?1 AND session_id=?2",
                    params![id, session_id, text],
                )
                .map_err(error)?;
            if changed == 0 {
                return Err("Annotation not found".to_owned());
            }
            id.clone()
        }
        AnnotationChange::Delete { id } => {
            let changed = transaction
                .execute(
                    "DELETE FROM annotation WHERE id=?1 AND session_id=?2",
                    params![id, session_id],
                )
                .map_err(error)?;
            if changed == 0 {
                return Err("Annotation not found".to_owned());
            }
            transaction.commit().map_err(error)?;
            return Ok(json!({"id": id, "session_id": session_id}));
        }
    };
    let row = transaction.query_row(ONE, [&id], object).map_err(error)?;
    transaction.commit().map_err(error)?;
    Ok(row)
}

/// The id of a shot row of the session, else the error "Shot not found".
fn shot(
    transaction: &rusqlite::Transaction<'_>,
    sql: &str,
    session_id: &str,
    key: &dyn rusqlite::ToSql,
) -> Result<String, String> {
    transaction
        .query_row(sql, params![session_id, key], |row| row.get(0))
        .optional()
        .map_err(error)?
        .ok_or_else(|| "Shot not found".to_owned())
}
