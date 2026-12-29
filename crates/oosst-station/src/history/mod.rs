//! The session library (docs/16; FR-DATA-001/002/003/007, NFR-REL-001,
//! NFR-DATA-001). One writer thread owns the read-write connection; HTTP
//! reads open read-only connections (WAL).
//!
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
pub mod kind;
pub mod metadata;
pub mod mode_presets;
pub mod paired;
mod partial;
pub mod profile_delete;
pub mod query;
pub mod ranges;
pub mod recalibration;
mod recompute;
mod removal;
pub mod repair;
pub mod results;
mod room;
mod rows;
mod schema;
mod sensor_streams;
mod sensors;
pub mod shooters;
mod station;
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
mod write_cost;

use crate::{ShotView, Snapshot};
use oosst_core::{
    analysis::{group_analysis, shot_trace_analysis, AnalysisShot},
    settings::Settings,
    stream::{AudioEnvRecord, SysPerfRecord, Timed},
    trace::TracePoint,
};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{mpsc, oneshot};

pub use rows::{source_name, utc_from_unix_ms, Extra, RunRow};
pub use schema::LATEST_VERSION;

#[derive(Clone, Deserialize, Serialize)]
pub struct RecordedPoint {
    pub episode_start_us: i64,
    #[serde(flatten)]
    pub point: TracePoint,
    /// The raw detection of a camera sample (docs/16 §5.3 `aim.v1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<RawPixels>,
}

/// A processed camera frame whose sample is not in a trace (A9,
/// FR-DATA-003): a rejected sample, a frame without a target, or a valid
/// sample outside each trace and held run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordedFrame {
    pub t_us: i64,
    /// The calibrated aim point of a valid sample.
    pub aim_mm: Option<(f64, f64)>,
    pub raw: RawPixels,
}

/// The raw image position, the radius and the quality of a detection
/// (docs/10 §2, FR-DATA-003).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct RawPixels {
    pub u_px: f32,
    pub v_px: f32,
    pub r_px: f32,
    /// Confidence × 255 of the detection (docs/08 §8.1).
    pub conf: u8,
    /// Bitmask of the detection methods (docs/08 §8.1).
    pub methods: u8,
    /// The flag bits of the tracker sample (docs/08 §8.1).
    #[serde(default)]
    pub flags: u16,
    /// The camera frame number, as in `interp_json` of a shot.
    #[serde(default)]
    pub frame_seq: u64,
}

/// The raw camera frame of the samples of a session: the image size and
/// the scale estimate of an `auto` scale (docs/10 §4.2), as the camera
/// path used them. Recompute from raw detections needs them
/// (`stream.meta_json.raw_frame`, docs/16 §5.3).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct RawFrame {
    pub width_px: u32,
    pub height_px: u32,
    pub auto_px_per_mm: f64,
}

/// A retroactive zero correction of stored samples (FR-CAL-014): samples
/// at or after `from_us` (all when `None`) move by (dx, dy).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleShift {
    pub from_us: Option<i64>,
    pub dx_mm: f64,
    pub dy_mm: f64,
    /// Session time of the correction. The versions of the events before
    /// it get a copy with Z + Δ (docs/16 §4.7a). `None`: no copies.
    pub applied_us: Option<i64>,
}

/// An audio snippet for a logged sound event (docs/09 §8, FR-SHOT-009),
/// stored as an `audio_snippet` attachment.
#[derive(Clone, Debug)]
pub struct SnippetAttachment {
    /// Station sound event number (`SoundEventView::id`).
    pub sound_event: u64,
    /// Audio candidate id.
    pub candidate_id: u64,
    pub accepted: bool,
    /// Onset on the session clock.
    pub t_us: i64,
    pub rate: u32,
    pub pcm: Vec<i16>,
}

/// One batch of a sensor stream of a commit (FR-SEN-004).
#[derive(Clone)]
pub struct SensorRecords {
    pub stream: Arc<crate::sensors::SensorStream>,
    pub batch: crate::sensors::SensorBatch,
    /// Subtract it from a time of the batch to get session time.
    pub offset_us: i64,
    /// Samples that are lost between the batch before and this one.
    pub lost_before: u64,
}

/// `audio.env.v1`, `sys.perf.v1` and sensor records of a commit
/// (FR-DATA-003, docs/16 §5.3).
#[derive(Clone, Default)]
pub struct StreamRecords {
    pub audio_env: Vec<Timed<AudioEnvRecord>>,
    pub perf: Vec<Timed<SysPerfRecord>>,
    pub sensors: Vec<SensorRecords>,
}

/// One commit of the session actor (NFR-REL-001).
pub struct SaveRequest {
    /// Shared with the rollback state of the actor: one copy for each
    /// commit (OpenSpec change `actor-flush-load`, design D3).
    pub snapshot: Arc<Snapshot>,
    pub points: Vec<RecordedPoint>,
    /// The camera frames that are not in `points`, in time order.
    pub frames: Vec<RecordedFrame>,
    pub shifts: Vec<SampleShift>,
    pub extra: Extra,
    pub snippets: Vec<SnippetAttachment>,
    /// Calibration version changes of the session stream (FR-CAL-015).
    pub calibration_events: Vec<calibration::CalibrationEvent>,
    /// The raw frame of the camera samples (FR-DATA-007).
    pub raw_frame: Option<RawFrame>,
    /// Audio envelope and station performance records (FR-DATA-003).
    pub streams: StreamRecords,
    pub settings: Arc<Settings>,
    /// The `oosst.preset.v1` document that the session engine runs
    /// (FR-MOD-005). The first save writes it to `mode_preset_json`.
    /// `None` takes the built-in preset `snapshot.preset_id`.
    pub preset_json: Option<String>,
    /// A light periodic write (FR-DATA-002, docs/16 §5): only the new
    /// stream samples and the session duration. `None` is a full write.
    pub light: Option<LightWrite>,
}

/// The session values of a light periodic write (FR-DATA-002). The
/// snapshot of its request is the snapshot of the last full write.
#[derive(Clone, Copy, Debug)]
pub struct LightWrite {
    /// The active session time, for `session.duration_us`.
    pub duration_us: i64,
}

impl SaveRequest {
    #[cfg(test)]
    pub fn new(snapshot: Snapshot) -> Self {
        Self {
            snapshot: Arc::new(snapshot),
            points: Vec::new(),
            frames: Vec::new(),
            shifts: Vec::new(),
            extra: Extra::default(),
            snippets: Vec::new(),
            calibration_events: Vec::new(),
            raw_frame: None,
            streams: StreamRecords::default(),
            settings: Arc::new(Settings::default()),
            preset_json: None,
            light: None,
        }
    }
}

enum Op {
    Save(Box<SaveRequest>),
    /// Checkpoint the WAL, close the connection and stop the writer thread
    /// (station shutdown, NFR-INST-002). The thread loop handles it.
    Close,
    /// Delete this session and everything stored for it (cancel, committed
    /// discard: docs/12 §2).
    Delete(String),
    /// Delete from History with an undo window (FR-REP-008).
    HistoryDelete {
        id: String,
        window: Duration,
    },
    /// Undo of a History delete in the window (FR-REP-008).
    HistoryRestore(String),
    /// Delete the sessions whose History undo window has expired.
    PurgeExpired,
    Recompute {
        id: String,
        control_ms: u32,
    },
    /// The metrics of the shots `numbers` of a stored session, computed as
    /// the recompute job does, without a write (FR-MET-002, the live
    /// session after a correction, a promotion or a shot edit).
    ShotMetrics {
        id: String,
        numbers: Vec<usize>,
        control_ms: u32,
    },
    /// Shot correction of a stored session (FR-CAL-011).
    CorrectShot {
        id: String,
        correction: correction::ShotCorrection,
    },
    /// Change the shot delay of a stored session (FR-PAR-014).
    ShotDelay {
        id: String,
        delay_us: i64,
        fire_kind: Option<oosst_core::audio::FireKind>,
    },
    /// Exclude or include a shot of a stored session (FR-SES-005).
    ExcludeShot {
        id: String,
        request: exclusion::ShotExclusion,
    },
    /// Change the kind of a shot of a stored session (FR-SES-011).
    SetKind {
        id: String,
        request: kind::ShotKindChange,
    },
    /// Title, notes, tags, conditions and shooter of a stored session
    /// (FR-SES-008, FR-SES-013).
    Meta {
        id: String,
        update: metadata::MetaUpdate,
    },
    /// Add, edit or delete an annotation of a session (FR-COACH-005).
    Annotation {
        id: String,
        change: annotations::AnnotationChange,
    },
    /// Retroactive recalibration of a stored session (FR-CAL-014).
    Recalibrate {
        id: String,
        request: recalibration::Recalibration,
    },
    /// Store the shot fingerprints of an equipment profile (`None` = the
    /// default profile).
    Fingerprints(Option<String>, Value),
    /// Read the stored snapshot of a session.
    Snapshot(String),
    /// Create a shooter (`None`) or patch one (FR-PRO-001).
    Shooter(Option<String>, shooters::ShooterPatch),
    /// The shooter with this id. Create it with this name if there is none
    /// (FR-HUB-008).
    ShooterWithId {
        id: String,
        name: String,
    },
    /// The shooter with this name. Create it if there is none (FR-HUB-008).
    ShooterNamed(String),
    /// Create an equipment profile (`None`) or patch one (FR-PRO-002).
    Equipment(Option<String>, equipment::EquipmentPatch),
    /// Delete a shooter that nothing uses (FR-PRO-001).
    ShooterDelete(String),
    /// Delete an equipment profile that nothing uses (FR-PRO-002).
    EquipmentDelete(String),
    /// Get or create the calibration profile of an equipment and a target
    /// (FR-CAL-015).
    CalibrationProfile {
        equipment_id: String,
        target_id: String,
    },
    /// Append a calibration version (FR-CAL-015).
    CalibrationVersion(calibration::NewVersion),
    /// Store a new custom or imported preset (FR-MOD-005).
    PresetCreate(mode_presets::NewPreset),
    /// Replace a stored preset: id, name, document (FR-MOD-005).
    PresetUpdate(String, String, String),
    /// Delete a stored preset (FR-MOD-005).
    PresetDelete(String),
    /// Store a new custom target: id, name, document (FR-SCO-008).
    TargetCreate(String, String, String),
    /// Replace a custom target: id, name, document (FR-SCO-008).
    TargetUpdate(String, String, String),
    /// Delete a custom target (FR-SCO-008).
    TargetDelete(String),
    /// Import a checked session file: path, session id, conflict choice
    /// (FR-DATA-005).
    Import(std::path::PathBuf, String, archive::OnConflict),
    /// Restore a backup: library path, backup name (FR-SET-009).
    Restore(std::path::PathBuf, String),
    /// Delete every stored session: library path (FR-SET-009).
    DeleteSessions(std::path::PathBuf),
    /// Store a paired client (FR-NET-003).
    PairedClient(paired::NewClient),
    /// Set `last_seen_utc` of a paired client: id, time.
    PairedSeen(String, String),
    /// Delete a paired client (FR-NET-006).
    PairedDelete(String),
    /// Read the station id; store the candidate first if none exists
    /// (FR-NET-004).
    StationId(String),
    /// Store a row of the collection journal: station id, session id,
    /// entry (FR-HUB-007).
    Collected(String, String, collected::Entry),
    /// Store or delete (`None`) a selected sensor: device id, selection
    /// (FR-SEN-002).
    SelectSensor(String, Option<crate::sensors::Selection>),
    /// Store or delete (`None`) the imported comparison results (FR-REP-012).
    Comparisons(Option<oosst_core::comparison::ReferenceResults>),
    /// Panics in the writer thread (NFR-REL-017).
    #[cfg(test)]
    Panic,
}

