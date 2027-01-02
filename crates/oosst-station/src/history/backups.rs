//! Library backups (FR-SET-009, docs/16 §8). The writer thread writes a
//! consistent copy with `VACUUM INTO` to `backups/` next to the library.
//! Automatic backups are daily and the newest 7 stay; the other backups
//! stay until the owner deletes them. A restore copies a backup into the
//! live library with the SQLite online backup API after a safety backup.
//!
//! A backup gets its name only when it is complete and on the disk. A
//! restore prepares a checked copy first, so a damaged backup or an error
//! changes nothing in the live library.

use super::{error, paired, room::NoRoom, schema, station};
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, UNIX_EPOCH};

/// The extension of a file that is not complete.
const PART: &str = "part";

/// One backup or restore writes to the backup folder at a time.
static FOLDER_LOCK: Mutex<()> = Mutex::new(());

/// The automatic backups that stay (docs/16 §8).
const PREFIX: &str = "oosst-";
const KINDS: [&str; 3] = ["auto", "manual", "safety"];

/// The name of the copy that an update makes before the first migration,
/// without the schema version. Its kind in the list is `update`.
const MIGRATION: &str = "pre-migration-v";

/// The backup folder of the library at `library`.
pub fn folder(library: &Path) -> PathBuf {
    library
        .parent()
        .map_or_else(|| PathBuf::from("backups"), |parent| parent.join("backups"))
}

/// `20261121T101500Z` from an RFC 3339 UTC time.
fn stamp(utc: &str) -> String {
    let digits: String = utc
        .chars()
        .take(19)
        .filter(|c| c.is_ascii_digit() || *c == 'T')
        .collect();
    format!("{digits}Z")
}

/// `{name, kind, utc, size_bytes}` of a backup file name, or `None`.
fn entry(path: &Path) -> Option<Value> {
    let name = path.file_name()?.to_str()?;
    if let Some(version) = name.strip_prefix(MIGRATION) {
        version.strip_suffix(".db")?.parse::<u32>().ok()?;
        let meta = std::fs::metadata(path).ok()?;
        let written = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        let utc = super::utc_from_unix_ms(written.as_millis());
        let utc = format!("{}Z", &utc[..19]);
        return Some(json!({"name": name, "kind": "update", "utc": utc, "size_bytes": meta.len()}));
    }
    let rest = name.strip_prefix(PREFIX)?.strip_suffix(".db")?;
    let (stamp, kind) = rest.rsplit_once('-')?;
    // `YYYYMMDDTHHMMSSZ`, or a digit in place of `Z` for a later backup of
    // the same second. Another program can write any name in the folder.
    let is_stamp = stamp.len() == 16
        && stamp.bytes().enumerate().all(|(index, byte)| match index {
            8 => byte == b'T',
            15 => byte == b'Z' || byte.is_ascii_digit(),
            _ => byte.is_ascii_digit(),
        });
    if !KINDS.contains(&kind) || !is_stamp {
        return None;
    }
    let utc = format!(
        "{}-{}-{}T{}:{}:{}Z",
        &stamp[0..4],
        &stamp[4..6],
        &stamp[6..8],
        &stamp[9..11],
        &stamp[11..13],
        &stamp[13..15]
    );
    let size = std::fs::metadata(path).ok()?.len();
    Some(json!({"name": name, "kind": kind, "utc": utc, "size_bytes": size}))
}

/// The backups, newest first.
pub fn list(library: &Path) -> Vec<Value> {
    let mut items: Vec<Value> = std::fs::read_dir(folder(library))
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter_map(|item| entry(&item.path()))
                .collect()
        })
        .unwrap_or_default();
    let order = |item: &Value| (item["utc"].to_string(), item["name"].to_string());
    items.sort_by_key(|item| std::cmp::Reverse(order(item)));
    items
}

/// True when an automatic backup has the UTC date `day` (`YYYY-MM-DD`).
pub fn has_automatic_on(library: &Path, day: &str) -> bool {
    list(library).iter().any(|item| {
        item["kind"] == "auto" && item["utc"].as_str().is_some_and(|utc| utc.starts_with(day))
    })
}

