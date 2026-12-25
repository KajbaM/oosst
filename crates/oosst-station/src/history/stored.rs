//! The stored form of a session snapshot (FR-DATA-001, NFR-REL-002,
//! OpenSpec change `session-shots-from-rows`). All reads of
//! `session.snapshot_json` and all History jobs that write it use these
//! functions, so the stored form is defined in one place.
//!
//! A session row with an empty shot list takes its shots from the shot
//! rows (`shot.snapshot_json`, by time and then by number). A session row with a shot list
//! (schema 12 and older) keeps it (design D2 and D6).

use super::{error, partial, rows, ShotView, Snapshot};
use rusqlite::{Connection, OptionalExtension, Transaction};
use serde_json::{json, Value};
use std::sync::Arc;

/// The stored snapshot of session `id`, or `None` when there is no
/// session `id`.
pub(super) fn read(connection: &Connection, id: &str) -> Result<Option<Snapshot>, String> {
    let text: Option<String> = connection
        .query_row(
            "SELECT snapshot_json FROM session WHERE id=?1",
            [id],
            |row| row.get(0),
        )
        .optional()
        .map_err(error)?;
    text.map(|text| parse(connection, id, &text)).transpose()
}

/// The snapshot of session `id` from its `session.snapshot_json` text
/// `text`, with the shots of its shot rows when the text has no shots.
pub(super) fn parse(connection: &Connection, id: &str, text: &str) -> Result<Snapshot, String> {
    parse_without(connection, id, text, &[], &[])
}

/// The snapshot of session `id` as [`parse`] gives it, but without the
/// parts that the session list and the progress view do not use. These
/// parts are most of the text (NFR-PERF-013). A text in them that is
/// not JSON is an error, as for [`parse`]; their types get no check.
pub(super) fn parse_for_list(
    connection: &Connection,
    id: &str,
    text: &str,
) -> Result<Snapshot, String> {
    const SESSION: &[&str] = &["sound_events", "episodes", "audit", "phases", "corrections"];
    parse_without(connection, id, text, SESSION, &["metrics"])
}

/// [`parse`] without the fields `session` of the snapshot and the fields
/// `shot` of each shot row.
fn parse_without(
    connection: &Connection,
    id: &str,
    text: &str,
    session: &'static [&'static str],
    shot: &'static [&'static str],
) -> Result<Snapshot, String> {
    let unreadable = |problem| format!("The data of session {id} cannot be read: {problem}");
    let mut snapshot: Snapshot = partial::from_str_without(text, session)
        .map_err(error)
        .map_err(unreadable)?;
    if snapshot.shots.is_empty() {
        snapshot.shots = shots(connection, id, shot).map_err(unreadable)?;
    }
    Ok(snapshot)
}

/// The status in the session list of a session whose data cannot be read.
const UNREADABLE: &str = "unreadable";

/// The entry of the session list for a session whose data cannot be read,
/// from the columns of its row (FR-HIST-001, A10). One such session does
/// not hide the others.
pub(super) fn unreadable_entry(connection: &Connection, id: &str) -> Result<Value, String> {
    connection
        .query_row(
            "SELECT title,target_id,input_mode,duration_us,started_utc,updated_utc
            FROM session WHERE id=?1",
            [id],
            |row| {
                Ok(json!({
                    "id": id, "status": UNREADABLE,
                    "title": row.get::<_, String>(0)?,
                    "target_id": row.get::<_, String>(1)?,
                    "input_mode": row.get::<_, String>(2)?,
                    "elapsed_us": row.get::<_, i64>(3)?,
                    "started_utc": row.get::<_, String>(4)?,
                    "updated_utc": row.get::<_, String>(5)?,
                    "analysis": oosst_core::analysis::group_analysis(&[]),
                }))
            },
        )
        .map_err(error)
}

/// The shots of the shot rows of session `id`, by time and then by number
/// (`rows::shots_in_read_order`), without the fields `skipped`.
fn shots(
    connection: &Connection,
    id: &str,
    skipped: &'static [&'static str],
) -> Result<Vec<Arc<ShotView>>, String> {
    let mut statement = connection
        .prepare_cached("SELECT snapshot_json FROM shot WHERE session_id=?1 ORDER BY number")
        .map_err(error)?;
    let mut rows = statement.query([id]).map_err(error)?;
    let mut shots = Vec::new();
    while let Some(row) = rows.next().map_err(error)? {
        let text = row.get_ref(0).map_err(error)?.as_str().map_err(error)?;
        let shot: ShotView = partial::from_str_without(text, skipped).map_err(error)?;
        shots.push(Arc::new(shot));
    }
    shots.sort_by_key(|shot| (shot.t_us, shot.number));
    Ok(shots)
}

/// The `session.snapshot_json` text of `snapshot`: the snapshot without
/// its shot list (design D4). Write the shot rows with [`sync_shots`].
pub(super) fn text(snapshot: &Snapshot) -> Result<String, String> {
    rows::session_text(snapshot)
}

/// Writes the shot rows of `snapshot` after a History job changed its
/// shots, in the transaction of the job (design D3). A later read of the
/// session in the same transaction then gets the changed shots.
pub(super) fn sync_shots(
    transaction: &Transaction<'_>,
    id: &str,
    snapshot: &Snapshot,
) -> Result<(), String> {
    rows::sync(
        transaction,
        id,
        snapshot,
        &rows::Extra::default(),
        &mut rows::RowCache::default(),
    )
}