struct WriteRequest {
    op: Op,
    reply: oneshot::Sender<Result<Value, String>>,
}

/// Writer-thread counters for diagnostics (A10: failed commits are counted
/// and visible). Updated only by the writer thread and `HistoryWriter`.
#[derive(Default)]
pub struct HistoryStats {
    queued: AtomicU64,
    commits: AtomicU64,
    errors: AtomicU64,
    recomputed: AtomicU64,
    snippets: AtomicU64,
    last_commit_unix_ms: AtomicU64,
    last_error: Mutex<Option<String>>,
    /// The error of the last save, until a save is good again (NFR-REL-011).
    save_problem: Mutex<Option<String>>,
    /// The error of the last backup, until a backup is good again.
    backup_problem: Mutex<Option<String>>,
    /// The room on the disk (NFR-REL-014).
    room: room::Room,
    /// The duration of each writer op (NFR-REL-002, `history-write-timing`).
    write: crate::write_timing::WindowMax,
    /// The byte length of the last `snapshot_json` of a full save.
    snapshot_bytes: AtomicU64,
    /// The phases of each save and the WAL checkpoints
    /// (`windows-write-cost`).
    cost: write_cost::WriteCost,
}

/// The source of a History result for the counters.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Work {
    Save,
    Backup,
    /// Its caller gets the error, for example the refusal of a restore. It
    /// is counted, but it is not a problem of the storage.
    Other,
}

/// The op kinds of [`HistoryStats::write`], by the index of [`Op::kind`].
const OP_KINDS: [&str; 8] = [
    "save",
    "save_light",
    "delete",
    "recompute",
    "restore",
    "import",
    "close",
    "other",
];

impl Op {
    fn work(&self) -> Work {
        match self {
            Op::Save(_) => Work::Save,
            _ => Work::Other,
        }
    }

    /// The index of the kind of this op in [`OP_KINDS`] (diagnostics).
    fn kind(&self) -> u8 {
        match self {
            Op::Save(request) if request.light.is_some() => 1,
            Op::Save(_) => 0,
            Op::Delete(_) | Op::HistoryDelete { .. } | Op::DeleteSessions(_) => 2,
            Op::Recompute { .. } => 3,
            Op::Restore(..) => 4,
            Op::Import(..) => 5,
            Op::Close => 6,
            _ => 7,
        }
    }
}

impl HistoryStats {
    /// Records the duration of one writer op (writer thread only).
    fn timed(&self, kind: u8, started: Instant) {
        let now = Instant::now();
        self.write
            .record(now, now.saturating_duration_since(started), kind);
    }

    fn record<T>(&self, work: Work, result: &Result<T, String>) {
        self.queued.fetch_sub(1, Ordering::Relaxed);
        self.set_problem(work, result.as_ref().err());
        match result {
            Ok(_) => {
                self.commits.fetch_add(1, Ordering::Relaxed);
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |elapsed| {
                        u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
                    });
                self.last_commit_unix_ms.store(now, Ordering::Relaxed);
            }
            Err(error) => {
                self.errors.fetch_add(1, Ordering::Relaxed);
                *self
                    .last_error
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(error.clone());
            }
        }
    }

    /// Keeps the problem of the last save or backup. The log has one line
    /// for the start and one for the end of a problem, not one for each
    /// failed try (A10).
    fn set_problem(&self, work: Work, error: Option<&String>) {
        let (slot, name) = match work {
            Work::Save => (&self.save_problem, "save"),
            Work::Backup => (&self.backup_problem, "backup"),
            Work::Other => return,
        };
        let mut problem = slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match (&*problem, error) {
            (None, Some(error)) => tracing::error!(%error, work = name, "History write failed"),
            (Some(_), None) => tracing::info!(work = name, "History writes work again"),
            _ => {}
        }
        *problem = error.cloned();
    }

    /// The current problem of the storage, or `None`.
    fn problem(&self) -> Option<String> {
        [&self.save_problem, &self.backup_problem]
            .into_iter()
            .find_map(|slot| {
                slot.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone()
            })
            .or_else(|| self.room.problem())
    }

    fn snapshot(&self) -> Value {
        // The user can delete files outside the station (NFR-REL-014).
        self.room.refresh();
        let last_commit = self.last_commit_unix_ms.load(Ordering::Relaxed);
        let mut value = json!({
            "queued": self.queued.load(Ordering::Relaxed),
            "commits": self.commits.load(Ordering::Relaxed),
            "errors": self.errors.load(Ordering::Relaxed),
            "recomputed_sessions": self.recomputed.load(Ordering::Relaxed),
            "snippets_stored": self.snippets.load(Ordering::Relaxed),
            "last_commit_unix_ms": (last_commit > 0).then_some(last_commit),
            "last_error": *self.last_error.lock().unwrap_or_else(std::sync::PoisonError::into_inner),
            "problem": self.problem(),
            "room": self.room.snapshot(),
            "schema_version": LATEST_VERSION,
            "write_us": self.write.report(Instant::now(), &OP_KINDS),
            "snapshot_json_bytes": match self.snapshot_bytes.load(Ordering::Relaxed) {
                0 => None,
                bytes => Some(bytes),
            },
        });
        if let (Value::Object(target), Value::Object(cost)) = (
            &mut value,
            self.cost.snapshot(Instant::now(), &OP_KINDS[..2]),
        ) {
            target.extend(cost);
        }
        value
    }
}

#[derive(Clone)]
pub struct HistoryWriter {
    sender: mpsc::Sender<WriteRequest>,
    stats: Arc<HistoryStats>,
}

impl HistoryWriter {
    /// The text for the user when the disk has no room to record
    /// (NFR-REL-014), from the last measurement.
    pub fn no_room(&self) -> Option<String> {
        self.stats.room.problem()
    }

    /// As [`Self::no_room`], with the free space of this moment: the user
    /// can delete files outside the station.
    pub fn no_room_now(&self) -> Option<String> {
        self.stats.room.refresh();
        self.stats.room.problem()
    }

    /// Sets the free space of the disk for a test.
    #[cfg(test)]
    pub fn set_test_free(&self, bytes: Option<u64>) {
        self.stats.room.set_test_free(bytes);
    }

    #[cfg(test)]
    pub fn reject_shot_writes() -> Self {
        let (sender, mut receiver) = mpsc::channel::<WriteRequest>(128);
        let stats = Arc::new(HistoryStats::default());
        let thread_stats = Arc::clone(&stats);
        std::thread::Builder::new()
            .name("history-writer".to_owned())
            .spawn(move || {
                while let Some(request) = receiver.blocking_recv() {
                    let result = match &request.op {
                        Op::Save(save) if !save.snapshot.shots.is_empty() => {
                            Err("test storage failure".to_owned())
                        }
                        _ => Ok(Value::Null),
                    };
                    thread_stats.record(request.op.work(), &result);
                    let _ = request.reply.send(result);
                }
            })
            .expect("test History writer thread");
        Self { sender, stats }
    }

    /// A writer that holds each save until the test lets it go on or fail
    /// (OpenSpec change `history-write-outbox`). The other ops of `inner`
    /// keep their place behind a held save.
    #[cfg(test)]
    pub fn gated(inner: &Self) -> (Self, SaveGate) {
        let (sender, mut receiver) = mpsc::channel::<WriteRequest>(128);
        let (arrived, arrivals) = mpsc::unbounded_channel();
        let (verdict, mut verdicts) = mpsc::unbounded_channel::<Result<(), String>>();
        let store = inner.sender.clone();
        let stats = Arc::clone(&inner.stats);
        let gated_stats = Arc::clone(&stats);
        let open = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let task_open = Arc::clone(&open);
        tokio::spawn(async move {
            while let Some(request) = receiver.recv().await {
                if let Op::Save(save) = &request.op {
                    let held = !task_open.load(Ordering::Relaxed);
                    let verdict = if held {
                        let _ = arrived.send(save.light.is_some());
                        // A dropped gate lets each save go on.
                        verdicts.recv().await
                    } else {
                        None
                    };
                    if let Some(Err(error)) = verdict {
                        let result = Err(error);
                        gated_stats.record(Work::Save, &result);
                        let _ = request.reply.send(result);
                        continue;
                    }
                }
                if store.send(request).await.is_err() {
                    break;
                }
            }
        });
        let gate = SaveGate {
            arrivals,
            verdict,
            open,
        };
        (Self { sender, stats }, gate)
    }

    #[cfg(test)]
    pub async fn save(&self, snapshot: Snapshot, points: Vec<RecordedPoint>) -> Result<(), String> {
        self.save_with_shifts(snapshot, points, Vec::new()).await
    }

    #[cfg(test)]
    pub async fn save_with_shifts(
        &self,
        snapshot: Snapshot,
        points: Vec<RecordedPoint>,
        shifts: Vec<SampleShift>,
    ) -> Result<(), String> {
        self.commit(SaveRequest {
            points,
            shifts,
            ..SaveRequest::new(snapshot)
        })
        .await
    }