/// Writes a backup of kind `kind` at the UTC time `utc`. Returns its entry.
pub fn create(
    connection: &Connection,
    library: &Path,
    kind: &str,
    utc: &str,
) -> Result<Value, String> {
    if !KINDS.contains(&kind) {
        return Err(format!("unknown backup kind {kind}"));
    }
    let _one = FOLDER_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = folder(library);
    std::fs::create_dir_all(&dir).map_err(error)?;
    remove_parts(&dir);
    super::room::check_copy(connection, library)
        .map_err(|problem| format!("Could not write the backup: {problem}"))?;
    let mut path = dir.join(format!("{PREFIX}{}-{kind}.db", stamp(utc)));
    // Two backups in one second: the later one waits for the next name.
    let mut second = 1;
    while path.exists() {
        path = dir.join(format!(
            "{PREFIX}{}{second:02}-{kind}.db",
            &stamp(utc)[..14]
        ));
        second += 1;
    }
    write_copy(connection, &path)
        .map_err(|problem| format!("Could not write the backup: {problem}"))?;
    entry(&path).ok_or_else(|| "The backup was not written".to_owned())
}

/// Writes a complete copy of the library to `path`. The file has its name
/// only when it is complete and on the disk.
fn write_copy(connection: &Connection, path: &Path) -> Result<(), String> {
    let part = path.with_extension(PART);
    let written = connection
        .execute("VACUUM INTO ?1", [part.to_string_lossy()])
        .map_err(error)
        .and_then(|_| {
            // SQLite does not flush the file of `VACUUM INTO`.
            std::fs::OpenOptions::new()
                .write(true)
                .open(&part)
                .and_then(|file| file.sync_all())
                .and_then(|()| std::fs::rename(&part, path))
                .map_err(error)
        });
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written
}

/// Writes the copy of the library before the first migration from the
/// schema version `from` (NFR-INST-004). On a computer without a screen,
/// the user cannot delete a file before the station starts. So the oldest
/// automatic backups make room when the disk is too full; the newest one
/// stays.
pub(super) fn before_migration(
    connection: &Connection,
    library: &Path,
    from: u32,
) -> Result<(), String> {
    let _one = FOLDER_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = folder(library);
    std::fs::create_dir_all(&dir).map_err(error)?;
    remove_parts(&dir);
    make_room(library, 1, Delete::OnlyIfSufficient, || {
        super::room::check_copy(connection, library)
    })
    .map_err(|problem| problem.to_string())
    .and_then(|()| write_copy(connection, &dir.join(format!("{MIGRATION}{from}.db"))))
    .map_err(|problem| {
        format!(
            "The update needs a copy of the library first, and OOSST could not write it: \
                 {problem}. Delete files on this disk, then start OOSST again. No changes made"
        )
    })
}

/// Makes room at the start when the disk is too full to open the library
/// (NFR-REL-014). The newest automatic backup stays.
pub(super) fn make_room_at_start(library: &Path) {
    if !super::room::cannot_open(library) {
        return;
    }
    let _one = FOLDER_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Err(problem) = make_room(library, 1, Delete::AsMuchAsPossible, || {
        super::room::check_open(library)
    }) {
        tracing::error!(%problem, "no room on the disk at the start");
    }
}

/// What [`make_room`] does when all old backups together are too small.
#[derive(Clone, Copy, PartialEq)]
enum Delete {
    /// It deletes nothing: a new copy is not possible, and the user keeps
    /// the old ones.
    OnlyIfSufficient,
    /// It deletes them: each free byte helps the station to start.
    AsMuchAsPossible,
}

/// Deletes the oldest automatic backups until `check` finds room for a new
/// copy, but keeps the newest `keep` of them. Returns the last answer of
/// `check`.
fn make_room(
    library: &Path,
    keep: usize,
    delete: Delete,
    mut check: impl FnMut() -> Result<(), NoRoom>,
) -> Result<(), NoRoom> {
    let mut automatic = list(library);
    automatic.retain(|item| item["kind"] == "auto");
    let mut old = automatic.split_off(keep.min(automatic.len()));
    let gain: u64 = old
        .iter()
        .filter_map(|item| item["size_bytes"].as_u64())
        .sum();
    if delete == Delete::OnlyIfSufficient {
        check().or_else(|problem| match problem.missing <= gain {
            true => Ok(()),
            false => Err(problem),
        })?;
    }
    loop {
        let answer = check();
        let Some(oldest) = old.pop().filter(|_| answer.is_err()) else {
            return answer;
        };
        let name = oldest["name"].as_str().unwrap_or_default();
        std::fs::remove_file(folder(library).join(name)).map_err(error)?;
        tracing::warn!(name, "automatic backup deleted to make room for a new copy");
    }
}

