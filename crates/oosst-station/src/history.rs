use crate::{ShotView, Snapshot};
use oosst_core::{
    analysis::{group_analysis, shot_trace_analysis, AnalysisShot},
    trace::TracePoint,
};
use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{mpsc, oneshot};

#[derive(Clone, Deserialize, Serialize)]
pub struct RecordedPoint {
    pub episode_start_us: i64,
    #[serde(flatten)]
    pub point: TracePoint,
}

/// A retroactive zero correction of stored samples (FR-CAL-014): samples
/// at or after `from_us` (all when `None`) move by (dx, dy).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleShift {
    pub from_us: Option<i64>,
    pub dx_mm: f64,
    pub dy_mm: f64,
}

struct WriteRequest {
    /// Set: delete this session and everything stored for it instead of
    /// saving (cancel, committed discard: docs/12 §2).
    delete: Option<String>,
    snapshot: Snapshot,
    points: Vec<RecordedPoint>,
    shifts: Vec<SampleShift>,
    reply: oneshot::Sender<Result<(), String>>,
}

/// Writer-thread counters for diagnostics (A10: failed commits are counted
/// and visible). Updated only by the writer thread and `HistoryWriter::save`.
#[derive(Default)]
pub struct HistoryStats {
    queued: AtomicU64,
    commits: AtomicU64,
    errors: AtomicU64,
    last_commit_unix_ms: AtomicU64,
    last_error: Mutex<Option<String>>,
}