    async fn send(&self, op: Op) -> Result<Value, String> {
        let (reply, result) = oneshot::channel();
        self.stats.queued.fetch_add(1, Ordering::Relaxed);
        if let Err(error) = self.sender.send(WriteRequest { op, reply }).await {
            let error = error.to_string();
            self.stats.record::<()>(Work::Save, &Err(error.clone()));
            return Err(error);
        }
        result.await.map_err(|error| error.to_string())?
    }

    /// Commits the snapshot with its rows, applies `shifts` to stored
    /// samples and appends the new samples and snippets (one transaction).
    pub async fn commit(&self, request: SaveRequest) -> Result<(), String> {
        self.send(Op::Save(Box::new(request))).await.map(|_| ())
    }

    /// Checkpoints the WAL into the database file, closes the connection
    /// and stops the writer. Later writes fail.
    pub async fn close(&self) -> Result<(), String> {
        self.send(Op::Close).await.map(|_| ())
    }

    /// Permanently deletes a session with all its rows.
    pub async fn delete(&self, id: String) -> Result<(), String> {
        self.send(Op::Delete(id)).await.map(|_| ())
    }

    /// Deletes an ended or recovered session from History (FR-REP-008).
    /// The session leaves the lists at once. A timer deletes its rows when
    /// `window` expires. Returns `{id, discard_after_utc, undo_ms}`.
    pub async fn delete_from_history(&self, id: String, window: Duration) -> Result<Value, String> {
        let result = self.send(Op::HistoryDelete { id, window }).await?;
        let writer = self.clone();
        tokio::spawn(async move {
            // The margin covers the millisecond rounding of the stored time.
            tokio::time::sleep(window + Duration::from_millis(50)).await;
            if let Err(error) = writer.send(Op::PurgeExpired).await {
                tracing::warn!(%error, "delete of expired sessions failed");
            }
        });
        Ok(result)
    }

    /// Restores a session deleted from History while its undo window is
    /// open (FR-REP-008). Returns `{id, status}`.
    pub async fn restore_to_history(&self, id: String) -> Result<Value, String> {
        self.send(Op::HistoryRestore(id)).await
    }

    /// Runs the recompute job of one session (FR-DATA-007).
    pub async fn recompute(&self, id: String, control_ms: u32) -> Result<Value, String> {
        self.send(Op::Recompute { id, control_ms }).await
    }

    /// The metrics of the shots `numbers` of the stored session `id`, after
    /// the writes before this request (`live-metrics-consistency` D1). The
    /// answer has the form of `HistoryStore::session_metrics`, with the
    /// rows of these shots only.
    pub async fn shot_metrics(
        &self,
        id: String,
        numbers: Vec<usize>,
        control_ms: u32,
    ) -> Result<Value, String> {
        self.send(Op::ShotMetrics {
            id,
            numbers,
            control_ms,
        })
        .await
    }

    /// Corrects a shot of an ended or recovered session (FR-CAL-011,
    /// FR-CAL-014).
    pub async fn correct_shot(
        &self,
        id: String,
        correction: correction::ShotCorrection,
    ) -> Result<Value, String> {
        self.send(Op::CorrectShot { id, correction }).await
    }

    /// Changes the shot delay of an ended or recovered session (FR-PAR-014).
    pub async fn shot_delay(
        &self,
        id: String,
        delay_us: i64,
        fire_kind: Option<oosst_core::audio::FireKind>,
    ) -> Result<Value, String> {
        self.send(Op::ShotDelay {
            id,
            delay_us,
            fire_kind,
        })
        .await
    }

    /// Excludes a shot of an ended or recovered session from statistics,
    /// or includes it again (FR-SES-005).
    pub async fn exclude_shot(
        &self,
        id: String,
        request: exclusion::ShotExclusion,
    ) -> Result<Value, String> {
        self.send(Op::ExcludeShot { id, request }).await
    }

    /// Changes the kind of a shot of an ended or recovered session, with
    /// the new numbers and summary (FR-SES-011).
    pub async fn set_kind(
        &self,
        id: String,
        request: kind::ShotKindChange,
    ) -> Result<Value, String> {
        self.send(Op::SetKind { id, request }).await
    }

    /// Changes the title, notes, tags, conditions and the shooter of a
    /// stored session (FR-SES-008, FR-SES-013).
    pub async fn update_meta(
        &self,
        id: String,
        update: impl Into<metadata::MetaUpdate>,
    ) -> Result<Value, String> {
        let update = update.into();
        self.send(Op::Meta { id, update }).await
    }

    /// Adds, edits or deletes an annotation of session `id`
    /// (FR-COACH-005).
    pub async fn annotate(
        &self,
        id: String,
        change: annotations::AnnotationChange,
    ) -> Result<Value, String> {
        self.send(Op::Annotation { id, change }).await
    }

    /// Recalibrates an ended or recovered session from its raw detections
    /// (FR-CAL-014, FR-DATA-007).
    pub async fn recalibrate(
        &self,
        id: String,
        request: recalibration::Recalibration,
    ) -> Result<Value, String> {
        self.send(Op::Recalibrate { id, request }).await
    }

    /// The stored snapshot of a session (`None` when unknown).
    pub async fn stored_snapshot(&self, id: String) -> Result<Option<Snapshot>, String> {
        let value = self.send(Op::Snapshot(id)).await?;
        serde_json::from_value(value).map_err(error)
    }

    /// Stores the shot fingerprints of the default equipment profile.
    #[cfg(test)]
    pub async fn save_fingerprints(&self, fingerprints: Value) -> Result<(), String> {
        self.send(Op::Fingerprints(None, fingerprints))
            .await
            .map(|_| ())
    }

    /// Stores the shot fingerprints of the equipment profile `id`
    /// (FR-SHOT-005). An unknown id is an error.
    pub async fn save_equipment_fingerprints(
        &self,
        id: String,
        fingerprints: Value,
    ) -> Result<(), String> {
        self.send(Op::Fingerprints(Some(id), fingerprints))
            .await
            .map(|_| ())
    }

    /// Stores a new shooter from a validated patch and returns its row.
    pub async fn shooter_create(&self, patch: shooters::ShooterPatch) -> Result<Value, String> {
        self.send(Op::Shooter(None, patch)).await
    }

    /// Applies a validated patch to a shooter. Returns `Null` for an
    /// unknown id.
    pub async fn shooter_update(
        &self,
        id: String,
        patch: shooters::ShooterPatch,
    ) -> Result<Value, String> {
        self.send(Op::Shooter(Some(id), patch)).await
    }

    /// Gives the shooter `id`. Creates it with the validated `name` if the
    /// library has none (FR-HUB-008).
    pub async fn shooter_with_id(&self, id: String, name: String) -> Result<Value, String> {
        self.send(Op::ShooterWithId { id, name }).await
    }

    /// Gives the shooter with the validated `name`. Creates it if the
    /// library has none (FR-HUB-008).
    pub async fn shooter_named(&self, name: String) -> Result<Value, String> {
        self.send(Op::ShooterNamed(name)).await
    }

    /// Stores a new equipment profile from a validated patch.
    pub async fn equipment_create(
        &self,
        patch: equipment::EquipmentPatch,
    ) -> Result<Value, String> {
        self.send(Op::Equipment(None, patch)).await
    }

    /// Applies a validated patch to an equipment profile. Returns `Null`
    /// for an unknown id.
    pub async fn equipment_update(
        &self,
        id: String,
        patch: equipment::EquipmentPatch,
    ) -> Result<Value, String> {
        self.send(Op::Equipment(Some(id), patch)).await
    }

    /// The calibration profile of the equipment and the target. Creates an
    /// empty profile when none exists (FR-CAL-015).
    pub async fn calibration_profile(
        &self,
        equipment_id: String,
        target_id: String,
    ) -> Result<Value, String> {
        self.send(Op::CalibrationProfile {
            equipment_id,
            target_id,
        })
        .await
    }

    /// Appends an immutable calibration version and makes it current.
    /// Returns the version row (FR-CAL-015).
    pub async fn calibration_version_create(
        &self,
        version: calibration::NewVersion,
    ) -> Result<Value, String> {
        self.send(Op::CalibrationVersion(version)).await
    }

    /// Stores a validated custom or imported preset and returns its row
    /// (FR-MOD-005).
    pub async fn preset_create(&self, preset: mode_presets::NewPreset) -> Result<Value, String> {
        self.send(Op::PresetCreate(preset)).await
    }

    /// Replaces the name and the validated document of a stored preset.
    /// Returns `Null` for an unknown id (FR-MOD-005).
    pub async fn preset_update(
        &self,
        id: String,
        name: String,
        json: String,
    ) -> Result<Value, String> {
        self.send(Op::PresetUpdate(id, name, json)).await
    }

    /// Deletes a stored preset. Returns true when it existed (FR-MOD-005).
    pub async fn preset_delete(&self, id: String) -> Result<bool, String> {
        self.send(Op::PresetDelete(id))
            .await
            .map(|deleted| deleted == Value::Bool(true))
    }

    /// Stores a validated custom target and returns its row (FR-SCO-008).
    pub async fn target_create(
        &self,
        id: String,
        name: String,
        json: String,
    ) -> Result<Value, String> {
        self.send(Op::TargetCreate(id, name, json)).await
    }

    /// Replaces a custom target; the version grows by 1. Returns `Null` for
    /// an unknown id (FR-SCO-008).
    pub async fn target_update(
        &self,
        id: String,
        name: String,
        json: String,
    ) -> Result<Value, String> {
        self.send(Op::TargetUpdate(id, name, json)).await
    }

    /// Deletes a custom target. Returns true when it existed (FR-SCO-008).
    pub async fn target_delete(&self, id: String) -> Result<bool, String> {
        self.send(Op::TargetDelete(id))
            .await
            .map(|deleted| deleted == Value::Bool(true))
    }

    /// Restores the backup `name` after a safety backup (FR-SET-009).
    pub async fn restore_backup(
        &self,
        library: std::path::PathBuf,
        name: String,
    ) -> Result<Value, String> {
        self.send(Op::Restore(library, name)).await
    }

    /// Deletes every stored session after a safety backup (FR-SET-009).
    pub async fn delete_sessions(&self, library: std::path::PathBuf) -> Result<Value, String> {
        self.send(Op::DeleteSessions(library)).await
    }

    /// Imports a checked `.oosst` file in one transaction (FR-DATA-005).
    /// Returns `{status, id, …}`; `status` `conflict` changes nothing.
    pub async fn import_session(
        &self,
        path: std::path::PathBuf,
        id: String,
        on_conflict: archive::OnConflict,
    ) -> Result<Value, String> {
        self.send(Op::Import(path, id, on_conflict)).await
    }

