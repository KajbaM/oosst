//! The cost of the History writes by phase: the statements, the commit and
//! the WAL checkpoint (NFR-REL-002, change `windows-write-cost`). These
//! values are diagnostics only. They change no behaviour.

use crate::write_timing::WindowMax;
use rusqlite::{hooks::Wal, wal::CheckpointMode, Connection};
use serde_json::{json, Value};
use std::{
    ffi::c_int,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

/// The WAL size in pages that starts a checkpoint: the default of the
/// automatic checkpoint of SQLite (design D2).
const CHECKPOINT_PAGES: c_int = 1000;

/// The op kinds of a save in `OP_KINDS` of `history/mod.rs`: `save` and
/// `save_light`. Only saves record phases (design D1).
const SAVE_KINDS: [u8; 2] = [0, 1];

/// The checkpoint values of the WAL hook. The hook runs in the commit, on
/// the History writer thread. A read only loads the atomics (A6).
#[derive(Default)]
pub(super) struct WalStats {
    count: AtomicU64,
    failed: AtomicU64,
    /// The WAL pages before the last checkpoint, plus 1 (0: no checkpoint).
    last_wal_pages: AtomicU64,
    /// The pages that the last checkpoint wrote to the library file, plus 1.
    last_checkpointed_pages: AtomicU64,
    /// The WAL pages after the last commit, plus 1.
    wal_pages: AtomicU64,
    /// The checkpoint time in µs of the op that runs now.
    pending_us: AtomicU64,
}

impl WalStats {
    fn checkpoint(&self, wal: &mut Wal, pages: c_int) {
        self.wal_pages.store(plus_one(pages), Ordering::Relaxed);
        if pages < CHECKPOINT_PAGES {
            return;
        }
        let started = Instant::now();
        let result = wal.checkpoint_v2(CheckpointMode::PASSIVE);
        let us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.pending_us.fetch_add(us, Ordering::Relaxed);
        self.count.fetch_add(1, Ordering::Relaxed);
        match result {
            Ok((log, checkpointed)) => {
                self.last_wal_pages.store(plus_one(log), Ordering::Relaxed);
                self.last_checkpointed_pages
                    .store(plus_one(checkpointed), Ordering::Relaxed);
            }
            // As the automatic checkpoint, a failed checkpoint does not
            // fail the commit. It is counted and logged (A10).
            Err(error) => {
                self.failed.fetch_add(1, Ordering::Relaxed);
                tracing::warn!(%error, pages, "WAL checkpoint failed");
            }
        }
    }
}

fn plus_one(pages: c_int) -> u64 {
    u64::try_from(pages).unwrap_or(0) + 1
}

fn value(stored: &AtomicU64) -> Option<u64> {
    stored.load(Ordering::Relaxed).checked_sub(1)
}

/// The three phases of each save (design D1) and the checkpoint values.
#[derive(Default)]
pub(super) struct WriteCost {
    statements: WindowMax,
    commit: WindowMax,
    checkpoint: WindowMax,
    wal: Arc<WalStats>,
}

impl WriteCost {
    /// Replaces the automatic checkpoint of `connection` with a WAL hook
    /// that does the same thing and times it (design D2).
    pub(super) fn install(&self, connection: &mut Connection) -> Result<(), String> {
        let wal = Arc::clone(&self.wal);
        connection
            .wal_hook(Some(move |handle: &mut Wal, pages: c_int| {
                wal.checkpoint(handle, pages);
                Ok(())
            }))
            .map_err(|error| error.to_string())
    }

    /// Call before each writer op (writer thread only).
    pub(super) fn begin(&self) {
        self.wal.pending_us.store(0, Ordering::Relaxed);
    }

    /// Records the phases of a save of the kind `kind` that started at
    /// `started`, started its commit at `commit_started` and ended at
    /// `ended` (writer thread only). Other ops and saves without a commit
    /// record nothing.
    pub(super) fn record(
        &self,
        kind: u8,
        started: Instant,
        commit_started: Option<Instant>,
        ended: Instant,
    ) {
        let Some(commit_started) = commit_started.filter(|_| SAVE_KINDS.contains(&kind)) else {
            return;
        };
        let checkpoint = Duration::from_micros(self.wal.pending_us.load(Ordering::Relaxed));
        let commit = ended
            .saturating_duration_since(commit_started)
            .saturating_sub(checkpoint);
        self.statements.record(
            ended,
            commit_started.saturating_duration_since(started),
            kind,
        );
        self.commit.record(ended, commit, kind);
        self.checkpoint.record(ended, checkpoint, kind);
    }

    /// `write_phases_us` and `checkpoints` of the History diagnostics.
    pub(super) fn snapshot(&self, now: Instant, kinds: &[&'static str]) -> Value {
        let wal = &self.wal;
        json!({
            "write_phases_us": {
                "statements": self.statements.report(now, kinds),
                "commit": self.commit.report(now, kinds),
                "checkpoint": self.checkpoint.report(now, kinds),
            },
            "checkpoints": {
                "count": wal.count.load(Ordering::Relaxed),
                "failed": wal.failed.load(Ordering::Relaxed),
                "last_wal_pages": value(&wal.last_wal_pages),
                "last_checkpointed_pages": value(&wal.last_checkpointed_pages),
                "wal_pages": value(&wal.wal_pages),
            },
        })
    }
}

/// The `synchronous` mode of `OOSST_TEST_HISTORY_SYNCHRONOUS` (design D3):
/// `FULL` or `NORMAL`, else an error. No value keeps `FULL`.
#[cfg(test)]
fn test_synchronous(value: Option<&str>) -> Result<Option<&'static str>, String> {
    match value {
        None => Ok(None),
        Some("FULL") => Ok(Some("FULL")),
        Some("NORMAL") => Ok(Some("NORMAL")),
        Some(other) => Err(format!(
            "OOSST_TEST_HISTORY_SYNCHRONOUS={other}: use FULL or NORMAL"
        )),
    }
}

/// Test builds only: sets `synchronous` of the writer connection from
/// `OOSST_TEST_HISTORY_SYNCHRONOUS`, for the actor load test (design D3).
/// The station always uses `FULL` (NFR-REL-001).
#[cfg(test)]
pub(super) fn apply_test_synchronous(connection: &Connection) -> Result<(), String> {
    let variable = std::env::var("OOSST_TEST_HISTORY_SYNCHRONOUS").ok();
    set_synchronous(connection, test_synchronous(variable.as_deref())?)
}

#[cfg(test)]
fn set_synchronous(connection: &Connection, mode: Option<&str>) -> Result<(), String> {
    match mode {
        Some(mode) => connection
            .execute_batch(&format!("PRAGMA synchronous={mode};"))
            .map_err(|error| error.to_string()),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::session_actor::view::Snapshot;

    fn temp_path(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("oosst-{name}-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&folder).expect("temp folder");
        folder.join("oosst.db")
    }

    /// A session snapshot with about 1 MB of notes.
    fn large_snapshot(id: &str) -> Snapshot {
        Snapshot {
            session_id: Some(id.into()),
            status: "running".into(),
            title: format!("Test {id}"),
            target_id: "issf_10m_air_pistol".into(),
            input_mode: "simulator".into(),
            elapsed_us: 2_000_000,
            notes: "x".repeat(1_000_000),
            ..Default::default()
        }
    }

    /// The WAL hook does what the automatic checkpoint of SQLite does: a
    /// passive checkpoint when the WAL has 1000 pages or more (design D2).
    /// Without readers, the checkpoint writes all pages, and the WAL
    /// restarts from the beginning.
    #[tokio::test]
    async fn nfr_rel_002_wal_hook_checkpoints_at_1000_pages() {
        let path = temp_path("wal-hook");
        let (store, writer) = HistoryStore::open(path.clone()).expect("database");
        // Other notes in each save: SQLite does not write an overflow page
        // again when its content does not change.
        for letter in b'a'..b'h' {
            let mut snapshot = large_snapshot("wal-hook");
            snapshot.notes = char::from(letter).to_string().repeat(1_000_000);
            writer.save(snapshot, Vec::new()).await.expect("save");
        }
        let history = store.diagnostics();
        let checkpoints = &history["checkpoints"];
        assert!(
            checkpoints["count"].as_u64().unwrap_or(0) >= 1,
            "{checkpoints}"
        );
        let wal_pages = checkpoints["last_wal_pages"].as_u64().expect("WAL pages");
        assert!(wal_pages >= 1000, "{checkpoints}");
        assert_eq!(
            checkpoints["last_checkpointed_pages"].as_u64(),
            Some(wal_pages),
            "{checkpoints}"
        );
        assert_eq!(checkpoints["failed"].as_u64(), Some(0), "{checkpoints}");
        // The next commit writes from the start of the WAL again.
        let mut snapshot = large_snapshot("wal-hook");
        snapshot.notes = "small".into();
        writer.save(snapshot, Vec::new()).await.expect("save");
        let after = store.diagnostics()["checkpoints"]["wal_pages"]
            .as_u64()
            .expect("WAL pages after the commit");
        assert!(after < 1000, "{}", store.diagnostics()["checkpoints"]);
        drop((writer, store));
        let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
    }

    /// `OOSST_TEST_HISTORY_SYNCHRONOUS` accepts `FULL` and `NORMAL` only,
    /// and `NORMAL` sets `synchronous` to 1 (design D3).
    #[test]
    fn nfr_rel_002_test_synchronous_sets_full_or_normal_only() {
        assert_eq!(super::test_synchronous(None), Ok(None));
        assert_eq!(super::test_synchronous(Some("NORMAL")), Ok(Some("NORMAL")));
        assert!(super::test_synchronous(Some("OFF")).is_err());
        let connection = Connection::open_in_memory().expect("memory");
        super::set_synchronous(&connection, Some("NORMAL")).expect("set");
        let mode: i64 = connection
            .query_row("PRAGMA synchronous", [], |row| row.get(0))
            .expect("read");
        assert_eq!(mode, 1);
    }

    /// The pragma of the automatic checkpoint replaces the WAL hook, so no code of the
    /// History sets it (design D2, NFR-REL-001).
    #[test]
    fn nfr_rel_001_no_code_sets_the_autocheckpoint_pragma() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/history");
        let pragma = ["wal_", "autocheckpoint"].concat();
        for entry in std::fs::read_dir(&folder).expect("history folder") {
            let path = entry.expect("entry").path();
            if path.extension().is_some_and(|extension| extension == "rs") {
                let text = std::fs::read_to_string(&path).expect("source");
                assert!(!text.contains(&pragma), "{} sets {pragma}", path.display());
            }
        }
    }
}
