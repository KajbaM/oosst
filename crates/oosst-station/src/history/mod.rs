//! The session library (docs/16; FR-DATA-001/002/003/007, NFR-REL-001,
//! NFR-DATA-001). One writer thread owns the read-write connection; HTTP
//! reads open read-only connections (WAL).
//!
//! - `request`: what the session actor gives to the writer.
//! - `op`, `stats`, `handle`, `worker`: the operations of the writer thread,
//!   their counters, the handle that sends them and the thread state.
//! - `save`: saves and deletes a session.
//! - `settle`: the state of a library after a start of the station.
//! - `read`, `traces`: the reads of the History view.
//! - `session_settings`: the settings snapshot of a session.
//! - `schema`: numbered migrations (`user_version`).
//! - `rows`: the normalised docs/16 §4.3 rows from the session snapshot.
//! - `aim`: the `aim.v1` stream chunks.
//! - `recompute`: the FR-DATA-007 recompute job.
//! - `correction`: the shot correction of a stored session (FR-CAL-011).
//! - `exclusion`: exclude or include a shot of a stored session
//!   (FR-SES-005).
//! - `recalibration`: scale, roll and orientation changes of a stored
//!   session from raw detections (FR-CAL-014).
//! - `room`: the room on the disk for new data (NFR-REL-014).
//! - `removal`: delete from History with an undo window (FR-REP-008).
//! - `metadata`: title, notes, tags and conditions of a stored session
//!   (FR-SES-008).
//! - `annotations`: notes and quick tags of a session (FR-COACH-005).
//! - `query`: the `/api/v1/sessions` reads.
//! - `shooters`: shooter profiles (FR-PRO-001).
//! - `equipment`: equipment profiles (FR-PRO-002).
//! - `profile_delete`: delete of an unused shooter or equipment profile.
//! - `calibration`: calibration profiles and versions (FR-CAL-015).
//! - `paired`: paired LAN clients (FR-NET-003).
//! - `collected`: the collection journal of a hub (FR-HUB-007).

pub(crate) mod aim;
pub mod annotations;
pub mod archive;
mod audio;
pub mod backups;
pub mod calibration;
pub mod collected;
mod comparisons;
pub mod correction;
pub mod custom_targets;
pub mod delay;
pub mod equipment;
pub mod exclusion;
mod faces;
mod file_values;
mod handle;
pub mod kind;
pub mod metadata;
pub mod mode_presets;
mod op;
pub mod paired;
mod partial;
pub mod profile_delete;
pub mod query;
pub mod ranges;
mod read;
pub mod recalibration;
mod recompute;
mod removal;
pub mod repair;
mod request;
pub mod results;
mod room;
mod rows;
mod save;
mod schema;
mod sensor_streams;
mod sensors;
mod session_settings;
mod settle;
pub mod shooters;
mod station;
mod stats;
mod stored;
mod streams;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_backup;
#[cfg(test)]
mod tests_derive;
#[cfg(test)]
mod tests_faces;
#[cfg(test)]
mod tests_import;
#[cfg(test)]
mod tests_large;
#[cfg(test)]
mod tests_ranges;
#[cfg(test)]
mod tests_reads;
#[cfg(test)]
mod tests_repair;
#[cfg(test)]
mod tests_samples;
#[cfg(test)]
pub(crate) mod tests_sensors;
#[cfg(test)]
mod tests_v13;
#[cfg(test)]
mod tests_writer;
mod traces;
mod worker;
mod write_cost;

use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{atomic::Ordering, Arc},
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

pub use handle::HistoryWriter;
#[cfg(test)]
pub use handle::SaveGate;
use op::{Op, Work, WriteRequest, OP_KINDS};
pub(crate) use read::snapshot_centers;
use read::{analysis_shot, lane_value, listed_sessions, metrics_rows};
pub use request::{
    LightWrite, RawFrame, RawPixels, RecordedFrame, RecordedPoint, SampleShift, SaveRequest,
    SensorRecords, SnippetAttachment, StreamRecords,
};
pub use rows::{source_name, utc_from_unix_ms, Extra, RunRow};
use save::{delete, save};
#[cfg(test)]
pub(crate) use save::{
    full_row_rewrite, link_waits, row_compare_ms, shot_formats, snapshot_json_ms, snapshot_texts,
};
pub use schema::LATEST_VERSION;
use session_settings::session_settings_json;
pub(crate) use session_settings::{stored_metric_params, stored_session_settings};
use settle::{recover_interrupted, settle};
pub use stats::HistoryStats;
use traces::read_points;
pub use traces::traces_query_error;
use worker::Writer;

pub struct HistoryStore {
    path: PathBuf,
    stats: Arc<HistoryStats>,
    writer: HistoryWriter,
}

pub fn default_path() -> PathBuf {
    if let Some(path) = std::env::var_os("OOSST_HISTORY_PATH") {
        return PathBuf::from(path);
    }
    default_library_path()
}