    /// Stores a paired client with the hash of its token (FR-NET-003).
    pub async fn paired_client(&self, client: paired::NewClient) -> Result<(), String> {
        self.send(Op::PairedClient(client)).await.map(|_| ())
    }

    /// Sets `last_seen_utc` of a paired client (FR-NET-006).
    pub async fn paired_seen(&self, client_id: String, utc: String) -> Result<(), String> {
        self.send(Op::PairedSeen(client_id, utc)).await.map(|_| ())
    }

    /// Deletes a paired client. Returns true when it existed (FR-NET-006).
    pub async fn paired_delete(&self, client_id: String) -> Result<bool, String> {
        self.send(Op::PairedDelete(client_id))
            .await
            .map(|deleted| deleted == Value::Bool(true))
    }

    /// The persistent station id (FR-NET-004, docs/16 §4.5). The first
    /// call stores `candidate`. Each later call gives the stored id.
    pub async fn station_id(&self, candidate: String) -> Result<String, String> {
        match self.send(Op::StationId(candidate)).await? {
            Value::String(id) => Ok(id),
            other => Err(format!("station id is not a string: {other}")),
        }
    }

    /// Stores a selected sensor; `None` forgets it (FR-SEN-002).
    pub async fn select_sensor(
        &self,
        id: String,
        selection: Option<crate::sensors::Selection>,
    ) -> Result<(), String> {
        self.send(Op::SelectSensor(id, selection)).await.map(|_| ())
    }

    /// Stores the imported comparison results; `None` removes them (FR-REP-012).
    pub async fn store_comparisons(
        &self,
        document: Option<oosst_core::comparison::ReferenceResults>,
    ) -> Result<(), String> {
        self.send(Op::Comparisons(document)).await.map(|_| ())
    }

    /// Stores a row of the collection journal of a hub (FR-HUB-007).
    pub async fn collected(
        &self,
        station_id: String,
        session_id: String,
        entry: collected::Entry,
    ) -> Result<(), String> {
        self.send(Op::Collected(station_id, session_id, entry))
            .await
            .map(|_| ())
    }
}

/// The test side of [`HistoryWriter::gated`].
#[cfg(test)]
pub struct SaveGate {
    arrivals: mpsc::UnboundedReceiver<bool>,
    verdict: mpsc::UnboundedSender<Result<(), String>>,
    open: Arc<std::sync::atomic::AtomicBool>,
}

#[cfg(test)]
impl SaveGate {
    /// `true` lets each later save go on. `false` holds each later save.
    pub fn set_open(&self, open: bool) {
        self.open.store(open, Ordering::Relaxed);
    }

    /// True when a full save comes to the gate within `time`.
    pub async fn full_save_within(&mut self, time: Duration) -> bool {
        matches!(
            tokio::time::timeout(time, self.arrivals.recv()).await,
            Ok(Some(false))
        )
    }

    /// Waits until a save is at the gate. True for a light write.
    pub async fn arrived(&mut self) -> bool {
        tokio::time::timeout(Duration::from_secs(10), self.arrivals.recv())
            .await
            .expect("a save within 10 s")
            .expect("gated writer")
    }

    /// Lets one save go on.
    pub fn release(&self) {
        self.verdict.send(Ok(())).expect("gated writer");
    }

    /// Makes one save fail.
    pub fn fail(&self) {
        self.verdict
            .send(Err("test storage failure".to_owned()))
            .expect("gated writer");
    }
}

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

/// State of the writer thread.
struct Writer {
    connection: Connection,
    cache: rows::RowCache,
    aim: aim::AimStreams,
    streams: streams::AuxStreams,
    stats: Arc<HistoryStats>,
    /// The start of the commit of the save that runs now
    /// (`windows-write-cost` design D1).
    commit_started: Option<Instant>,
}

impl Writer {
    /// Checkpoints the WAL and closes the connection (`Op::Close`).
    fn close(self) -> Result<Value, String> {
        self.connection
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(error)?;
        self.connection
            .close()
            .map(|()| Value::Null)
            .map_err(|(_, failure)| error(failure))
    }

    /// Runs `op`. A panic in an operation is an error of this operation
    /// only (NFR-REL-017): the unwind rolls the transaction back, and the
    /// writer thread continues, so the station can save the next shot.
    fn run(&mut self, op: &Op) -> Result<Value, String> {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.handle(op)));
        result.unwrap_or_else(|_| {
            // The operation can have stopped between two changes of them.
            self.forget_all();
            tracing::error!(
                kind = OP_KINDS[usize::from(op.kind())],
                "History operation panicked"
            );
            Err("Internal error in the History writer. Read the station log".to_owned())
        })
    }

    /// True while the session actor saves a session (NFR-REL-017). At the
    /// start of the station, `settle` closed each interrupted session.
    fn records(&self) -> bool {
        let open = self
            .connection
            .prepare_cached(
                "SELECT 1 FROM session WHERE status IN ('created','running','paused') LIMIT 1",
            )
            .and_then(|mut statement| statement.exists([]));
        // A database error: do not start more work.
        open.unwrap_or(true)
    }

    fn handle(&mut self, op: &Op) -> Result<Value, String> {
        match op {
            #[cfg(test)]
            Op::Panic => panic!("test panic in the History writer"),
            // The writer thread closes the connection itself.
            Op::Close => Err("history writer closed".to_owned()),
            Op::Save(request) => {
                let backup = (self.aim.clone(), self.streams.clone());
                let result = save(self, request);
                if result.is_err() {
                    // The transaction rolled back: forget what it wrote.
                    (self.aim, self.streams) = backup;
                    self.cache.clear();
                } else {
                    self.stats
                        .snippets
                        .fetch_add(request.snippets.len() as u64, Ordering::Relaxed);
                }
                result.map(|()| Value::Null)
            }
            Op::Delete(id) => {
                self.cache.clear();
                self.aim.forget(id);
                self.streams.forget(id);
                delete(&mut self.connection, id).map(|()| Value::Null)
            }
            Op::HistoryDelete { id, window } => {
                removal::mark_deleted(&self.connection, id, *window)
            }
            Op::HistoryRestore(id) => removal::restore(&self.connection, id),
            Op::PurgeExpired => {
                let expired = removal::expired(&self.connection)?;
                for id in &expired {
                    self.cache.clear();
                    self.aim.forget(id);
                    self.streams.forget(id);
                    delete(&mut self.connection, id)?;
                }
                Ok(json!({ "deleted": expired }))
            }
            Op::Recompute { id, control_ms } => {
                self.cache.clear();
                let result = recompute::run(&mut self.connection, id, *control_ms);
                if result.is_ok() {
                    self.stats.recomputed.fetch_add(1, Ordering::Relaxed);
                }
                result
            }
            Op::ShotMetrics {
                id,
                numbers,
                control_ms,
            } => metrics_rows(&self.connection, id, *control_ms, Some(numbers))
                .map(|rows| rows.unwrap_or(Value::Null)),
            Op::CorrectShot { id, correction } => {
                self.cache.clear();
                self.aim.forget(id);
                correction::run(&mut self.connection, id, correction)
            }
            Op::ExcludeShot { id, request } => {
                self.cache.clear();
                exclusion::run(&mut self.connection, id, request)
            }
            Op::ShotDelay {
                id,
                delay_us,
                fire_kind,
            } => {
                self.cache.clear();
                delay::run(&mut self.connection, id, *delay_us, *fire_kind)
            }
            Op::SetKind { id, request } => {
                self.cache.clear();
                kind::run(&mut self.connection, id, request)
            }
            Op::Meta { id, update } => metadata::run(&mut self.connection, id, update.clone()),
            Op::Annotation { id, change } => annotations::run(&mut self.connection, id, change),
            Op::Recalibrate { id, request } => {
                self.cache.clear();
                self.aim.forget(id);
                recalibration::run(&mut self.connection, id, request)
            }
            Op::Snapshot(id) => stored::read(&self.connection, id)?
                .map_or(Ok(Value::Null), |snapshot| {
                    serde_json::to_value(snapshot).map_err(error)
                }),
            Op::Fingerprints(id, value) => {
                let changed = self
                    .connection
                    .execute(
                        &format!(
                            "UPDATE equipment_profile SET fingerprints_json=?1,updated_utc={}
                            WHERE id=coalesce(?2,
                            (SELECT id FROM equipment_profile ORDER BY created_utc,id LIMIT 1))",
                            schema::NOW_UTC
                        ),
                        params![value.to_string(), id],
                    )
                    .map_err(error)?;
                match id {
                    Some(id) if changed == 0 => Err(format!("Equipment profile {id} not found")),
                    _ => Ok(Value::Null),
                }
            }
            Op::Shooter(None, patch) => shooters::create(&self.connection, patch),
            Op::Shooter(Some(id), patch) => shooters::update(&self.connection, id, patch),
            Op::ShooterWithId { id, name } => shooters::with_id(&self.connection, id, name),
            Op::ShooterNamed(name) => shooters::named(&self.connection, name),
            Op::Equipment(None, patch) => equipment::create(&self.connection, patch),
            Op::Equipment(Some(id), patch) => equipment::update(&self.connection, id, patch),
            Op::ShooterDelete(id) => {
                profile_delete::answer(profile_delete::shooter(&mut self.connection, id)?)
            }
            Op::EquipmentDelete(id) => {
                profile_delete::answer(profile_delete::equipment(&mut self.connection, id)?)
            }
            Op::CalibrationProfile {
                equipment_id,
                target_id,
            } => calibration::profile(&self.connection, equipment_id, target_id),
            Op::CalibrationVersion(version) => {
                calibration::create_version(&mut self.connection, version)
            }
            Op::PresetCreate(preset) => mode_presets::insert(&self.connection, preset),
            Op::PresetUpdate(id, name, json) => {
                mode_presets::update(&self.connection, id, name, json)
            }
            Op::PresetDelete(id) => mode_presets::delete(&self.connection, id),
            Op::TargetCreate(id, name, json) => {
                custom_targets::insert(&self.connection, id, name, json)
            }
            Op::TargetUpdate(id, name, json) => {
                custom_targets::update(&self.connection, id, name, json)
            }
            Op::TargetDelete(id) => custom_targets::delete(&self.connection, id),
            Op::Import(path, id, on_conflict) => {
                self.forget_all();
                let answer = archive::import(&mut self.connection, path, id, *on_conflict)?;
                self.recompute_import(&answer);
                Ok(answer)
            }
            Op::Restore(library, name) => {
                self.forget_all();
                backups::restore(&mut self.connection, library, name, &now_utc())
            }
            Op::DeleteSessions(library) => {
                self.forget_all();
                backups::delete_sessions(&mut self.connection, library, &now_utc())
            }
            Op::PairedClient(client) => paired::insert(&self.connection, client),
            Op::PairedSeen(id, utc) => paired::seen(&self.connection, id, utc),
            Op::PairedDelete(id) => paired::delete(&self.connection, id),
            Op::StationId(candidate) => station::station_id(&self.connection, candidate),
            Op::SelectSensor(id, selection) => {
                sensors::store(&self.connection, id, selection.as_ref())
            }
            Op::Comparisons(document) => comparisons::store(&self.connection, document.as_ref()),
            Op::Collected(station, session, entry) => {
                collected::store(&self.connection, station, session, entry)
            }
        }
    }
}

