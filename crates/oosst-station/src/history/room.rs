//! The room for new data of the library (NFR-REL-014; docs/14 §10).
//!
//! On a full disk each write fails, also the write that ends a session or
//! deletes one. So the station stops the recording while the disk still has
//! room for these writes. SQLite uses the pages of deleted sessions again,
//! so they count as room.

use super::error;
use oosst_core::readiness::{room_low, STOP_ROOM_BYTES};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

/// The time between two checks while the station records.
const PERIOD: Duration = Duration::from_secs(1);

/// The start of the error text when the disk has no room.
pub const FULL: &str = "The disk is almost full";

/// The last measured room. The writer thread measures it, and the session
/// actor reads it.
#[derive(Default)]
pub(super) struct Room {
    library: PathBuf,
    /// Bytes of the pages in the library that hold no data.
    reusable: AtomicU64,
    low: AtomicBool,
    measured: Mutex<Option<Instant>>,
    #[cfg(test)]
    test_free: Mutex<Option<u64>>,
}

impl Room {
    pub(super) fn new(library: PathBuf) -> Self {
        Self {
            library,
            ..Self::default()
        }
    }

    /// Measures after a writer op. A `save` measures at most once per
    /// second; each other op can delete data, so it always measures.
    pub(super) fn after_op(&self, connection: &Connection, save: bool) {
        let now = Instant::now();
        {
            let mut measured = lock(&self.measured);
            if save && measured.is_some_and(|at| now.saturating_duration_since(at) < PERIOD) {
                return;
            }
            *measured = Some(now);
        }
        match reusable_bytes(connection) {
            Ok(bytes) => self.reusable.store(bytes, Ordering::Relaxed),
            Err(problem) => tracing::debug!(%problem, "free pages of the library not read"),
        }
        self.refresh();
    }

    fn free(&self) -> Option<u64> {
        #[cfg(test)]
        if let Some(bytes) = *lock(&self.test_free) {
            return Some(bytes);
        }
        crate::readiness_api::free_bytes(&self.library)
    }

    /// Free bytes of the disk and the reusable bytes of the library. `None`
    /// when the station cannot read the free space.
    pub(super) fn bytes(&self) -> Option<(u64, u64)> {
        let free = self.free()?;
        Some((free, self.reusable.load(Ordering::Relaxed)))
    }

    /// Reads the free space again. The log has one line for the start and
    /// one for the end of the problem. Without a value, the station records.
    pub(super) fn refresh(&self) {
        let was_low = self.low.load(Ordering::Relaxed);
        let low = self
            .bytes()
            .is_some_and(|(free, reusable)| room_low(free.saturating_add(reusable), was_low));
        if self.low.swap(low, Ordering::Relaxed) != low {
            match self.problem() {
                Some(problem) => tracing::error!(%problem, "no room to record"),
                None => tracing::info!("the disk has room to record again"),
            }
        }
    }

    /// The text for the user when the disk has no room to record.
    pub(super) fn problem(&self) -> Option<String> {
        if !self.low.load(Ordering::Relaxed) {
            return None;
        }
        let room = self
            .bytes()
            .map_or(0, |(free, reusable)| free.saturating_add(reusable));
        Some(format!(
            "{FULL}: {} MB free. The station does not record until you delete sessions or other files",
            room / MB
        ))
    }

    pub(super) fn snapshot(&self) -> Value {
        json!({
            "free_bytes": self.bytes().map(|(free, _)| free),
            "reusable_bytes": self.reusable.load(Ordering::Relaxed),
            "low": self.low.load(Ordering::Relaxed),
        })
    }

    #[cfg(test)]
    pub(super) fn set_test_free(&self, bytes: Option<u64>) {
        *lock(&self.test_free) = bytes;
    }
}

const MB: u64 = 1024 * 1024;

