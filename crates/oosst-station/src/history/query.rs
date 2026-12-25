//! Library reads for `/api/v1/sessions…` (docs/17 §4.5–§4.7). Every read
//! uses its own read-only connection and never changes stored data.

use super::{aim, error, HistoryStore};
use oosst_core::stream::StreamKind;
use rusqlite::{params, types::ValueRef, Connection, OptionalExtension, Row};
use serde::Deserialize;
use serde_json::{json, Map, Value};

/// `GET /api/v1/sessions` filters (docs/17 §4.5).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SessionFilter {
    pub shooter_id: Option<String>,
    pub discipline_id: Option<String>,
    pub target_id: Option<String>,
    /// ISO-8601 UTC, inclusive (`started_utc >= from`).
    pub from: Option<String>,
    /// ISO-8601 UTC, exclusive (`started_utc < to`).
    pub to: Option<String>,
    /// Text in the title, notes or tags.
    pub q: Option<String>,
    pub limit: Option<u32>,
    /// `next_cursor` of the previous page.
    pub cursor: Option<String>,
}

impl SessionFilter {
    /// False for a cursor that no answer gave: the route answers 400.
    pub fn has_valid_cursor(&self) -> bool {
        self.cursor
            .as_deref()
            .is_none_or(|cursor| cursor.contains('|'))
    }
}

/// Row sets of `GET /api/v1/sessions/{id}/<rows>`.
#[derive(Clone, Copy, Debug)]
pub enum Rows {
    Shots {
        include_deleted: bool,
    },
    Series,
    Phases,
    Episodes,
    SoundEvents,
    Audit,
    Streams,
    /// Notes and quick tags (FR-COACH-005).
    Annotations,
}

const SESSION_COLUMNS: &str = "id,title,status,target_id,input_mode,shooter_id,equipment_id,
    calibration_profile_id,discipline_id,distance_m,print_scale,projectile_mm,fire_mode,started_utc,
    updated_utc,ended_utc,duration_us,preview,discard_after_utc,notes,tags_json,conditions_json,
    summary_json,computed_with,core_version";

/// One row as a JSON object. Columns named `*_json` are parsed. A damaged
/// text does not stop the read: each wrong byte becomes `U+FFFD` (A10).
pub(super) fn object(row: &Row<'_>) -> rusqlite::Result<Value> {
    let statement = row.as_ref();
    let mut map = Map::new();
    for index in 0..statement.column_count() {
        let name = statement.column_name(index)?.to_owned();
        let value = match row.get_ref(index)? {
            ValueRef::Null => Value::Null,
            ValueRef::Integer(v) => json!(v),
            ValueRef::Real(v) => json!(v),
            ValueRef::Text(bytes) => {
                let text = String::from_utf8_lossy(bytes);
                if name.ends_with("_json") {
                    serde_json::from_str(&text).unwrap_or(Value::String(text.into_owned()))
                } else {
                    Value::String(text.into_owned())
                }
            }
            ValueRef::Blob(bytes) => json!(bytes.len()),
        };
        let name = name
            .strip_suffix("_json")
            .map_or(name.clone(), str::to_owned);
        map.insert(name, value);
    }
    Ok(Value::Object(map))
}

fn all(
    connection: &Connection,
    sql: &str,
    args: &[&dyn rusqlite::ToSql],
) -> Result<Vec<Value>, String> {
    connection
        .prepare(sql)
        .map_err(error)?
        .query_map(args, object)
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)
}