impl Writer {
    /// Forgets the rows and streams written last: the operation replaces
    /// stored sessions.
    fn forget_all(&mut self) {
        self.cache.clear();
        self.aim = aim::AimStreams::default();
        self.streams = streams::AuxStreams::default();
    }

    /// Recomputes an imported session that another core version derived
    /// (FR-SCO-009, docs/16 §6). The answer of the import comes after it, so
    /// each later read has the values of this core version. A failure keeps
    /// the imported session: the next start recomputes it.
    fn recompute_import(&mut self, answer: &Value) {
        if !matches!(
            answer["status"].as_str(),
            Some("imported" | "replaced" | "copied")
        ) {
            return;
        }
        let id = answer["id"].as_str().unwrap_or_default().to_owned();
        let result = recompute::stale_sessions(&self.connection).and_then(|stale| {
            if !stale.contains(&id) {
                return Ok(Value::Null);
            }
            self.handle(&Op::Recompute {
                id: id.clone(),
                control_ms: oosst_core::metrics::default_control_ms(),
            })
        });
        if let Err(message) = result {
            tracing::warn!(%id, %message, "recompute of the imported session failed");
        }
    }
}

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
                            let control_ms = oosst_core::metrics::default_control_ms();
                            let op = Op::Recompute {
                                id: id.clone(),
                                control_ms,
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

    pub fn sessions(&self) -> Result<Value, String> {
        let connection = self.reader()?;
        let mut sessions = Vec::new();
        listed_sessions(&connection, None, |id, row, snapshot| {
            let snapshot = match snapshot {
                Ok(snapshot) => snapshot,
                Err(problem) => {
                    tracing::warn!(%problem, "unreadable session in the list");
                    sessions.push(stored::unreadable_entry(&connection, id)?);
                    return Ok(());
                }
            };
            let started: String = row.get("started_utc").map_err(error)?;
            let updated: String = row.get("updated_utc").map_err(error)?;
            let lane: Option<String> = row.get("lane").map_err(error)?;
            let analysis = result_analysis(&snapshot, true);
            sessions.push(json!({"id":snapshot.session_id,"title":snapshot.title,"target_id":snapshot.target_id,
                "input_mode":snapshot.input_mode,"status":snapshot.status,"elapsed_us":snapshot.elapsed_us,
                "started_utc":started,"updated_utc":updated,"analysis":analysis,"lane":lane_value(lane),
                "notes":snapshot.notes,"tags":snapshot.tags,"conditions":snapshot.conditions,
                "discipline_id":snapshot.discipline_id,"preset_id":snapshot.preset_id,
                "preset_name":snapshot.preset_name,"shooter_id":snapshot.shooter_id,
                "fire_mode":snapshot.fire_mode.map(oosst_core::audio::SessionFireMode::as_str)}));
            Ok(())
        })?;
        Ok(json!(sessions))
    }

    /// One entry per listed session for the progress view (FR-HIST-002…004,
    /// docs/11 §6): totals, series, mean radius and the mean of each stored
    /// shot metric of the valid shots.
    pub fn progress(&self) -> Result<Value, String> {
        let connection = self.reader()?;
        let mut means = connection
            .prepare(
                "SELECT m.key,coalesce(s.fire_mode,?3)='cartridge',sum(m.value),count(m.value)
                FROM shot_metric m JOIN shot s ON s.id=m.shot_id
                WHERE s.session_id=?1 AND s.status='valid' AND s.kind=?2
                GROUP BY 1,2 ORDER BY 1,2",
            )
            .map_err(error)?;
        let mut entries = Vec::new();
        listed_sessions(&connection, None, |id, row, snapshot| {
            // The session list shows a session that cannot be read (A10).
            let snapshot = match snapshot {
                Ok(snapshot) => snapshot,
                Err(problem) => {
                    tracing::warn!(%problem, "unreadable session not in the progress view");
                    return Ok(());
                }
            };
            let started: String = row.get("started_utc").map_err(error)?;
            let analysis = result_analysis(&snapshot, false);
            let kind = result_kind(&snapshot)
                .and_then(|kind| serde_json::to_value(kind).ok()?.as_str().map(str::to_owned));
            // The training volume counts each shot fired (FR-HIST-004).
            let counted = snapshot.shots.iter().filter(|s| s.counts_in_results());
            let shots = counted.count();
            // FR-SHOT-015: the dry shots of these shots.
            let dry_shots = snapshot
                .shots
                .iter()
                .filter(|shot| {
                    shot.counts_in_results()
                        && shot.fire_mode == Some(oosst_core::audio::FireMode::Dry)
                })
                .count();
            let fire_mode = snapshot
                .fire_mode
                .and_then(oosst_core::audio::SessionFireMode::single)
                .map(oosst_core::audio::FireMode::as_str);
            let sums = means
                .query_map(params![id, kind, fire_mode], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                })
                .map_err(error)?
                .filter_map(Result::ok);
            let metrics = metric_means(sums);
            entries.push(json!({
                "id": id, "title": snapshot.title, "date": started.get(..10).unwrap_or_default(),
                "started_utc": started,
                "shooter_id": snapshot.shooter_id, "discipline_id": snapshot.discipline_id,
                "preset_id": snapshot.preset_id, "preset_name": snapshot.preset_name,
                "fire_mode": snapshot.fire_mode.map(oosst_core::audio::SessionFireMode::as_str),
                "dry_shots": dry_shots,
                "shots": shots, "result_shots": analysis.shots, "total_tenths": analysis.total_tenths,
                "average_tenths": analysis.average_tenths, "series_tenths": analysis.series_tenths,
                // FR-SCO-010: the same values in whole points.
                "total_int": analysis.total_int, "average_int": analysis.average_int,
                "series_int": result_series_int(&snapshot),
                "mean_radius_mm": analysis.mean_radius_mm, "complete": snapshot.status == "ended",
                "metrics": metrics,
            }));
            Ok(())
        })?;
        Ok(json!(entries))
    }

    pub fn session(&self, id: &str) -> Result<Option<Value>, String> {
        let connection = self.reader()?;
        session_detail(&connection, id)
    }

    pub fn session_metrics(&self, id: &str, control_ms: u32) -> Result<Option<Value>, String> {
        metrics_rows(&self.reader()?, id, control_ms, None)
    }

    #[cfg(test)]
    pub fn shot(&self, id: &str, number: usize) -> Result<Option<Value>, String> {
        self.shot_with_control(id, number, oosst_core::metrics::default_control_ms())
    }

    pub fn shot_with_control(
        &self,
        id: &str,
        number: usize,
        control_ms: u32,
    ) -> Result<Option<Value>, String> {
        let connection = self.reader()?;
        let Some((snapshot, faces)) = session_with_faces(&connection, id)? else {
            return Ok(None);
        };
        let Some(shot) = snapshot.shots.iter().find(|shot| shot.number == number) else {
            return Ok(None);
        };
        let points = read_points(&aim::SampleReader::new(&connection, id)?, shot)?;
        let analysis = shot_trace_analysis(&points, &analysis_shot(shot), shot.t_us);
        let target = faces.of(shot).ok_or_else(|| unknown_face(shot))?;
        let params = stored_metric_params(&connection, id, control_ms)?;
        let index = snapshot
            .shots
            .iter()
            .position(|other| other.number == number)
            .unwrap_or_default();
        let center = snapshot_centers(&snapshot, &params)[index];
        let previous = crate::session_actor::view::previous_shot_us(&snapshot.shots, shot.t_us);
        let metrics = oosst_core::metrics::shot_metrics(
            &points,
            target,
            &analysis_shot(shot),
            shot.t_us,
            previous,
            center,
            &params.for_fire_mode(snapshot.shot_fire_mode(shot)),
        );
        let timeline = oosst_core::metrics::timeline(&points, target, shot.t_us);
        let shift = oosst_core::metrics::shift_curve(&points, target, shot.t_us);
        // `now_us` is the session clock of `t_us` (0 in sessions recorded
        // before it existed, which used the active time as clock).
        let audio = audio::shot_audio(
            &connection,
            id,
            shot.episode_start_us,
            shot.t_us.saturating_add(oosst_core::trace::post_shot_us()),
        )?;
        let complete = snapshot.status != "running"
            || shot.followthrough_complete
            || snapshot.now_us.max(snapshot.elapsed_us)
                > shot.t_us.saturating_add(oosst_core::trace::post_shot_us());
        Ok(Some(
            json!({"shot":shot,"points":points,"analysis":analysis,"metrics":metrics,"timeline":timeline,"shift":shift,"complete":complete,"audio":audio}),
        ))
    }
}