fn lock<T>(slot: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    slot.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn pragma(connection: &Connection, name: &str) -> Result<u64, String> {
    connection
        .query_row(&format!("PRAGMA {name}"), [], |row| row.get::<_, i64>(0))
        .map(|value| u64::try_from(value).unwrap_or(0))
        .map_err(error)
}

/// Bytes of the pages in the library that hold no data.
fn reusable_bytes(connection: &Connection) -> Result<u64, String> {
    Ok(pragma(connection, "freelist_count")? * pragma(connection, "page_size")?)
}

/// The disk has no room. `missing` is the space that a delete must give.
#[derive(Debug, PartialEq)]
pub(super) struct NoRoom {
    pub(super) missing: u64,
    text: String,
}

#[cfg(test)]
impl NoRoom {
    pub(super) fn of(missing: u64) -> Self {
        let text = "no room".to_owned();
        Self { missing, text }
    }
}

impl std::fmt::Display for NoRoom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

/// Another error of a check: no delete can correct it.
impl From<String> for NoRoom {
    fn from(text: String) -> Self {
        Self {
            missing: u64::MAX,
            text,
        }
    }
}

/// An error when the disk has no room for a copy of the library. A copy
/// has no free pages. Without this check, the copy fills the disk, and the
/// writes of a session fail until the copy stops.
pub(super) fn check_copy(connection: &Connection, library: &Path) -> Result<(), NoRoom> {
    let Some(free) = crate::readiness_api::free_bytes(library) else {
        return Ok(());
    };
    let used = pragma(connection, "page_count")?
        .saturating_sub(pragma(connection, "freelist_count")?)
        * pragma(connection, "page_size")?;
    copy_fits(used, free)
}

/// SQLite cannot open the library below this free space: it needs room for
/// the WAL file and its index.
const OPEN_ROOM_BYTES: u64 = 8 * MB;

/// True when the disk is too full to open the library.
pub(super) fn cannot_open(library: &Path) -> bool {
    crate::readiness_api::free_bytes(library).is_some_and(|free| free < OPEN_ROOM_BYTES)
}

/// An error while the disk has less than the room for the writes of a
/// session.
pub(super) fn check_open(library: &Path) -> Result<(), NoRoom> {
    match crate::readiness_api::free_bytes(library) {
        Some(free) => copy_fits(0, free),
        None => Ok(()),
    }
}

fn copy_fits(used: u64, free: u64) -> Result<(), NoRoom> {
    let needed = used.saturating_add(STOP_ROOM_BYTES);
    if free >= needed {
        return Ok(());
    }
    Err(NoRoom {
        missing: needed - free,
        text: format!(
            "it needs {} MB, and the disk has {} MB free",
            needed.div_ceil(MB),
            free / MB
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// NFR-REL-014 "Copy of the library": a copy leaves the room for the
    /// writes of a session.
    #[test]
    fn nfr_rel_014_a_copy_keeps_the_room() {
        assert!(copy_fits(10 * MB, 74 * MB).is_ok());
        let no_room = copy_fits(10 * MB, 74 * MB - 1).expect_err("no room");
        assert_eq!(
            (no_room.missing, no_room.to_string().as_str()),
            (1, "it needs 74 MB, and the disk has 73 MB free")
        );
    }

    /// NFR-REL-014 "Deleted sessions give room": free pages of the library
    /// count.
    #[test]
    fn nfr_rel_014_free_pages_count_as_room() {
        let connection = Connection::open_in_memory().expect("library");
        connection
            .execute_batch(
                "CREATE TABLE t(x);
                 INSERT INTO t SELECT randomblob(100000)
                 FROM (WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<400)
                 SELECT i FROM n);",
            )
            .expect("rows");
        let room = Room::new(PathBuf::new());
        room.set_test_free(Some(60 * MB));
        room.after_op(&connection, false);
        let problem = room.problem().expect("low");
        assert!(
            problem.starts_with("The disk is almost full: 60 MB free"),
            "{problem}"
        );
        connection.execute("DELETE FROM t", []).expect("delete");
        // A save in the same second does not measure again.
        room.after_op(&connection, true);
        assert!(room.problem().is_some());
        room.after_op(&connection, false);
        assert_eq!(room.problem(), None);
        assert!(room.snapshot()["reusable_bytes"].as_u64() > Some(38 * MB));
    }
}