impl HistoryStats {
    fn record(&self, result: &Result<(), String>) {
        self.queued.fetch_sub(1, Ordering::Relaxed);
        match result {
            Ok(()) => {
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

    fn snapshot(&self) -> Value {
        let last_commit = self.last_commit_unix_ms.load(Ordering::Relaxed);
        json!({
            "queued": self.queued.load(Ordering::Relaxed),
            "commits": self.commits.load(Ordering::Relaxed),
            "errors": self.errors.load(Ordering::Relaxed),
            "last_commit_unix_ms": (last_commit > 0).then_some(last_commit),
            "last_error": *self.last_error.lock().unwrap_or_else(std::sync::PoisonError::into_inner),
        })
    }
}

#[derive(Clone)]
pub struct HistoryWriter {
    sender: mpsc::Sender<WriteRequest>,
    stats: Arc<HistoryStats>,
}

impl HistoryWriter {
    #[cfg(test)]
    pub fn reject_shot_writes() -> Self {
        let (sender, mut receiver) = mpsc::channel::<WriteRequest>(128);
        let stats = Arc::new(HistoryStats::default());
        let thread_stats = Arc::clone(&stats);
        std::thread::spawn(move || {
            while let Some(request) = receiver.blocking_recv() {
                let result = if request.delete.is_some() || request.snapshot.shots.is_empty() {
                    Ok(())
                } else {
                    Err("test storage failure".to_owned())
                };
                thread_stats.record(&result);
                let _ = request.reply.send(result);
            }
        });
        Self { sender, stats }
    }
    #[cfg(test)]
    pub async fn save(&self, snapshot: Snapshot, points: Vec<RecordedPoint>) -> Result<(), String> {
        self.save_with_shifts(snapshot, points, Vec::new()).await
    }
    /// Commits the snapshot, applying `shifts` to already stored samples
    /// before the new `points` are inserted (one transaction).
    pub async fn save_with_shifts(
        &self,
        snapshot: Snapshot,
        points: Vec<RecordedPoint>,
        shifts: Vec<SampleShift>,
    ) -> Result<(), String> {
        let (reply, result) = oneshot::channel();
        self.stats.queued.fetch_add(1, Ordering::Relaxed);
        if let Err(error) = self
            .sender
            .send(WriteRequest {
                delete: None,
                snapshot,
                points,
                shifts,
                reply,
            })
            .await
        {
            let error = error.to_string();
            self.stats.record(&Err(error.clone()));
            return Err(error);
        }
        result.await.map_err(|error| error.to_string())?
    }

    /// Permanently deletes a session with its shots and samples.
    pub async fn delete(&self, id: String) -> Result<(), String> {
        let (reply, result) = oneshot::channel();
        self.stats.queued.fetch_add(1, Ordering::Relaxed);
        if let Err(error) = self
            .sender
            .send(WriteRequest {
                delete: Some(id),
                snapshot: Snapshot::default(),
                points: Vec::new(),
                shifts: Vec::new(),
                reply,
            })
            .await
        {
            let error = error.to_string();
            self.stats.record(&Err(error.clone()));
            return Err(error);
        }
        result.await.map_err(|error| error.to_string())?
    }
}

pub struct HistoryStore {
    path: PathBuf,
    stats: Arc<HistoryStats>,
}

pub fn default_path() -> PathBuf {
    if let Some(path) = std::env::var_os("OOSST_HISTORY_PATH") {
        return PathBuf::from(path);
    }
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir);
    data.join("oosst/oosst.db")
}

impl HistoryStore {
    pub fn open(path: PathBuf) -> Result<(Arc<Self>, HistoryWriter), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let mut connection = Connection::open(&path).map_err(|error| error.to_string())?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(|error| error.to_string())?;
        let version: u32 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|error| error.to_string())?;
        let application: u32 = connection
            .pragma_query_value(None, "application_id", |row| row.get(0))
            .map_err(|error| error.to_string())?;
        let tables: u32 = connection.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",[],|row| row.get(0)).map_err(|error| error.to_string())?;
        if version > 1
            || (application != 0 && application != 0x4F4F5354)
            || (application == 0 && tables != 0)
        {
            return Err("Unsupported or unrelated history database; no changes made".to_owned());
        }
        if version == 1 {
            connection
                .prepare("SELECT snapshot_json,target_json,core_version FROM session LIMIT 0")
                .map_err(|_| "Incompatible OOSST history schema; no changes made".to_owned())?;
            connection
                .prepare("SELECT episode_start_us,seq,break_before FROM aim_sample LIMIT 0")
                .map_err(|_| "Incompatible OOSST history schema; no changes made".to_owned())?;
        }
        connection.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;
            BEGIN IMMEDIATE;
            CREATE TABLE IF NOT EXISTS session (
                id TEXT PRIMARY KEY,title TEXT NOT NULL,target_id TEXT NOT NULL,input_mode TEXT NOT NULL,status TEXT NOT NULL,
                started_utc TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
                updated_utc TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
                duration_us INTEGER NOT NULL,snapshot_json TEXT NOT NULL,target_json TEXT NOT NULL,core_version TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS shot (session_id TEXT NOT NULL REFERENCES session(id),number INTEGER NOT NULL,
                t_us INTEGER NOT NULL,episode_start_us INTEGER NOT NULL,snapshot_json TEXT NOT NULL,PRIMARY KEY(session_id,number));
            CREATE TABLE IF NOT EXISTS aim_sample (session_id TEXT NOT NULL REFERENCES session(id),seq INTEGER NOT NULL,
                t_us INTEGER NOT NULL,episode_start_us INTEGER NOT NULL,x_mm REAL NOT NULL,y_mm REAL NOT NULL,
                break_before INTEGER NOT NULL,PRIMARY KEY(session_id,seq));
            CREATE INDEX IF NOT EXISTS aim_episode_time ON aim_sample(session_id,episode_start_us,t_us);
            PRAGMA application_id=1330598740; PRAGMA user_version=1; COMMIT;").map_err(|error| error.to_string())?;
        // A confirmed discard whose undo window was cut short by a crash
        // still deletes the session (docs/12 §2).
        let discarded: Vec<String> = connection
            .prepare("SELECT id FROM session WHERE status='discarded'")
            .map_err(|error| error.to_string())?
            .query_map([], |row| row.get(0))
            .map_err(|error| error.to_string())?
            .collect::<Result<_, _>>()
            .map_err(|error| error.to_string())?;
        for id in discarded {
            delete(&mut connection, &id)?;
        }
        let interrupted: Vec<(String,String)> = connection.prepare("SELECT id,snapshot_json FROM session WHERE status IN ('created','running','paused')")
            .map_err(|error| error.to_string())?.query_map([],|row| Ok((row.get(0)?,row.get(1)?))).map_err(|error| error.to_string())?
            .collect::<Result<_,_>>().map_err(|error| error.to_string())?;
        for (id, text) in interrupted {
            let mut snapshot: Snapshot =
                serde_json::from_str(&text).map_err(|error| error.to_string())?;
            snapshot.status = "recovered".to_owned();
            connection
                .execute(
                    "UPDATE session SET status='recovered',snapshot_json=?1 WHERE id=?2",
                    params![
                        serde_json::to_string(&snapshot).map_err(|error| error.to_string())?,
                        id
                    ],
                )
                .map_err(|error| error.to_string())?;
        }
        let (sender, mut receiver) = mpsc::channel::<WriteRequest>(128);
        let stats = Arc::new(HistoryStats::default());
        let thread_stats = Arc::clone(&stats);
        std::thread::spawn(move || {
            while let Some(request) = receiver.blocking_recv() {
                let result = match request.delete.as_deref() {
                    Some(id) => delete(&mut connection, id),
                    None => save(
                        &mut connection,
                        &request.snapshot,
                        &request.points,
                        &request.shifts,
                    ),
                };
                thread_stats.record(&result);
                let _ = request.reply.send(result);
            }
        });
        Ok((
            Arc::new(Self {
                path,
                stats: Arc::clone(&stats),
            }),
            HistoryWriter { sender, stats },
        ))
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

    fn reader(&self) -> Result<Connection, String> {
        let connection = Connection::open_with_flags(&self.path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|error| error.to_string())?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(|error| error.to_string())?;
        Ok(connection)
    }

    pub fn sessions(&self) -> Result<Value, String> {
        let connection = self.reader()?;
        let mut statement = connection.prepare("SELECT snapshot_json,started_utc,updated_utc FROM session WHERE status!='discarded' ORDER BY started_utc DESC,id DESC LIMIT 500").map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|error| error.to_string())?;
        let mut sessions = Vec::new();
        for row in rows {
            let (text, started, updated) = row.map_err(|error| error.to_string())?;
            let snapshot: Snapshot =
                serde_json::from_str(&text).map_err(|error| error.to_string())?;
            let analysis = group_analysis(&valid_shots(&snapshot));
            sessions.push(json!({"id":snapshot.session_id,"title":snapshot.title,"target_id":snapshot.target_id,
                "input_mode":snapshot.input_mode,"status":snapshot.status,"elapsed_us":snapshot.elapsed_us,
                "started_utc":started,"updated_utc":updated,"analysis":analysis}));
        }
        Ok(json!(sessions))
    }

    pub fn session(&self, id: &str) -> Result<Option<Value>, String> {
        let connection = self.reader()?;
        let mut statement = connection
            .prepare(
                "SELECT snapshot_json,target_json,started_utc,updated_utc FROM session WHERE id=?1",
            )
            .map_err(|error| error.to_string())?;
        let mut rows = statement.query([id]).map_err(|error| error.to_string())?;
        let Some(row) = rows.next().map_err(|error| error.to_string())? else {
            return Ok(None);
        };
        let text: String = row.get(0).map_err(|error| error.to_string())?;
        let snapshot: Snapshot = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let target: Value =
            serde_json::from_str(&row.get::<_, String>(1).map_err(|error| error.to_string())?)
                .map_err(|error| error.to_string())?;
        let started: String = row.get(2).map_err(|error| error.to_string())?;
        let updated: String = row.get(3).map_err(|error| error.to_string())?;
        let analysis = group_analysis(&valid_shots(&snapshot));
        Ok(Some(
            json!({"snapshot":snapshot,"target":target,"analysis":analysis,
                "timing":oosst_core::metrics::timing_analysis(&snapshot.shots.iter().filter(|shot| shot.counts_in_statistics()).map(|shot|shot.t_us).collect::<Vec<_>>()),
                "started_utc":started,"updated_utc":updated}),
        ))
    }

    pub fn session_metrics(&self, id: &str, control_ms: u32) -> Result<Option<Value>, String> {
        let Some(detail) = self.session(id)? else {
            return Ok(None);
        };
        let snapshot: Snapshot = serde_json::from_value(detail["snapshot"].clone())
            .map_err(|error| error.to_string())?;
        let target: oosst_core::Target =
            serde_json::from_value(detail["target"].clone()).map_err(|error| error.to_string())?;
        let center = (
            detail["analysis"]["mpi_x_mm"].as_f64().unwrap_or(0.0),
            detail["analysis"]["mpi_y_mm"].as_f64().unwrap_or(0.0),
        );
        let params = oosst_core::metrics::MetricParams::default().with_control_ms(control_ms)?;
        let connection = self.reader()?;
        let mut rows = Vec::new();
        for (index, shot) in snapshot.shots.iter().enumerate() {
            let points = read_points(&connection, id, shot)?;
            let metrics = oosst_core::metrics::shot_metrics(
                &points,
                &target,
                &analysis_shot(shot),
                shot.t_us,
                index
                    .checked_sub(1)
                    .map(|previous| snapshot.shots[previous].t_us),
                center,
                &params,
            );
            rows.push(json!({"number":shot.number,"metrics":metrics}));
        }
        Ok(Some(
            json!({"control_ms":control_ms,"definitions":oosst_core::metrics::definitions(),"rows":rows}),
        ))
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
        let Some(detail) = self.session(id)? else {
            return Ok(None);
        };
        let snapshot: Snapshot = serde_json::from_value(detail["snapshot"].clone())
            .map_err(|error| error.to_string())?;
        let Some(shot) = snapshot.shots.iter().find(|shot| shot.number == number) else {
            return Ok(None);
        };
        let connection = self.reader()?;
        let points = read_points(&connection, id, shot)?;
        let analysis = shot_trace_analysis(&points, &analysis_shot(shot), shot.t_us);
        let target: oosst_core::Target =
            serde_json::from_value(detail["target"].clone()).map_err(|error| error.to_string())?;
        let center = (
            detail["analysis"]["mpi_x_mm"].as_f64().unwrap_or(0.0),
            detail["analysis"]["mpi_y_mm"].as_f64().unwrap_or(0.0),
        );
        let previous = snapshot
            .shots
            .iter()
            .rev()
            .find(|other| other.number < shot.number)
            .map(|shot| shot.t_us);
        let metrics = oosst_core::metrics::shot_metrics(
            &points,
            &target,
            &analysis_shot(shot),
            shot.t_us,
            previous,
            center,
            &oosst_core::metrics::MetricParams::default().with_control_ms(control_ms)?,
        );
        let timeline = oosst_core::metrics::timeline(&points, &target, shot.t_us);
        let shift = oosst_core::metrics::shift_curve(&points, &target, shot.t_us);
        // `now_us` is the session clock of `t_us` (0 in sessions recorded
        // before it existed, which used the active time as clock).
        let complete = snapshot.status != "running"
            || shot.followthrough_complete
            || snapshot.now_us.max(snapshot.elapsed_us)
                > shot.t_us.saturating_add(oosst_core::trace::post_shot_us());
        Ok(Some(
            json!({"shot":shot,"points":points,"analysis":analysis,"metrics":metrics,"timeline":timeline,"shift":shift,"complete":complete}),
        ))
    }
}

fn read_points(
    connection: &Connection,
    id: &str,
    shot: &ShotView,
) -> Result<Vec<TracePoint>, String> {
    let mut statement = connection
        .prepare(
            "SELECT x_mm,y_mm,t_us,seq,break_before FROM aim_sample
        WHERE session_id=?1 AND episode_start_us=?2 AND t_us<=?3 ORDER BY t_us,seq",
        )
        .map_err(|error| error.to_string())?;
    let points = statement
        .query_map(
            params![
                id,
                shot.episode_start_us,
                shot.t_us.saturating_add(oosst_core::trace::post_shot_us())
            ],
            |row| {
                Ok(TracePoint {
                    x_mm: row.get(0)?,
                    y_mm: row.get(1)?,
                    t_us: row.get(2)?,
                    seq: row.get(3)?,
                    break_before: row.get(4)?,
                })
            },
        )
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    Ok(points)
}

/// Shots that enter statistics (valid status, docs/12 §1).
fn valid_shots(snapshot: &Snapshot) -> Vec<AnalysisShot> {
    snapshot
        .shots
        .iter()
        .filter(|shot| shot.counts_in_statistics())
        .map(analysis_shot)
        .collect()
}

fn analysis_shot(shot: &ShotView) -> AnalysisShot {
    AnalysisShot {
        x_mm: shot.x_mm,
        y_mm: shot.y_mm,
        score_int: shot.score_int,
        score_tenths: shot.score_tenths,
        inner_ten: shot.inner_ten,
    }
}

fn delete(connection: &mut Connection, id: &str) -> Result<(), String> {
    let transaction = connection
        .transaction()
        .map_err(|error| error.to_string())?;
    for table in ["aim_sample", "shot", "session"] {
        let column = if table == "session" {
            "id"
        } else {
            "session_id"
        };
        transaction
            .execute(&format!("DELETE FROM {table} WHERE {column}=?1"), [id])
            .map_err(|error| error.to_string())?;
    }
    transaction.commit().map_err(|error| error.to_string())
}

fn save(
    connection: &mut Connection,
    snapshot: &Snapshot,
    points: &[RecordedPoint],
    shifts: &[SampleShift],
) -> Result<(), String> {
    let Some(id) = snapshot.session_id.as_ref() else {
        return Ok(());
    };
    let target =
        crate::target_data(&snapshot.target_id).ok_or("Unknown target while saving history")?;
    let text = serde_json::to_string(snapshot).map_err(|error| error.to_string())?;
    let transaction = connection
        .transaction()
        .map_err(|error| error.to_string())?;
    transaction.execute("INSERT INTO session(id,title,target_id,input_mode,status,duration_us,snapshot_json,target_json,core_version)
        VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(id) DO UPDATE SET title=excluded.title,
        status=excluded.status,duration_us=excluded.duration_us,snapshot_json=excluded.snapshot_json,
        updated_utc=strftime('%Y-%m-%dT%H:%M:%fZ','now')",params![id,snapshot.title,snapshot.target_id,snapshot.input_mode,
            snapshot.status,snapshot.elapsed_us,text,target,env!("CARGO_PKG_VERSION")]).map_err(|error| error.to_string())?;
    for shift in shifts {
        transaction
            .execute(
                "UPDATE aim_sample SET x_mm=x_mm+?1,y_mm=y_mm+?2 WHERE session_id=?3 AND (?4 IS NULL OR t_us>=?4)",
                params![shift.dx_mm, shift.dy_mm, id, shift.from_us],
            )
            .map_err(|error| error.to_string())?;
    }
    {
        let mut insert = transaction.prepare("INSERT INTO shot(session_id,number,t_us,episode_start_us,snapshot_json) VALUES(?1,?2,?3,?4,?5)
            ON CONFLICT(session_id,number) DO UPDATE SET snapshot_json=excluded.snapshot_json").map_err(|error| error.to_string())?;
        for shot in &snapshot.shots {
            insert
                .execute(params![
                    id,
                    shot.number,
                    shot.t_us,
                    shot.episode_start_us,
                    serde_json::to_string(shot).map_err(|error| error.to_string())?
                ])
                .map_err(|error| error.to_string())?;
        }
        let mut insert = transaction.prepare("INSERT OR IGNORE INTO aim_sample(session_id,seq,t_us,episode_start_us,x_mm,y_mm,break_before)
            VALUES(?1,?2,?3,?4,?5,?6,?7)").map_err(|error| error.to_string())?;
        for sample in points {
            insert
                .execute(params![
                    id,
                    sample.point.seq,
                    sample.point.t_us,
                    sample.episode_start_us,
                    sample.point.x_mm,
                    sample.point.y_mm,
                    sample.point.break_before
                ])
                .map_err(|error| error.to_string())?;
        }
    }
    transaction.commit().map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fr_data_001_history_refuses_unrelated_databases_without_modifying_them() {
        let path =
            std::env::temp_dir().join(format!("oosst-unrelated-{}.db", uuid::Uuid::now_v7()));
        let connection = Connection::open(&path).expect("database");
        connection
            .execute_batch(
                "CREATE TABLE unrelated(value TEXT); INSERT INTO unrelated VALUES('keep');",
            )
            .expect("fixture");
        assert!(
            matches!(HistoryStore::open(path.clone()),Err(error) if error.contains("unrelated"))
        );
        let value: String = connection
            .query_row("SELECT value FROM unrelated", [], |row| row.get(0))
            .expect("preserved");
        assert_eq!(value, "keep");
        let version: u32 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("version");
        assert_eq!(version, 0);
        drop(connection);
        std::fs::remove_file(path).expect("cleanup");
    }
    #[tokio::test]
    async fn fr_data_001_history_survives_reopen_with_shots_traces_and_analysis() {
        let path = std::env::temp_dir().join(format!("oosst-history-{}.db", uuid::Uuid::now_v7()));
        let (store, writer) = HistoryStore::open(path.clone()).expect("database");
        let snapshot = Snapshot {
            session_id: Some("saved-test".into()),
            status: "running".into(),
            title: "Saved test".into(),
            target_id: "issf_10m_air_pistol".into(),
            input_mode: "simulator".into(),
            elapsed_us: 2_000_000,
            // A shot in the first stored format still loads (A12).
            shots: vec![serde_json::from_value::<ShotView>(json!({
                "episode_start_us": 0,
                "t_us": 1_000_000,
                "timing_approx": false,
                "number": 1,
                "x_mm": 1.0,
                "y_mm": 0.0,
                "score_int": 10,
                "score_tenths": 108,
                "inner_ten": true
            }))
            .expect("legacy shot")],
            ..Default::default()
        };
        let points = (0..=200)
            .map(|index| RecordedPoint {
                episode_start_us: 0,
                point: TracePoint {
                    x_mm: index as f64 / 100.0,
                    y_mm: 0.0,
                    t_us: index * 10_000,
                    seq: index as u64 + 1,
                    break_before: index == 0,
                },
            })
            .collect();
        writer
            .save(snapshot.clone(), points)
            .await
            .expect("committed");
        assert_eq!(
            store.sessions().expect("list")[0]["analysis"]["total_tenths"],
            108
        );
        let replay = store.shot("saved-test", 1).expect("shot").expect("exists");
        assert_eq!(replay["points"].as_array().expect("points").len(), 201);
        assert_eq!(replay["analysis"]["pre_shot_coverage_pct"], 100.0);
        assert_eq!(replay["metrics"]["coverage_pct"], 100.0);
        assert_eq!(replay["timeline"].as_array().expect("timeline").len(), 201);
        assert_eq!(replay["shift"].as_array().expect("shift curve").len(), 111);
        let configured = store
            .shot_with_control("saved-test", 1, 500)
            .expect("configured metrics")
            .expect("shot");
        assert_eq!(configured["metrics"]["control_ms"], 500);
        let metrics = store
            .session_metrics("saved-test", 1000)
            .expect("session metrics")
            .expect("session");
        assert_eq!(metrics["rows"].as_array().expect("metric rows").len(), 1);
        assert!(store.shot("saved-test", 2).expect("missing shot").is_none());
        // FR-CAL-014: a retroactive correction moves stored samples in scope.
        writer
            .save_with_shifts(
                snapshot.clone(),
                Vec::new(),
                vec![SampleShift {
                    from_us: Some(1_000_000),
                    dx_mm: 2.0,
                    dy_mm: -1.0,
                }],
            )
            .await
            .expect("shift committed");
        let shifted = store.shot("saved-test", 1).expect("shot").expect("exists");
        assert_eq!(shifted["points"][99]["x_mm"], 0.99);
        assert_eq!(shifted["points"][99]["y_mm"], 0.0);
        assert_eq!(shifted["points"][100]["x_mm"], 3.0);
        assert_eq!(shifted["points"][100]["y_mm"], -1.0);
        drop(writer);
        drop(store);
        let (reopened, writer) = HistoryStore::open(path.clone()).expect("reopen");
        assert_eq!(
            reopened
                .session("saved-test")
                .expect("session")
                .expect("exists")["snapshot"]["status"],
            "recovered"
        );
        assert_eq!(
            reopened
                .shot("saved-test", 1)
                .expect("shot")
                .expect("exists")["points"]
                .as_array()
                .expect("points")
                .len(),
            201
        );
        drop(writer);
        drop(reopened);
        std::fs::remove_file(path).expect("cleanup");
    }
}