/// The settings of the stored session `id`, with the former shot keys
/// converted (A12, design decision 6): the source gate set is the session
/// fire mode; the live delay is the one of the gun type of the session
/// equipment profile, else of the session fire mode. A stored session
/// keeps each value (A9).
pub(crate) fn stored_session_settings(
    connection: &Connection,
    id: &str,
) -> Result<Option<Settings>, String> {
    use oosst_core::audio::{FireMode, GunType};
    let row: Option<(Option<String>, Option<String>, Option<String>)> = connection
        .query_row(
            "SELECT s.settings_json,s.fire_mode,e.gun_type FROM session s
                LEFT JOIN equipment_profile e ON e.id=s.equipment_id WHERE s.id=?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(error)?;
    let Some((Some(text), fire_mode, gun_type)) = row else {
        return Ok(None);
    };
    let session_mode: Option<FireMode> =
        fire_mode.and_then(|mode| serde_json::from_value(Value::String(mode)).ok());
    let live_fire_mode = match (gun_type.as_deref().and_then(GunType::parse), session_mode) {
        (Some(gun), _) => gun.live_fire_mode(),
        (None, Some(mode @ (FireMode::Air | FireMode::Cartridge))) => mode,
        (None, _) => FireMode::Air,
    };
    let context = oosst_core::settings::MigrateContext {
        source_fire_mode: session_mode.unwrap_or(FireMode::Dry),
        live_fire_mode,
        keep_defaults: true,
    };
    // FR-DET-008: the former px detection settings convert with the image
    // width of the session frames, which the calibration of the session
    // used, so a recompute gives the same px values (A9).
    let image_width = aim::raw_frame(connection, id)?.map(|(_, frame)| frame.width_px);
    Ok(crate::app_settings::stored_settings(
        "session settings",
        &text,
        context,
        image_width,
    ))
}

/// The settings snapshot of a new session (docs/16 §4.3). The lane name
/// is the resolved lane name of the session start (FR-PAR-019): a null
/// `station.lane_name` becomes the host name. The snapshot stays a valid
/// settings document.
fn session_settings_json(settings: &Settings) -> Result<String, String> {
    let mut snapshot = settings.clone();
    snapshot.station.lane_name = Some(crate::network::lane(&settings.station).name);
    serde_json::to_string(&snapshot).map_err(error)
}

/// The SQL of the `lane` object of a session (FR-PAR-019): name and
/// number from `settings_json`, or null when the session has no
/// settings snapshot.
const LANE_SQL: &str = "CASE WHEN json_valid(settings_json) THEN json_object(
    'name',json_extract(settings_json,'$.station.lane_name'),
    'number',json_extract(settings_json,'$.station.lane_number')) END";

/// The `lane` value of a row: the JSON text of [`LANE_SQL`].
fn lane_value(text: Option<String>) -> Value {
    text.and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null)
}

/// The snapshot text of a row of [`listed_sessions`]. A row with another
/// column that a list cannot read is an unreadable session too.
fn readable_text<'row>(row: &'row rusqlite::Row<'_>) -> Result<&'row str, String> {
    for column in ["started_utc", "updated_utc"] {
        row.get_ref(column)
            .map_err(error)?
            .as_str()
            .map_err(|problem| format!("{column}: {problem}"))?;
    }
    row.get_ref("snapshot_json")
        .map_err(error)?
        .as_str()
        .map_err(error)
}