/// Makes room for the automatic backup of the day. It deletes only backups
/// that [`prune`] deletes after the new backup.
pub(super) fn make_room_for_daily(connection: &Connection, library: &Path, keep: usize) {
    let _one = FOLDER_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let keep = keep.saturating_sub(1).max(1);
    // Without room, `create` gives the error.
    let _ = make_room(library, keep, Delete::OnlyIfSufficient, || {
        super::room::check_copy(connection, library)
    });
}

/// Deletes the incomplete files of an earlier backup or restore that a
/// crash or a power loss stopped. The caller holds [`FOLDER_LOCK`].
fn remove_parts(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for path in entries.filter_map(Result::ok).map(|item| item.path()) {
        let ours = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(PREFIX) || name.starts_with(MIGRATION));
        if ours && path.extension().is_some_and(|extension| extension == PART) {
            if let Err(problem) = std::fs::remove_file(&path) {
                tracing::warn!(path = %path.display(), %problem, "incomplete backup not deleted");
            }
        }
    }
}

/// Deletes the automatic backups after the newest `keep`
/// (`storage.backups_keep`, FR-DATA-006). The backup `written` is the
/// newest one, also when the clock of the computer is wrong and its name
/// has an older time than the others.
pub fn prune(library: &Path, keep: usize, written: Option<&str>) -> Result<usize, String> {
    let mut automatic = list(library);
    automatic.retain(|item| item["kind"] == "auto");
    // A stable sort: the others stay in the order "newest first".
    automatic.sort_by_key(|item| written.is_none() || item["name"].as_str() != written);
    let old: Vec<String> = automatic
        .into_iter()
        .skip(keep)
        .filter_map(|item| item["name"].as_str().map(str::to_owned))
        .collect();
    for name in &old {
        std::fs::remove_file(folder(library).join(name)).map_err(error)?;
    }
    Ok(old.len())
}

/// Deletes the backup `name` (FR-SET-009). It waits for the end of a backup
/// or a restore that uses the folder.
pub fn delete(library: &Path, name: &str) -> Result<Value, String> {
    let _one = FOLDER_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let path = folder(library).join(name);
    // `join` can leave the folder, for example with `../` or, on Windows,
    // with `D:`. The name of the found file is then another one.
    let found = entry(&path).filter(|found| found["name"] == name);
    let Some(deleted) = found else {
        return Err(format!("{NOT_FOUND}{name}"));
    };
    std::fs::remove_file(&path).map_err(error)?;
    tracing::info!(name, "backup deleted by the user");
    Ok(json!({ "deleted": deleted }))
}

/// Copies the backup `name` into the live library after a safety backup.
/// The live library changes in one step at the end. The paired clients and
/// the station id do not go back in time: a revoked client stays revoked
/// (FR-NET-006).
pub fn restore(
    connection: &mut Connection,
    library: &Path,
    name: &str,
    utc: &str,
) -> Result<Value, String> {
    let path = folder(library).join(name);
    if entry(&path).is_none_or(|found| found["name"] != name) {
        return Err(format!("{NOT_FOUND}{name}"));
    }
    check(library, name)?;
    let safety = create(connection, library, "safety", utc)?;
    let _one = FOLDER_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let staged = folder(library).join(format!("{PREFIX}restore.{PART}"));
    let result = std::fs::copy(&path, &staged)
        .map_err(error)
        .and_then(|_| prepare(connection, &staged))
        .and_then(|source| {
            let backup = rusqlite::backup::Backup::new(&source, connection).map_err(error)?;
            backup
                .run_to_completion(256, Duration::ZERO, None)
                .map_err(error)
        });
    let _ = std::fs::remove_file(&staged);
    result.map_err(|problem| format!("Could not restore the backup: {problem}"))?;
    Ok(json!({"restored": name, "safety": safety}))
}

/// Brings the copy `staged` of a backup to the state that the live library
/// gets: the latest schema, the sessions as after a start of the station,
/// and the paired clients and the station id of the live library.
fn prepare(live: &Connection, staged: &Path) -> Result<Connection, String> {
    let mut source = Connection::open(staged).map_err(error)?;
    source
        .execute_batch("PRAGMA foreign_keys=ON;")
        .map_err(error)?;
    let version = schema::check(&source)?;
    schema::migrate_copy(&mut source, version)?;
    super::settle(&mut source)?;
    paired::replace_all(&mut source, &paired::all(live)?)?;
    station::copy(live, &source)?;
    Ok(source)
}