/// Adds `metrics` and `target_id` to each episode row (FR-MET-008, docs/11
/// §3.4): the hold metrics of a stored non-shot episode, else `null`, and
/// the target of the episode (docs/12 §3.4). C is the control time of the
/// last recompute of the session.
fn episode_metrics(connection: &Connection, id: &str, rows: &mut [Value]) -> Result<(), String> {
    let (snapshot_json, target_json): (String, String) = connection
        .query_row(
            "SELECT snapshot_json,target_json FROM session WHERE id=?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(error)?;
    let snapshot = super::stored::parse(connection, id, &snapshot_json)?;
    let faces = super::faces::Faces::load(&target_json, &snapshot)?;
    let params = super::stored_metric_params(
        connection,
        id,
        super::correction::stored_control_ms(&snapshot),
    )?;
    let samples = aim::SampleReader::new(connection, id)?;
    for row in rows.iter_mut() {
        let stored = row["stored"].as_i64() == Some(1) || row["stored"] == json!(true);
        let span = row["t_start_us"].as_i64().zip(row["t_end_us"].as_i64());
        let target = faces.at(connection, id, row["t_start_us"].as_i64().unwrap_or(0))?;
        let metrics = match span {
            Some((start, end)) if stored && row["kind"] == "non_shot" => {
                samples.points(start, end)?.map(|points| {
                    json!(oosst_core::metrics::episode_metrics(
                        &points, target, start, end, &params
                    ))
                })
            }
            _ => None,
        };
        row["metrics"] = metrics.unwrap_or(Value::Null);
        row["target_id"] = json!(target.id);
    }
    Ok(())
}

/// The `LIKE` pattern (`ESCAPE '\'`) for a text that contains `text`. The
/// characters `%` and `_` of `text` stand for themselves.
fn contains_pattern(text: &str) -> String {
    let mut pattern = String::from("%");
    for character in text.chars() {
        if matches!(character, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(character);
    }
    pattern.push('%');
    pattern
}

fn exists(connection: &Connection, id: &str) -> Result<bool, String> {
    connection
        .query_row("SELECT 1 FROM session WHERE id=?1", [id], |_| Ok(()))
        .optional()
        .map(|row| row.is_some())
        .map_err(error)
}

impl HistoryStore {
    /// Session list with filters and a cursor (newest first).
    pub fn list_sessions(&self, filter: &SessionFilter) -> Result<Value, String> {
        let connection = self.reader()?;
        let limit = filter.limit.unwrap_or(100).clamp(1, 500);
        let (cursor_started, cursor_id) = match filter.cursor.as_deref() {
            Some(cursor) => {
                let (started, id) = cursor.split_once('|').ok_or("Invalid cursor")?;
                (Some(started.to_owned()), Some(id.to_owned()))
            }
            None => (None, None),
        };
        let like = filter.q.as_deref().map(contains_pattern);
        let sql = format!(
            "SELECT {SESSION_COLUMNS} FROM session WHERE status!='discarded'
            AND (?1 IS NULL OR shooter_id=?1) AND (?2 IS NULL OR discipline_id=?2)
            AND (?3 IS NULL OR target_id=?3) AND (?4 IS NULL OR started_utc>=?4)
            AND (?5 IS NULL OR started_utc<?5)
            AND (?6 IS NULL OR title LIKE ?6 ESCAPE '\\' OR notes LIKE ?6 ESCAPE '\\'
                OR tags_json LIKE ?6 ESCAPE '\\')
            AND (?7 IS NULL OR started_utc<?7 OR (started_utc=?7 AND id<?8))
            ORDER BY started_utc DESC,id DESC LIMIT ?9"
        );
        let sessions = all(
            &connection,
            &sql,
            &[
                &filter.shooter_id,
                &filter.discipline_id,
                &filter.target_id,
                &filter.from,
                &filter.to,
                &like,
                &cursor_started,
                &cursor_id,
                &(i64::from(limit) + 1),
            ],
        )?;
        let more = sessions.len() > limit as usize;
        let sessions: Vec<Value> = sessions.into_iter().take(limit as usize).collect();
        let next = more.then(|| sessions.last()).flatten().map(|last| {
            format!(
                "{}|{}",
                last["started_utc"].as_str().unwrap_or(""),
                last["id"].as_str().unwrap_or("")
            )
        });
        Ok(json!({"sessions": sessions, "next_cursor": next}))
    }

    /// Session metadata and summary (`GET /api/v1/sessions/{id}`).
    pub fn session_meta(&self, id: &str) -> Result<Option<Value>, String> {
        let connection = self.reader()?;
        let rows = all(
            &connection,
            &format!("SELECT {SESSION_COLUMNS},mode_preset_json FROM session WHERE id=?1"),
            &[&id],
        )?;
        let Some(mut session) = rows.into_iter().next() else {
            return Ok(None);
        };
        let counts: Value = connection
            .query_row(
                "SELECT (SELECT count(*) FROM shot WHERE session_id=?1),
                    (SELECT count(*) FROM series WHERE session_id=?1),
                    (SELECT count(*) FROM phase WHERE session_id=?1),
                    (SELECT count(*) FROM episode WHERE session_id=?1),
                    (SELECT count(*) FROM sound_event WHERE session_id=?1),
                    (SELECT count(*) FROM attachment WHERE session_id=?1),
                    (SELECT count(*) FROM stream WHERE session_id=?1)",
                [id],
                |row| {
                    Ok(
                        json!({"shots": row.get::<_, i64>(0)?, "series": row.get::<_, i64>(1)?,
                        "phases": row.get::<_, i64>(2)?, "episodes": row.get::<_, i64>(3)?,
                        "sound_events": row.get::<_, i64>(4)?, "attachments": row.get::<_, i64>(5)?,
                        "streams": row.get::<_, i64>(6)?}),
                    )
                },
            )
            .map_err(error)?;
        session["counts"] = counts;
        Ok(Some(session))
    }

    /// One stored non-shot episode with its samples and metrics
    /// (FR-REP-005). `None` for an unknown session or episode, a shot
    /// episode, or an episode without samples.
    pub fn episode(&self, id: &str, number: i64) -> Result<Option<Value>, String> {
        let connection = self.reader()?;
        if !exists(&connection, id)? {
            return Ok(None);
        }
        let mut rows = all(
            &connection,
            "SELECT id,number,t_start_us,t_end_us,shot_id,kind,stored,quality_json FROM episode
            WHERE session_id=?1 AND number=?2",
            &[&id, &number],
        )?;
        episode_metrics(&connection, id, &mut rows)?;
        let Some(mut row) = rows.pop() else {
            return Ok(None);
        };
        let metrics = row["metrics"].take();
        if metrics.is_null() {
            return Ok(None);
        }
        let span = row["t_start_us"].as_i64().zip(row["t_end_us"].as_i64());
        let Some((start, end)) = span else {
            return Ok(None);
        };
        let Some(points) = aim::read_points(&connection, id, start, end)? else {
            return Ok(None);
        };
        if let Some(object) = row.as_object_mut() {
            object.remove("metrics");
        }
        Ok(Some(
            json!({"episode": row, "points": points, "metrics": metrics}),
        ))
    }

    /// Rows of one session; `None` when the session does not exist.
    pub fn session_rows(&self, id: &str, rows: Rows) -> Result<Option<Value>, String> {
        let connection = self.reader()?;
        if !exists(&connection, id)? {
            return Ok(None);
        }
        let episodes = matches!(rows, Rows::Episodes);
        let (sql, deleted) = match rows {
            Rows::Shots { include_deleted } => (
                "SELECT id,series_id,episode_id,number,number_in_series,display_number,kind,status,
                    out_of_window,target_id,source,sound_event_id,t_shot_us,t_onset_us,av_offset_us,interp_json,
                    calib_version_id,x_mm,y_mm,score_int,score_tenths,counted_tenths,counted_int,inner_ten,ring,
                    direction_deg,dist_mm,created_utc,
                    (SELECT json_group_object(key,value) FROM shot_metric m WHERE m.shot_id=shot.id) AS metrics_json
                FROM shot WHERE session_id=?1 AND (?2 OR status!='deleted') ORDER BY t_shot_us,number",
                include_deleted,
            ),
            Rows::Series => (
                "SELECT id,phase_id,run,\"index\",kind,window_index,t_start_us,t_end_us,summary_json
                FROM series WHERE session_id=?1 AND ?2 IS NOT NULL ORDER BY run,kind,\"index\"",
                true,
            ),
            Rows::Phases => (
                "SELECT id,kind,\"index\",target_id,t_start_us,t_end_us,params_json FROM phase
                WHERE session_id=?1 AND ?2 IS NOT NULL ORDER BY \"index\"",
                true,
            ),
            Rows::Episodes => (
                "SELECT id,number,t_start_us,t_end_us,shot_id,kind,stored,quality_json FROM episode
                WHERE session_id=?1 AND ?2 IS NOT NULL ORDER BY t_start_us",
                true,
            ),
            Rows::SoundEvents => (
                "SELECT id,number,t_onset_us,features_json,similarity,decision,reason,shot_id,
                    snippet_attachment_id,detail_json FROM sound_event
                WHERE session_id=?1 AND ?2 IS NOT NULL ORDER BY number",
                true,
            ),
            Rows::Audit => (
                "SELECT id,ref,created_utc,actor,action,payload_json FROM audit_entry
                WHERE session_id=?1 AND ?2 IS NOT NULL ORDER BY created_utc,ref",
                true,
            ),
            Rows::Annotations => (super::annotations::LIST, true),
            Rows::Streams => (
                "SELECT id,kind,source_json,layout,rate_hz,meta_json,clock_json,created_utc,
                    (SELECT count(*) FROM stream_chunk c WHERE c.stream_id=stream.id) AS chunks,
                    (SELECT min(t0_us) FROM stream_chunk c WHERE c.stream_id=stream.id) AS t_start_us,
                    (SELECT max(t1_us) FROM stream_chunk c WHERE c.stream_id=stream.id) AS t_end_us
                FROM stream WHERE session_id=?1 AND ?2 IS NOT NULL ORDER BY created_utc",
                true,
            ),
        };
        let mut rows = all(&connection, sql, &[&id, &deleted])?;
        if episodes {
            episode_metrics(&connection, id, &mut rows)?;
        }
        Ok(Some(json!(rows)))
    }

    /// `application/vnd.oosst.chunks`: stored chunks that overlap
    /// [t_from_us, t_to_us], each prefixed by its byte length (u32 LE). The
    /// payloads are uncompressed (flag bit 0 cleared) for clients without
    /// zstd. Without `physiology`, a physiological stream does not exist
    /// (FR-SEN-040).
    pub fn stream_chunks(
        &self,
        id: &str,
        stream_id: &str,
        (t_from_us, t_to_us): (Option<i64>, Option<i64>),
        physiology: bool,
    ) -> Result<Option<Vec<u8>>, String> {
        let connection = self.reader()?;
        let kind: Option<String> = connection
            .query_row(
                "SELECT kind FROM stream WHERE id=?1 AND session_id=?2",
                params![stream_id, id],
                |row| row.get(0),
            )
            .optional()
            .map_err(error)?;
        let Some(kind) = kind else {
            return Ok(None);
        };
        if !physiology && StreamKind::from_id(&kind).is_ok_and(StreamKind::is_physiology) {
            return Ok(None);
        }
        let mut statement = connection
            .prepare(
                "SELECT data FROM stream_chunk WHERE stream_id=?1 AND (?2 IS NULL OR t1_us>=?2)
                AND (?3 IS NULL OR t0_us<=?3) ORDER BY chunk_index",
            )
            .map_err(error)?;
        let chunks = statement
            .query_map(params![stream_id, t_from_us, t_to_us], |row| {
                row.get::<_, Vec<u8>>(0)
            })
            .map_err(error)?;
        let mut out = Vec::new();
        for chunk in chunks {
            let chunk = aim::unpack(&chunk.map_err(error)?)?;
            let length = u32::try_from(chunk.len()).map_err(error)?;
            out.extend_from_slice(&length.to_le_bytes());
            out.extend(chunk);
        }
        Ok(Some(out))
    }

    /// An attachment as (mime, bytes).
    pub fn attachment(
        &self,
        id: &str,
        attachment: &str,
    ) -> Result<Option<(String, Vec<u8>)>, String> {
        let connection = self.reader()?;
        connection
            .query_row(
                "SELECT mime,data FROM attachment WHERE id=?1 AND session_id=?2",
                params![attachment, id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(error)
    }
}