/// Gives each session that is not deleted to `entry`, the newest first: its
/// id, its row and its snapshot without the parts that a list does not use
/// (`stored::parse_for_list`). It holds one session at a time in the memory
/// (NFR-PERF-013). `range` limits the start time of the sessions.
fn listed_sessions(
    connection: &Connection,
    range: Option<&results::ResultRange>,
    mut entry: impl FnMut(&str, &rusqlite::Row<'_>, Result<Snapshot, String>) -> Result<(), String>,
) -> Result<(), String> {
    let mut statement = connection
        .prepare(&format!(
            "SELECT id,snapshot_json,started_utc,updated_utc,{LANE_SQL} AS lane FROM session
            WHERE status!='discarded' AND (?1 IS NULL OR started_utc>=?1)
            AND (?2 IS NULL OR started_utc<?2) ORDER BY started_utc DESC,id DESC"
        ))
        .map_err(error)?;
    let (from, to) = range.map(|range| (&range.from, &range.to)).unzip();
    let mut rows = statement.query([from, to]).map_err(error)?;
    while let Some(row) = rows.next().map_err(error)? {
        let id: String = match row.get(0) {
            Ok(id) => id,
            Err(problem) => {
                tracing::warn!(%problem, "a session without a readable id is not in the list");
                continue;
            }
        };
        let snapshot = readable_text(row).and_then(|text| {
            let mut snapshot = stored::parse_for_list(connection, &id, text)?;
            snapshot.label_older_shots();
            Ok(snapshot)
        });
        entry(&id, row, snapshot)?;
    }
    Ok(())
}

/// The metrics of the shots of a stored session, from its stored samples
/// (FR-MET-002, FR-DATA-007): all shots, or only the shots `numbers`. The
/// History metrics read and the live session (`HistoryWriter::shot_metrics`)
/// use it.
fn metrics_rows(
    connection: &Connection,
    id: &str,
    control_ms: u32,
    numbers: Option<&[usize]>,
) -> Result<Option<Value>, String> {
    let Some((snapshot, faces)) = session_with_faces(connection, id)? else {
        return Ok(None);
    };
    let params = stored_metric_params(connection, id, control_ms)?;
    let centers = snapshot_centers(&snapshot, &params);
    let samples = aim::SampleReader::new(connection, id)?;
    let mut rows = Vec::new();
    for (index, shot) in snapshot.shots.iter().enumerate() {
        if numbers.is_some_and(|numbers| !numbers.contains(&shot.number)) {
            continue;
        }
        let Some(target) = faces.of(shot) else {
            rows.push(json!({"number":shot.number,"metrics":shot.metrics}));
            continue;
        };
        let points = read_points(&samples, shot)?;
        let metrics = oosst_core::metrics::shot_metrics(
            &points,
            target,
            &analysis_shot(shot),
            shot.t_us,
            crate::session_actor::view::previous_shot_us(&snapshot.shots, shot.t_us),
            centers[index],
            &params.for_fire_mode(snapshot.shot_fire_mode(shot)),
        );
        rows.push(json!({"number":shot.number,"metrics":metrics}));
    }
    Ok(Some(
        json!({"control_ms":control_ms,"definitions":oosst_core::metrics::definitions(),"rows":rows}),
    ))
}

/// The answer for a shot on a custom target that the library does not have.
fn unknown_face(shot: &crate::session_actor::ShotView) -> String {
    format!("Target {} is not in the library", shot.target_id)
}

/// The snapshot of the stored session `id` with the values that a reader
/// needs for an older session, and its faces. `None` for an unknown session.
fn session_with_faces(
    connection: &Connection,
    id: &str,
) -> Result<Option<(Snapshot, faces::Faces)>, String> {
    let Some(mut snapshot) = stored::read(connection, id)? else {
        return Ok(None);
    };
    snapshot.label_older_shots();
    let target: String = connection
        .query_row("SELECT target_json FROM session WHERE id=?1", [id], |row| {
            row.get(0)
        })
        .map_err(error)?;
    let faces = faces::Faces::load(&target, &snapshot)?;
    Ok(Some((snapshot, faces)))
}

fn session_detail(connection: &Connection, id: &str) -> Result<Option<Value>, String> {
    // `raw_detections`: a recalibration can recompute the session from its
    // raw detections (a raw frame and calibration events, docs/10 §8).
    // Sessions without them allow only a zero correction (FR-CAL-014).
    type Row = (
        String,
        String,
        String,
        String,
        Option<String>,
        bool,
        Option<String>,
    );
    let row: Option<Row> = connection
        .query_row(
            &format!(
                "SELECT snapshot_json,target_json,started_utc,updated_utc,calibration_profile_id,
            EXISTS(SELECT 1 FROM stream WHERE session_id=?1 AND kind='aim.v1'
                AND json_extract(meta_json,'$.raw_frame') IS NOT NULL)
            AND EXISTS(SELECT 1 FROM calibration_event WHERE session_id=?1),{LANE_SQL}
            FROM session WHERE id=?1"
            ),
            [id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            },
        )
        .optional()
        .map_err(error)?;
    let Some((text, target, started, updated, profile_id, raw_detections, lane)) = row else {
        return Ok(None);
    };
    let mut snapshot = stored::parse(connection, id, &text)?;
    snapshot.label_older_shots();
    // A session stored before the shots had the size of a full series.
    if snapshot.shots.iter().any(|shot| shot.series_size.is_none()) {
        let preset = exclusion::StoredPreset::for_display(connection, id);
        for shot in &mut snapshot.shots {
            if shot.series_size.is_none() {
                Arc::make_mut(shot).series_size =
                    preset.full_series(shot.phase_index, shot.window_index);
            }
        }
    }
    let mut target: Value = serde_json::from_str(&target).map_err(error)?;
    // The effective diameter scored the shots (FR-SCO-006), so the metrics,
    // the drawings, the exports and the report of the session use it.
    let first = target["id"].as_str().unwrap_or_default();
    if let Some(mm) = faces::first_projectile(first, &snapshot) {
        target["default_projectile_diameter_mm"] = json!(mm);
    }
    let analysis = result_analysis(&snapshot, true);
    let shot_delays = delay::stored_delays(connection, id, &snapshot);
    let timing = oosst_core::metrics::timing_analysis(
        &snapshot
            .shots
            .iter()
            .filter(|shot| shot.counts_in_results())
            .map(|shot| shot.t_us)
            .collect::<Vec<_>>(),
    );
    Ok(Some(
        json!({"snapshot":snapshot,"target":target,"analysis":analysis,
        "timing":timing,"started_utc":started,"updated_utc":updated,
        "calibration_profile_id":profile_id,"raw_detections":raw_detections,
        "shot_delays_us":shot_delays,
        "lane":lane_value(lane)}),
    ))
}

/// Brings a library to the state after a start of the station. No session
/// is open, and no undo window is open: a confirmed discard or History
/// delete whose window a crash cut short still deletes the session
/// (docs/12 §2, FR-REP-008).
fn settle(connection: &mut Connection) -> Result<(), String> {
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
fn recover_interrupted(connection: &Connection) -> Result<(), String> {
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
fn end_open_intervals(connection: &Connection, id: &str, now_us: i64) -> Result<(), String> {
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

/// A trace that ends more than this time before its shot is not the trace
/// of the shot, µs. A shot position needs a sample at most
/// `trace.interp_max_ms` (200 ms at most) before the shot.
const TRACE_END_BEFORE_SHOT_US: i64 = 1_000_000;

/// The recorded samples of a shot's episode through its follow-through.
///
/// Before 2026-11-17 the station did not store the samples near a sound
/// that a rejection had held, and a promoted shot (FR-SHOT-011) got the
/// episode of the previous shot. The samples of the shot do not exist, so
/// the result is empty and not the trace of another shot (FR-REP-002).
fn read_points(
    samples: &aim::SampleReader<'_>,
    shot: &ShotView,
) -> Result<Vec<TracePoint>, String> {
    let points = read_episode_points(samples, shot)?;
    let ends_before_the_shot = points
        .last()
        .is_some_and(|point| point.t_us < shot.t_us.saturating_sub(TRACE_END_BEFORE_SHOT_US));
    Ok(if ends_before_the_shot {
        Vec::new()
    } else {
        points
    })
}

/// The recorded samples from the start of the shot's episode through the
/// follow-through of the shot.
fn read_episode_points(
    samples: &aim::SampleReader<'_>,
    shot: &ShotView,
) -> Result<Vec<TracePoint>, String> {
    let end_us = shot.t_us.saturating_add(oosst_core::trace::post_shot_us());
    if let Some(points) = samples.points(shot.episode_start_us, end_us)? {
        return Ok(points);
    }
    // Version-1 sessions keep their samples in `aim_sample`.
    let mut statement = samples
        .connection
        .prepare_cached(
            "SELECT x_mm,y_mm,t_us,seq,break_before FROM aim_sample
        WHERE session_id=?1 AND episode_start_us=?2 AND t_us<=?3 ORDER BY t_us,seq",
        )
        .map_err(error)?;
    let points = statement
        .query_map(
            params![samples.session_id, shot.episode_start_us, end_us],
            |row| {
                Ok(TracePoint {
                    x_mm: row.get(0)?,
                    y_mm: row.get(1)?,
                    t_us: row.get(2)?,
                    seq: {
                        let seq: i64 = row.get(3)?;
                        u64::try_from(seq)
                            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(3, seq))?
                    },
                    break_before: row.get(4)?,
                    interpolated_join: false,
                })
            },
        )
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    Ok(points)
}

/// The mean of each metric from its key, recoil flag, sum and count. The
/// recoil moves the aim after the shot, so the follow-through values of
/// such shots do not count (docs/11 §2.5).
fn metric_means(
    sums: impl Iterator<Item = (String, Option<bool>, Option<f64>, i64)>,
) -> BTreeMap<String, f64> {
    let mut totals: BTreeMap<String, (f64, i64)> = BTreeMap::new();
    for (key, recoil, sum, count) in sums {
        let left_out = recoil == Some(true) && oosst_core::metrics::is_follow_through(&key);
        if let (Some(sum), false) = (sum, left_out || key == "control_ms") {
            let total = totals.entry(key).or_default();
            *total = (total.0 + sum, total.1 + count);
        }
    }
    totals
        .into_iter()
        .map(|(key, (sum, count))| (key, sum / count as f64))
        .collect()
}

/// The totals and the group values of the result of a session
/// (FR-SCO-005, docs/11 §6): its match shots, else its practice shots, with
/// the counted values and the series of the session summary. Sighters do
/// not count. A session with only sighters shows its sighters when
/// `sighters` is set.
fn result_analysis(snapshot: &Snapshot, sighters: bool) -> oosst_core::analysis::GroupAnalysis {
    let kind = result_kind(snapshot);
    let mut analysis = group_analysis(&result_shots(snapshot, sighters));
    if kind.is_some() {
        let series = result_series(snapshot);
        analysis.set_series(
            series
                .iter()
                .map(|totals| u64::from(totals.total_tenths))
                .collect(),
        );
    }
    analysis
}

/// The totals of the series with result shots (FR-SES-007). A session that
/// a crash ended has no summary: the series numbers of its shots give the
/// series. The oldest sessions have no series numbers, so they have series
/// of the default size.
fn result_series(snapshot: &Snapshot) -> Vec<oosst_core::session::Totals> {
    let kind = result_kind(snapshot);
    let rows = match &snapshot.summary {
        Some(summary) => summary.series.clone(),
        None => {
            let views = snapshot.shots.iter();
            let mut shots: Vec<_> = views
                .map(|view| recompute::core_shot(view, rows::shot_run(snapshot, view)))
                .collect();
            if shots.iter().all(|shot| shot.series_index == 0) {
                let results = shots
                    .iter_mut()
                    .filter(|shot| shot.status.counts_in_statistics() && Some(shot.kind) == kind);
                for (index, shot) in results.enumerate() {
                    let full = index / oosst_core::session_stats::DEFAULT_SERIES_SIZE;
                    shot.series_index = u32::try_from(full + 1).unwrap_or(u32::MAX);
                }
            }
            oosst_core::session::series_rows_of(&shots)
        }
    };
    rows.into_iter()
        .filter(|row| Some(row.kind) == kind && row.totals.shots > 0)
        .map(|row| row.totals)
        .collect()
}

/// The shots of [`result_analysis`].
fn result_shots(snapshot: &Snapshot, sighters: bool) -> Vec<AnalysisShot> {
    let kind = result_kind(snapshot);
    snapshot
        .shots
        .iter()
        .filter(|shot| shot.counts_in_results())
        .filter(|shot| kind.map_or(sighters, |kind| shot.kind == kind))
        .map(|shot| analysis_shot(shot))
        .collect()
}

/// The series totals of [`result_analysis`] in whole points (FR-SCO-010), in
/// the same order.
fn result_series_int(snapshot: &Snapshot) -> Vec<u64> {
    result_series(snapshot)
        .iter()
        .map(|totals| u64::from(totals.total_int))
        .collect()
}

/// The kind of the result shots of a session (FR-SCO-005).
fn result_kind(snapshot: &Snapshot) -> Option<oosst_core::session::ShotKind> {
    let counted = snapshot
        .shots
        .iter()
        .filter(|shot| shot.counts_in_results());
    oosst_core::session::ShotKind::of_result(counted.map(|shot| shot.kind))
}

fn analysis_shot(shot: &ShotView) -> AnalysisShot {
    AnalysisShot {
        x_mm: shot.x_mm,
        y_mm: shot.y_mm,
        score_int: shot.score_int,
        score_tenths: shot.score_tenths,
        inner_ten: shot.inner_ten,
        counted_int: Some(shot.counted_int),
        counted_tenths: Some(shot.counted_tenths),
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

fn delete(connection: &mut Connection, id: &str) -> Result<(), String> {
    let transaction = connection.transaction().map_err(error)?;
    // `aim_sample` (version 1) has no cascade; the docs/16 rows cascade.
    transaction
        .execute("DELETE FROM aim_sample WHERE session_id=?1", [id])
        .map_err(error)?;
    transaction
        .execute("DELETE FROM session WHERE id=?1", [id])
        .map_err(error)?;
    transaction.commit().map_err(error)
}

fn save(writer: &mut Writer, request: &SaveRequest) -> Result<(), String> {
    if let Some(light) = request.light {
        return save_light(writer, request, light);
    }
    let snapshot = &*request.snapshot;
    let Some(id) = snapshot.session_id.as_ref() else {
        return Ok(());
    };
    let text = rows::snapshot_json(snapshot, &mut writer.cache)?;
    writer
        .stats
        .snapshot_bytes
        .store(text.len() as u64, Ordering::Relaxed);
    debug_assert_eq!(
        Some(&text),
        stored::text(snapshot).ok().as_ref(),
        "snapshot_json without the shot list"
    );
    let summary = snapshot
        .summary
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(error)?;
    // The discard commits after the undo window (docs/16 §4.6).
    let discard_after = (snapshot.status == "discarded")
        .then_some(snapshot.discard_at_us)
        .flatten()
        .map(|at| {
            format!(
                "+{:.3} seconds",
                (at - snapshot.now_us).max(0) as f64 / 1_000_000.0
            )
        });
    let transaction = writer.connection.transaction().map_err(error)?;
    let exists = transaction
        .query_row("SELECT 1 FROM session WHERE id=?1", [id], |_| Ok(()))
        .optional()
        .map_err(error)?
        .is_some();
    if !exists {
        // The row keeps its copy: the user can delete a custom target
        // after the session, while later writes of the session come.
        let target =
            crate::target_data(&snapshot.target_id).ok_or("Unknown target while saving history")?;
        // The preset that the engine runs (FR-MOD-005). A later change of
        // a custom preset in `mode_preset` does not change the copy.
        let preset = request.preset_json.clone().or_else(|| {
            snapshot
                .preset_id
                .as_deref()
                .and_then(crate::presets::document)
                .map(|preset| preset.to_string())
        });
        transaction
            .execute(
                "INSERT INTO session(id,title,target_id,input_mode,status,duration_us,snapshot_json,target_json,
                    core_version,mode_preset_json,settings_json,shooter_id,equipment_id,discipline_id,fire_mode)
                VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
                params![
                    id,
                    snapshot.title,
                    snapshot.target_id,
                    snapshot.input_mode,
                    snapshot.status,
                    snapshot.elapsed_us,
                    text,
                    target,
                    env!("CARGO_PKG_VERSION"),
                    preset,
                    session_settings_json(&request.settings)?,
                    snapshot.shooter_id,
                    snapshot.equipment_id,
                    snapshot.discipline_id,
                    snapshot.fire_mode.map(oosst_core::audio::SessionFireMode::as_str)
                ],
            )
            .map_err(error)?;
    }
    transaction
        .execute(
            &format!(
                "UPDATE session SET title=?2,status=?3,duration_us=?4,snapshot_json=?5,
                updated_utc={now},preview=?6,projectile_mm=?7,summary_json=?8,computed_with=?9,
                notes=?11,tags_json=?12,conditions_json=?13,shooter_id=?14,
                ended_utc=CASE WHEN ?3 IN ('ended','recovered') THEN coalesce(ended_utc,{now}) END,
                discard_after_utc=CASE WHEN ?10 IS NULL THEN NULL ELSE strftime('%Y-%m-%dT%H:%M:%fZ','now',?10) END
                WHERE id=?1",
                now = schema::NOW_UTC
            ),
            params![
                id,
                snapshot.title,
                snapshot.status,
                snapshot.elapsed_us,
                text,
                snapshot.preview,
                snapshot.projectile_mm,
                summary,
                oosst_core::VERSION,
                discard_after,
                snapshot.notes,
                serde_json::to_string(&snapshot.tags).map_err(error)?,
                serde_json::to_string(&snapshot.conditions).map_err(error)?,
                snapshot.shooter_id
            ],
        )
        .map_err(error)?;
    // Events first: shots and chunks resolve their version from them.
    calibration::insert_events(&transaction, id, &request.calibration_events)?;
    rows::sync(
        &transaction,
        id,
        snapshot,
        &request.extra,
        &mut writer.cache,
    )?;
    calibration::resolve_shots(&transaction, id)?;
    writer.aim.write(&transaction, request)?;
    writer.streams.write(&transaction, request)?;
    // A retroactive zero correction of the live session copies the
    // versions in its scope with Z + Δ, so a recompute from raw
    // detections gives the moved samples (docs/16 §4.7a).
    for shift in &request.shifts {
        let Some(applied_us) = shift.applied_us else {
            continue;
        };
        if shift.from_us.is_some_and(|from| from >= applied_us) {
            continue;
        }
        calibration::derive_in_scope(
            &transaction,
            id,
            shift.from_us,
            Some(applied_us),
            calibration::VersionReason::LastShot,
            |params| {
                let mut params = params.clone();
                params.zero_mm[0] += shift.dx_mm;
                params.zero_mm[1] += shift.dy_mm;
                params
            },
        )?;
    }
    for snippet in &request.snippets {
        rows::insert_snippet(&transaction, id, snippet)?;
    }
    writer.commit_started = Some(Instant::now());
    transaction.commit().map_err(error)
}

/// The time in ms of the row compare of a full write (`rows::sync` with a
/// filled row cache, so no row changes), for the actor load test
/// (NFR-REL-002, `shot-work-flat` design D1). It writes in a transaction
/// that it rolls back.
#[cfg(test)]
pub(crate) fn row_compare_ms(path: &std::path::Path, snapshot: &Snapshot, extra: &Extra) -> f64 {
    let Some(id) = snapshot.session_id.as_deref() else {
        return 0.0;
    };
    let mut connection = Connection::open(path).expect("row compare connection");
    let transaction = connection.transaction().expect("transaction");
    let mut cache = rows::RowCache::default();
    rows::sync(&transaction, id, snapshot, extra, &mut cache).expect("fill the row cache");
    let started = std::time::Instant::now();
    rows::sync(&transaction, id, snapshot, extra, &mut cache).expect("row compare");
    started.elapsed().as_secs_f64() * 1000.0
}

/// Runs the row sync of a full write for each snapshot of `snapshots`,
/// with one row cache, and commits. Returns the number of formatted shot
/// rows of each sync (`shot-work-flat` D5).
#[cfg(test)]
pub(crate) fn shot_formats(
    path: &std::path::Path,
    snapshots: &[&Snapshot],
    extra: &Extra,
) -> Vec<usize> {
    let mut connection = Connection::open(path).expect("row sync connection");
    let transaction = connection.transaction().expect("transaction");
    let mut cache = rows::RowCache::default();
    let mut formats = Vec::new();
    for snapshot in snapshots {
        let id = snapshot.session_id.as_deref().expect("stored session");
        let before = cache.shot_formats;
        rows::sync(&transaction, id, snapshot, extra, &mut cache).expect("row sync");
        formats.push(cache.shot_formats - before);
    }
    transaction.commit().expect("commit");
    formats
}

/// Runs the row sync of a full write for each snapshot of `snapshots`,
/// with one row cache, and commits after each sync. Returns the number of
/// shot rows that wait for an episode or sound event link after each sync
/// (`shot-work-flat` task 4.1).
#[cfg(test)]
pub(crate) fn link_waits(
    path: &std::path::Path,
    snapshots: &[&Snapshot],
    extra: &Extra,
) -> Vec<usize> {
    let mut connection = Connection::open(path).expect("row sync connection");
    let mut cache = rows::RowCache::default();
    let mut waits = Vec::new();
    for snapshot in snapshots {
        let id = snapshot.session_id.as_deref().expect("stored session");
        let transaction = connection.transaction().expect("transaction");
        rows::sync(&transaction, id, snapshot, extra, &mut cache).expect("row sync");
        transaction.commit().expect("commit");
        waits.push(cache.unlinked_count());
    }
    waits
}

/// The `snapshot_json` text of each snapshot of `snapshots`, made with one
/// row cache as a sequence of full writes makes it (`shot-work-flat` task
/// 4.1).
#[cfg(test)]
pub(crate) fn snapshot_texts(snapshots: &[&Snapshot]) -> Vec<String> {
    let mut cache = rows::RowCache::default();
    snapshots
        .iter()
        .map(|snapshot| rows::snapshot_json(snapshot, &mut cache).expect("snapshot json"))
        .collect()
}

/// The time in ms of `snapshot_json` of a full write with a filled row
/// cache (no shot changed), for the actor load test (NFR-REL-002,
/// `shot-work-flat` task 4.1).
#[cfg(test)]
pub(crate) fn snapshot_json_ms(snapshot: &Snapshot) -> f64 {
    let mut cache = rows::RowCache::default();
    rows::snapshot_json(snapshot, &mut cache).expect("fill the text cache");
    let started = std::time::Instant::now();
    rows::snapshot_json(snapshot, &mut cache).expect("snapshot json");
    started.elapsed().as_secs_f64() * 1000.0
}

/// Writes every normalised row of the stored session again with an empty
/// row cache, as the first write of a session does (`shot-work-flat` task
/// 2.1). The upserts keep the row ids.
#[cfg(test)]
pub(crate) fn full_row_rewrite(path: &std::path::Path, snapshot: &Snapshot, extra: &Extra) {
    let id = snapshot.session_id.as_deref().expect("stored session");
    let mut connection = Connection::open(path).expect("rewrite connection");
    let transaction = connection.transaction().expect("transaction");
    rows::sync(
        &transaction,
        id,
        snapshot,
        extra,
        &mut rows::RowCache::default(),
    )
    .expect("full rewrite");
    transaction.commit().expect("commit");
}

/// The light periodic write (FR-DATA-002, docs/16 §5): the new stream
/// samples, `duration_us` and `updated_utc` in one transaction. It does not
/// write `snapshot_json` or the rows of the snapshot. The actor sends it
/// only when the session state did not change since its last full write,
/// so the request has no shift, snippet or calibration event.
fn save_light(writer: &mut Writer, request: &SaveRequest, light: LightWrite) -> Result<(), String> {
    debug_assert!(
        request.shifts.is_empty()
            && request.snippets.is_empty()
            && request.calibration_events.is_empty(),
        "a light write carries only stream samples"
    );
    let Some(id) = request.snapshot.session_id.as_ref() else {
        return Ok(());
    };
    let transaction = writer.connection.transaction().map_err(error)?;
    writer.aim.write(&transaction, request)?;
    writer.streams.write(&transaction, request)?;
    transaction
        .execute(
            &format!(
                "UPDATE session SET duration_us=?2,updated_utc={now} WHERE id=?1",
                now = schema::NOW_UTC
            ),
            params![id, light.duration_us],
        )
        .map_err(error)?;
    writer.commit_started = Some(Instant::now());
    transaction.commit().map_err(error)
}

/// The metric parameters of the stored session `id` (FR-MET-002): the
/// `metrics` and `trace` objects of `settings_json`, or the schema defaults
/// when the column is `NULL` or an object does not parse, with the control
/// time `control_ms`.
pub(super) fn stored_metric_params(
    connection: &Connection,
    id: &str,
    control_ms: u32,
) -> Result<oosst_core::metrics::MetricParams, String> {
    let text: Option<String> = connection
        .query_row(
            "SELECT settings_json FROM session WHERE id=?1",
            [id],
            |row| row.get(0),
        )
        .optional()
        .map_err(error)?
        .flatten();
    let stored: Value = text
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null);
    fn part<T: serde::de::DeserializeOwned + Default>(stored: &Value, key: &str, id: &str) -> T {
        match stored
            .get(key)
            .map(|value| serde_json::from_value(value.clone()))
        {
            Some(Ok(value)) => value,
            Some(Err(problem)) => {
                tracing::warn!(session = id, key, %problem, "stored settings ignored; defaults used");
                T::default()
            }
            None => T::default(),
        }
    }
    let metrics: oosst_core::settings::MetricsSettings = part(&stored, "metrics", id);
    let trace: oosst_core::settings::TraceSettings = part(&stored, "trace", id);
    oosst_core::metrics::MetricParams::from_settings(&metrics, &trace).with_control_ms(control_ms)
}

/// The core centres of each shot of `snapshot`, in shot order (FR-MET-002).
pub(super) fn snapshot_centers(
    snapshot: &Snapshot,
    params: &oosst_core::metrics::MetricParams,
) -> Vec<oosst_core::metrics::ShotCenters> {
    oosst_core::metrics::shot_centers(
        &crate::session_actor::view::center_shots(&snapshot.shots),
        params.ten_a_center,
    )
}

/// Most shots in one traces request (FR-REP-004, FR-PAR-004).
pub const MAX_TRACE_SHOTS: usize = 200;
/// Largest window before or after the shot of a traces request (ms).
pub const MAX_TRACE_WINDOW_MS: i64 = 10_000;

/// The reason a traces query is not valid, or `None`.
pub fn traces_query_error(numbers: &[usize], before_ms: i64, after_ms: i64) -> Option<String> {
    if numbers.is_empty() {
        return Some("No shot requested".into());
    }
    if numbers.len() > MAX_TRACE_SHOTS {
        return Some(format!("At most {MAX_TRACE_SHOTS} shots"));
    }
    if !(0..=MAX_TRACE_WINDOW_MS).contains(&before_ms)
        || !(0..=MAX_TRACE_WINDOW_MS).contains(&after_ms)
    {
        return Some(format!("The window must be 0 to {MAX_TRACE_WINDOW_MS} ms"));
    }
    None
}

impl HistoryStore {
    /// The trace of each shot `numbers` in [t − before_ms, t + after_ms]
    /// (FR-REP-004, FR-PAR-004). `None` for an unknown session; an error
    /// that contains "not found" for an unknown shot.
    pub fn traces(
        &self,
        id: &str,
        numbers: &[usize],
        before_ms: i64,
        after_ms: i64,
    ) -> Result<Option<Value>, String> {
        let connection = self.reader()?;
        let Some(snapshot) = stored::read(&connection, id)? else {
            return Ok(None);
        };
        let samples = aim::SampleReader::new(&connection, id)?;
        let mut traces = Vec::new();
        for number in numbers {
            let shot = snapshot
                .shots
                .iter()
                .find(|shot| shot.number == *number)
                .ok_or_else(|| format!("Shot {number} not found"))?;
            let (from, to) = (shot.t_us - before_ms * 1000, shot.t_us + after_ms * 1000);
            let points: Vec<_> = read_points(&samples, shot)?
                .into_iter()
                .filter(|point| point.t_us >= from && point.t_us <= to)
                .collect();
            traces.push(
                json!({"number": shot.number, "t_us": shot.t_us, "x_mm": shot.x_mm,
                "y_mm": shot.y_mm, "points": points}),
            );
        }
        Ok(Some(json!({ "traces": traces })))
    }
}