/// The user's default library, without the `OOSST_HISTORY_PATH` override.
/// Simulator mode stores calibration versions only in another library
/// (docs/10 §8).
/// Its folder follows the portable mode and `station.data_dir`
/// (`locations.rs`, docs/16 §2).
pub fn default_library_path() -> PathBuf {
    crate::locations::current().data_dir.join("oosst.db")
}

fn error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// How long a write waits while another program locks the library, for
/// example a backup program or a virus scanner. The recording continues
/// during this time. After it, the write fails, the session goes back to its
/// last stored state and pauses (NFR-REL-011, NFR-REL-023).
const LOCK_WAIT: Duration = Duration::from_secs(60);

impl HistoryStore {
    /// True when the library is the user's default library. A path that
    /// cannot be resolved compares as written. The temporary library of a
    /// dataset run is not a library of the user (FR-DATA-009).
    pub fn is_default_library(&self) -> bool {
        if crate::locations::current().library_source == crate::locations::LibrarySource::Temporary
        {
            return false;
        }
        let resolve = |path: &std::path::Path| {
            std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
        };
        resolve(&self.path) == resolve(&default_library_path())
    }

    /// Deletes each paired client with the role `owner` from the library
    /// at `path` (`oosst-station reset-owner`, FR-NET-003, Q-PI-4).
    /// Returns the number of deleted clients. A missing library, or a
    /// library before version 12, has no owner client and does not
    /// change. Stop the station first: it keeps the tokens in memory.
    pub fn delete_owner_clients(path: &std::path::Path) -> Result<usize, String> {
        if !path.is_file() {
            return Ok(0);
        }
        let connection = Connection::open(path).map_err(error)?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(error)?;
        if schema::check(&connection)? < 12 {
            return Ok(0);
        }
        paired::delete_owners(&connection)
    }

