//! The results of the sessions of a time range, for the ranking of a day on
//! the hub (FR-HUB-011, docs/17 §4.5).

use super::{error, lane_value, listed_sessions, HistoryStore};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};

/// `GET /api/v1/history/results?from=&to=`. Both are ISO-8601 UTC. `from`
/// is inclusive, `to` is exclusive.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResultRange {
    pub from: String,
    pub to: String,
}

impl HistoryStore {
    /// The sessions that started in `range`, the newest first: shooter,
    /// session mode, lane, summary and the score fields of each shot. The
    /// core ranks them (`oosst_core::session::rank`). `unreadable` counts
    /// the sessions whose data cannot be read (A10).
    pub fn results(&self, range: &ResultRange) -> Result<Value, String> {
        let connection = self.reader()?;
        let mut names = connection
            .prepare("SELECT name FROM shooter WHERE id=?1")
            .map_err(error)?;
        let mut sessions = Vec::new();
        let mut unreadable = 0_u32;
        listed_sessions(&connection, Some(range), |_, row, snapshot| {
            let snapshot = match snapshot {
                Ok(snapshot) => snapshot,
                Err(problem) => {
                    tracing::warn!(%problem, "unreadable session not in the results");
                    unreadable += 1;
                    return Ok(());
                }
            };
            let started: String = row.get("started_utc").map_err(error)?;
            let lane: Option<String> = row.get("lane").map_err(error)?;
            // The present name, so a corrected name shows (FR-SES-013).
            let name: Option<String> = names
                .query_row(params![snapshot.shooter_id], |row| row.get(0))
                .optional()
                .map_err(error)?;
            let shots: Vec<Value> = snapshot
                .shots
                .iter()
                .map(|shot| {
                    json!({"number": shot.number, "kind": shot.kind, "status": shot.status,
                        "counted_int": shot.counted_int, "counted_tenths": shot.counted_tenths,
                        "inner_ten": shot.inner_ten})
                })
                .collect();
            sessions.push(json!({
                "id": snapshot.session_id, "title": snapshot.title, "status": snapshot.status,
                "started_utc": started, "lane": lane_value(lane),
                "shooter_id": snapshot.shooter_id,
                "shooter_name": name.or(snapshot.shooter_name),
                "discipline_id": snapshot.discipline_id, "preset_name": snapshot.preset_name,
                "input_mode": snapshot.input_mode, "summary": snapshot.summary, "shots": shots}));
            Ok(())
        })?;
        Ok(json!({"sessions": sessions, "unreadable": unreadable}))
    }
}