/// An error for the backup `name` with damaged content or with an unknown
/// schema.
pub(super) fn check(library: &Path, name: &str) -> Result<(), String> {
    let path = folder(library).join(name);
    let source =
        Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(error)?;
    check_content(&source, name)?;
    schema::check(&source).map(|_| ())
}

/// An error for a backup with damaged content.
fn check_content(source: &Connection, name: &str) -> Result<(), String> {
    let answer: Result<String, _> = source.query_row("PRAGMA quick_check(1)", [], |row| row.get(0));
    match answer {
        Ok(text) if text == "ok" => Ok(()),
        Ok(text) => Err(format!("{DAMAGED}{name}: {text}. No changes made")),
        Err(problem) => Err(format!("{DAMAGED}{name}: {problem}. No changes made")),
    }
}

/// The prefix of a damaged backup; the handler answers 409.
pub const DAMAGED: &str = "Damaged backup ";

/// The prefix of an unknown backup name; the handler answers 404.
pub const NOT_FOUND: &str = "No backup named ";

/// Deletes every stored session after a safety backup. Returns the count.
/// All sessions go away in one write: a write for each session needed 34 s
/// for 50 sessions on a slow disk, and a power loss left a part of them.
pub fn delete_sessions(
    connection: &mut Connection,
    library: &Path,
    utc: &str,
) -> Result<Value, String> {
    let safety = create(connection, library, "safety", utc)?;
    let transaction = connection.transaction().map_err(error)?;
    // `aim_sample` (version 1) has no cascade; the docs/16 rows cascade.
    transaction
        .execute("DELETE FROM aim_sample", [])
        .map_err(error)?;
    let deleted = transaction
        .execute("DELETE FROM session", [])
        .map_err(error)?;
    transaction.commit().map_err(error)?;
    Ok(json!({"deleted": deleted, "safety": safety}))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Delete all sessions" removes the sessions in one write, so a failure
    /// in the middle leaves all of them.
    #[test]
    fn fr_set_009_all_sessions_go_away_in_one_write() {
        let folder = std::env::temp_dir().join(format!("oosst-delete-{}", uuid::Uuid::now_v7()));
        let library = folder.join("oosst.db");
        drop(crate::history::HistoryStore::open(library.clone()).expect("library"));
        let mut connection = Connection::open(&library).expect("library");
        for id in ["1", "2", "3"] {
            connection
                .execute(
                    "INSERT INTO session(id,title,target_id,input_mode,status,duration_us,
                        snapshot_json,target_json,core_version)
                    VALUES(?1,'','','camera','ended',0,'{}','{}','')",
                    [id],
                )
                .expect("session");
        }
        connection
            .execute_batch(
                "PRAGMA foreign_keys=ON;
                CREATE TRIGGER stop BEFORE DELETE ON session WHEN OLD.id='3'
                BEGIN SELECT RAISE(ABORT,'stop'); END;",
            )
            .expect("trigger");
        let count = |connection: &Connection| -> i64 {
            connection
                .query_row("SELECT count(*) FROM session", [], |row| row.get(0))
                .expect("count")
        };
        let utc = "2027-01-02T10:00:00Z";
        let failed = delete_sessions(&mut connection, &library, utc);
        assert!(failed.is_err_and(|problem| problem.contains("stop")));
        assert_eq!(count(&connection), 3, "nothing is deleted");
        connection
            .execute_batch("DROP TRIGGER stop;")
            .expect("trigger");
        let done = delete_sessions(&mut connection, &library, utc).expect("deletion");
        assert_eq!(done["deleted"], 3);
        assert_eq!(count(&connection), 0);
        drop(connection);
        std::fs::remove_dir_all(folder).expect("remove the folder");
    }

    /// FR-DATA-006 "Incomplete backup", NFR-REL-006: a backup that fails
    /// leaves no file, and the next backup deletes the file of a backup
    /// that a power loss stopped.
    #[test]
    fn fr_data_006_a_backup_has_its_name_only_when_it_is_complete() {
        let dir = std::env::temp_dir().join(format!("oosst-backup-part-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(dir.join("backups")).expect("folder");
        let library = dir.join("oosst.db");
        let part = dir.join("backups").join("oosst-20261121T101500Z-auto.part");
        std::fs::write(&part, b"stopped by a power loss").expect("part");
        assert!(!has_automatic_on(&library, "2026-11-21"));

        // A library with a damaged page: the copy stops with an error.
        let path = dir.join("damaged.db");
        let connection = Connection::open(&path).expect("library");
        connection
            .execute_batch(
                "CREATE TABLE t(x); INSERT INTO t SELECT randomblob(3000)
                 FROM (WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<40)
                 SELECT i FROM n);",
            )
            .expect("rows");
        drop(connection);
        let mut bytes = std::fs::read(&path).expect("bytes");
        let last = bytes.len() - 4096;
        bytes[last..].fill(0xFF);
        std::fs::write(&path, bytes).expect("damage");
        let connection = Connection::open(&path).expect("library");
        let utc = "2026-11-21T10:15:00Z";
        create(&connection, &library, "auto", utc).expect_err("damaged");
        assert!(!has_automatic_on(&library, "2026-11-21"));
        let left = std::fs::read_dir(dir.join("backups")).expect("folder");
        assert_eq!(left.count(), 0);

        // The next check of the day then writes the backup.
        let good = Connection::open_in_memory().expect("library");
        good.execute_batch("CREATE TABLE t(x);").expect("table");
        create(&good, &library, "auto", utc).expect("backup");
        assert!(has_automatic_on(&library, "2026-11-21"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// FR-SET-009 "Delete a backup": only a file with the name of a backup
    /// goes away.
    #[test]
    fn fr_set_009_delete_removes_one_backup_only() {
        let dir = std::env::temp_dir().join(format!("oosst-backup-del-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(dir.join("backups")).expect("folder");
        let library = dir.join("oosst.db");
        let file = |name: &str| dir.join("backups").join(name);
        let (safety, auto) = (
            "oosst-20261121T101500Z-safety.db",
            "oosst-20261121T101500Z-auto.db",
        );
        for name in [safety, auto, "pre-migration-v.db"] {
            std::fs::write(file(name), b"x").expect("file");
        }
        std::fs::write(&library, b"x").expect("library");
        let answer = delete(&library, safety).expect("deleted");
        assert_eq!(answer["deleted"]["name"], safety);
        assert!(!file(safety).exists() && file(auto).exists());
        for name in [safety, "pre-migration-v.db", "../oosst.db", ""] {
            let refused = delete(&library, name).expect_err(name);
            assert!(refused.starts_with(NOT_FOUND), "{refused}");
        }
        assert!(library.exists() && file("pre-migration-v.db").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fr_set_009_nfr_inst_003_backup_names_round_trip() {
        assert_eq!(stamp("2026-11-21T10:15:00.123Z"), "20261121T101500Z");
        let dir = std::env::temp_dir().join(format!("oosst-backup-names-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(dir.join("backups")).expect("folder");
        let file = dir.join("backups").join("oosst-20261121T101500Z-auto.db");
        std::fs::write(&file, b"x").expect("file");
        std::fs::write(dir.join("backups").join("pre-migration-v3.db"), b"x").expect("other");
        // A file of another program with a similar name is not a backup.
        // The first name has a character of 2 bytes in the year.
        for other in [
            "oosst-202é1121T10150Z-auto.db",
            "oosst-my-library-copy1-auto.db",
        ] {
            std::fs::write(dir.join("backups").join(other), b"x").expect("other");
        }
        let mut items = list(&dir.join("oosst.db"));
        assert_eq!(items.len(), 2);
        // The copy of an update has the time of its file.
        items.sort_by_key(|item| item["name"].to_string());
        assert_eq!(items[0]["utc"], "2026-11-21T10:15:00Z");
        assert_eq!(items[0]["kind"], "auto");
        assert_eq!(items[1]["kind"], "update");
        assert_eq!(items[1]["name"], "pre-migration-v3.db");
        assert!(has_automatic_on(&dir.join("oosst.db"), "2026-11-21"));
        assert!(!has_automatic_on(&dir.join("oosst.db"), "2026-11-22"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fr_set_009_fr_data_006_nfr_inst_003_nfr_rel_006_prune_keeps_seven_automatic_and_every_manual(
    ) {
        let dir = std::env::temp_dir().join(format!("oosst-backup-prune-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(dir.join("backups")).expect("folder");
        for day in 1..=9 {
            std::fs::write(
                dir.join("backups")
                    .join(format!("oosst-202611{day:02}T000000Z-auto.db")),
                b"x",
            )
            .expect("auto");
        }
        std::fs::write(
            dir.join("backups").join("oosst-20261101T000000Z-manual.db"),
            b"x",
        )
        .expect("manual");
        let library = dir.join("oosst.db");
        // The schema default of `storage.backups_keep` is 7.
        let keep = oosst_core::settings::Settings::default()
            .storage
            .backups_keep as usize;
        assert_eq!(keep, 7);
        assert_eq!(prune(&library, keep, None).expect("prune"), 2);
        let items = list(&library);
        assert_eq!(
            items.iter().filter(|item| item["kind"] == "auto").count(),
            keep
        );
        assert!(items.iter().any(|item| item["kind"] == "manual"));
        assert!(!items
            .iter()
            .any(|item| item["name"] == "oosst-20261101T000000Z-auto.db"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// NFR-INST-004 "Update without room", FR-DATA-006 "Daily backup
    /// without room": the oldest automatic backups go first, the newest
    /// ones and the manual ones stay.
    #[test]
    fn nfr_inst_004_fr_data_006_old_automatic_backups_make_room() {
        let dir = std::env::temp_dir().join(format!("oosst-backup-room-{}", uuid::Uuid::now_v7()));
        let folder = dir.join("backups");
        std::fs::create_dir_all(&folder).expect("folder");
        for day in 1..=4 {
            let name = format!("oosst-202611{day:02}T000000Z-auto.db");
            std::fs::write(folder.join(name), b"x").expect("auto");
        }
        std::fs::write(folder.join("oosst-20261101T000000Z-manual.db"), b"x").expect("manual");
        let library = dir.join("oosst.db");
        let count = || list(&library).len();
        let room_for = |files: usize| {
            let library = library.clone();
            // Each file has one byte.
            move || match list(&library).len().saturating_sub(files) {
                0 => Ok(()),
                missing => Err(NoRoom::of(missing as u64)),
            }
        };
        let only = Delete::OnlyIfSufficient;
        make_room(&library, 1, only, room_for(5)).expect("room");
        assert_eq!(count(), 5, "nothing deleted");
        make_room(&library, 1, only, room_for(4)).expect("room");
        assert_eq!(count(), 4);
        assert!(!folder.join("oosst-20261101T000000Z-auto.db").exists());
        // The two old backups are not sufficient, so they stay.
        make_room(&library, 1, only, room_for(1)).expect_err("no room");
        assert_eq!(count(), 4, "nothing deleted without a gain");
        let all = Delete::AsMuchAsPossible;
        make_room(&library, 1, all, room_for(1)).expect_err("no room");
        let mut names: Vec<String> = list(&library)
            .iter()
            .map(|item| item["name"].as_str().unwrap_or_default().to_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "oosst-20261101T000000Z-manual.db",
                "oosst-20261104T000000Z-auto.db"
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fr_data_006_prune_follows_storage_backups_keep() {
        let dir = std::env::temp_dir().join(format!("oosst-backup-keep-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(dir.join("backups")).expect("folder");
        for day in 1..=5 {
            std::fs::write(
                dir.join("backups")
                    .join(format!("oosst-202611{day:02}T000000Z-auto.db")),
                b"x",
            )
            .expect("auto");
        }
        let library = dir.join("oosst.db");
        assert_eq!(prune(&library, 3, None).expect("prune"), 2);
        assert_eq!(list(&library).len(), 3);
        // The new backup stays when the clock of the computer is wrong.
        let written = "oosst-20090101T000000Z-auto.db";
        std::fs::write(dir.join("backups").join(written), b"x").expect("auto");
        assert_eq!(prune(&library, 3, Some(written)).expect("prune"), 1);
        let names: Vec<_> = list(&library)
            .iter()
            .map(|item| item["name"].clone())
            .collect();
        assert_eq!(
            names,
            [
                "oosst-20261105T000000Z-auto.db",
                "oosst-20261104T000000Z-auto.db",
                written
            ]
        );
        // 0 keeps no automatic backup.
        assert_eq!(prune(&library, 0, None).expect("prune"), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