    pub fn open(path: PathBuf) -> Result<(Arc<Self>, HistoryWriter), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(error)?;
        }
        backups::make_room_at_start(&path);
        repair::finish_restore(&path);
        if let Some(reason) = repair::lost_content(&path) {
            return Err(reason.to_owned());
        }
        let mut connection = Connection::open(&path).map_err(error)?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(error)?;
        let version = schema::check(&connection)?;
        connection
            .execute_batch(
                "PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;",
            )
            .map_err(error)?;
        #[cfg(test)]
        write_cost::apply_test_synchronous(&connection)?;
        schema::migrate(&mut connection, &path, version)?;
        settle(&mut connection)?;
        connection.busy_timeout(LOCK_WAIT).map_err(error)?;
        // Sessions derived by another core version are recomputed when the
        // writer is idle (docs/16 §6).
        let mut stale = recompute::stale_sessions(&connection)?;
        let (sender, mut receiver) = mpsc::channel::<WriteRequest>(128);
        let stats = Arc::new(HistoryStats {
            room: room::Room::new(path.clone()),
            ..HistoryStats::default()
        });
        stats.room.after_op(&connection, false);
        stats.cost.install(&mut connection)?;
        let mut writer = Writer {
            connection,
            cache: rows::RowCache::default(),
            aim: aim::AimStreams::default(),
            streams: streams::AuxStreams::default(),
            stats: Arc::clone(&stats),
            commit_started: None,
        };
        let thread_stats = Arc::clone(&stats);
        std::thread::Builder::new()
            .name("history-writer".to_owned())
            .spawn(move || loop {
                let request = match receiver.try_recv() {
                    Ok(request) => request,
                    Err(mpsc::error::TryRecvError::Empty) => {
                        // A recompute takes much longer than a save. While
                        // a session records, its shots do not wait for one
                        // (NFR-REL-017).
                        let next = if stale.is_empty() || writer.records() {
                            None
                        } else {
                            stale.pop()
                        };
                        if let Some(id) = next {
                            let op = Op::Recompute {
                                id: id.clone(),
                                control_ms: None,
                            };
                            let started = Instant::now();
                            let result = writer.run(&op);
                            thread_stats.timed(op.kind(), started);
                            if let Err(message) = result {
                                tracing::warn!(%id, %message, "recompute in the background failed");
                            }
                            continue;
                        }
                        match receiver.blocking_recv() {
                            Some(request) => request,
                            None => break,
                        }
                    }
                    Err(mpsc::error::TryRecvError::Disconnected) => break,
                };
                let started = Instant::now();
                if matches!(request.op, Op::Close) {
                    let result = writer.close();
                    thread_stats.timed(request.op.kind(), started);
                    thread_stats.record(Work::Other, &result);
                    let _ = request.reply.send(result);
                    break;
                }
                thread_stats.cost.begin();
                writer.commit_started = None;
                let result = match thread_stats.room.problem() {
                    // An import can be large (NFR-REL-014).
                    Some(problem) if matches!(request.op, Op::Import(..)) => Err(problem),
                    _ => writer.run(&request.op),
                };
                // The phases first, so that no phase ends after the op.
                thread_stats.cost.record(
                    request.op.kind(),
                    started,
                    writer.commit_started,
                    Instant::now(),
                );
                thread_stats.timed(request.op.kind(), started);
                thread_stats.record(request.op.work(), &result);
                let save = matches!(request.op, Op::Save(_));
                thread_stats.room.after_op(&writer.connection, save);
                // The restored library can have sessions of another core
                // version (FR-SCO-009).
                if matches!(request.op, Op::Restore(..)) && result.is_ok() {
                    match recompute::stale_sessions(&writer.connection) {
                        Ok(sessions) => stale = sessions,
                        Err(message) => {
                            tracing::warn!(%message, "the restored library has no recompute");
                        }
                    }
                }
                let _ = request.reply.send(result);
            })
            .map_err(|error| format!("Could not start the History writer: {error}"))?;
        let writer = HistoryWriter { sender, stats };
        Ok((
            Arc::new(Self {
                path,
                stats: Arc::clone(&writer.stats),
                writer: writer.clone(),
            }),
            writer,
        ))
    }

    /// The writer, for commands outside the session actor (recompute,
    /// fingerprints).
    pub fn writer(&self) -> &HistoryWriter {
        &self.writer
    }

    /// Path, file sizes and writer counters (diagnostics; one `stat` per
    /// file, no database access).
    pub fn diagnostics(&self) -> Value {
        let size = |path: &std::path::Path| std::fs::metadata(path).ok().map(|meta| meta.len());
        let mut wal = self.path.clone().into_os_string();
        wal.push("-wal");
        let mut value = self.stats.snapshot();
        value["available"] = json!(true);
        value["path"] = json!(self.path.display().to_string());
        value["size_bytes"] = json!(size(&self.path));
        value["wal_bytes"] = json!(size(std::path::Path::new(&wal)));
        value
    }

    /// Free bytes of the disk and reusable bytes of the library
    /// (FR-PRO-003, NFR-REL-014).
    pub fn room_bytes(&self) -> Option<(u64, u64)> {
        self.stats.room.bytes()
    }

    /// The library file (FR-DATA-004 export).
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    fn reader(&self) -> Result<Connection, String> {
        let connection = Connection::open_with_flags(&self.path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(error)?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(error)?;
        Ok(connection)
    }

    /// Writes the automatic backup of the day. With `keep` 0 no automatic
    /// backup stays, so it only deletes the old ones and returns `None`.
    pub fn daily_backup(&self, keep: usize) -> Result<Option<Value>, String> {
        if keep == 0 {
            return backups::prune(&self.path, 0, None).map(|_| None);
        }
        self.backup("auto", keep).map(Some)
    }

    /// Writes a backup of kind `auto` or `manual` and deletes the automatic
    /// backups after the newest `keep` (FR-SET-009, FR-DATA-006). It uses
    /// its own read connection, so the saves of a session do not wait for
    /// the copy of the library (NFR-REL-002). It blocks for the time of
    /// the copy.
    pub fn backup(&self, kind: &'static str, keep: usize) -> Result<Value, String> {
        self.stats.queued.fetch_add(1, Ordering::Relaxed);
        let result = self
            .reader()
            .and_then(|connection| {
                if kind == "auto" {
                    backups::make_room_for_daily(&connection, &self.path, keep);
                }
                backups::create(&connection, &self.path, kind, &now_utc())
            })
            .and_then(|entry| {
                if kind == "auto" {
                    backups::prune(&self.path, keep, entry["name"].as_str())?;
                }
                Ok(entry)
            });
        // A failed backup counts as a History error (A10).
        self.stats.record(Work::Backup, &result);
        result
    }

    /// The number of stored sessions.
    pub fn session_count(&self) -> Result<u64, String> {
        self.reader()?
            .query_row(
                "SELECT count(*) FROM session WHERE status!='discarded'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map(|count| count.unsigned_abs())
            .map_err(error)
    }

    /// The paired clients (FR-NET-003). The station reads them once at
    /// start.
    pub fn paired_clients(&self) -> Result<Vec<crate::paired_clients::Stored>, String> {
        paired::all(&self.reader()?)
    }

    /// The stored shot fingerprints (`equipment_profile.fingerprints_json`
    /// of the default profile). The station reads the fingerprints of the
    /// current profile from its row (FR-SHOT-005).
    #[cfg(test)]
    pub fn fingerprints(&self) -> Result<Value, String> {
        use rusqlite::OptionalExtension as _;
        let connection = self.reader()?;
        let text: Option<String> = connection
            .query_row(
                "SELECT fingerprints_json FROM equipment_profile ORDER BY created_utc,id LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(error)?;
        text.map_or(Ok(json!({})), |text| {
            serde_json::from_str(&text).map_err(error)
        })
    }
}

/// The current UTC time (RFC 3339) for backup names.
fn now_utc() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or_default();
    utc_from_unix_ms(ms)
}
