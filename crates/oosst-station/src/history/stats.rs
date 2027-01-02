//! The counters of the writer thread for the diagnostics (A10).

use super::{room, write_cost, Work, LATEST_VERSION, OP_KINDS};
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

/// Writer-thread counters for diagnostics (A10: failed commits are counted
/// and visible). Updated only by the writer thread and `HistoryWriter`.
#[derive(Default)]
pub struct HistoryStats {
    pub(super) queued: AtomicU64,
    pub(super) commits: AtomicU64,
    pub(super) errors: AtomicU64,
    pub(super) recomputed: AtomicU64,
    pub(super) snippets: AtomicU64,
    pub(super) last_commit_unix_ms: AtomicU64,
    pub(super) last_error: Mutex<Option<String>>,
    /// The error of the last save, until a save is good again (NFR-REL-011).
    pub(super) save_problem: Mutex<Option<String>>,
    /// The error of the last backup, until a backup is good again.
    pub(super) backup_problem: Mutex<Option<String>>,
    /// The room on the disk (NFR-REL-014).
    pub(super) room: room::Room,
    /// The duration of each writer op (NFR-REL-002, `history-write-timing`).
    pub(super) write: crate::write_timing::WindowMax,
    /// The byte length of the last `snapshot_json` of a full save.
    pub(super) snapshot_bytes: AtomicU64,
    /// The phases of each save and the WAL checkpoints
    /// (`windows-write-cost`).
    pub(super) cost: write_cost::WriteCost,
    /// The number of changes of stored sessions outside the live session
    /// (FR-HIST-001, `history.changed`).
    pub(super) session_changes: tokio::sync::watch::Sender<u64>,
}

impl HistoryStats {
    /// Records the duration of one writer op (writer thread only).
    pub(super) fn timed(&self, kind: u8, started: Instant) {
        let now = Instant::now();
        self.write
            .record(now, now.saturating_duration_since(started), kind);
    }

    pub(super) fn record<T>(&self, work: Work, result: &Result<T, String>) {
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
    pub(super) fn set_problem(&self, work: Work, error: Option<&String>) {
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
    pub(super) fn problem(&self) -> Option<String> {
        [&self.save_problem, &self.backup_problem]
            .into_iter()
            .find_map(|slot| {
                slot.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone()
            })
            .or_else(|| self.room.problem())
    }

    pub(super) fn snapshot(&self) -> Value {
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
