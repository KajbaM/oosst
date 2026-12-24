//! Library backups (FR-SET-009, docs/16 §8). The writer thread writes a
//! consistent copy with `VACUUM INTO` to `backups/` next to the library.
//! Automatic backups are daily and the newest 7 stay; manual and safety
//! backups stay until the owner deletes them. A restore copies a backup into the live
//! library with the SQLite online backup API after a safety backup.
//!
//! A backup gets its name only when it is complete and on the disk. A
//! restore prepares a checked copy first, so a damaged backup or an error
//! changes nothing in the live library.

use super::{error, paired, schema, station};
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// The extension of a file that is not complete.
const PART: &str = "part";

/// One backup or restore writes to the backup folder at a time.
static FOLDER_LOCK: Mutex<()> = Mutex::new(());

/// The automatic backups that stay (docs/16 §8).
const PREFIX: &str = "oosst-";
const KINDS: [&str; 3] = ["auto", "manual", "safety"];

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
    let rest = name.strip_prefix(PREFIX)?.strip_suffix(".db")?;
    let (stamp, kind) = rest.rsplit_once('-')?;
    if !KINDS.contains(&kind) || stamp.len() != 16 {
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
    items.sort_by(|a, b| b["name"].as_str().cmp(&a["name"].as_str()));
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
                .and_then(|()| std::fs::rename(&part, &path))
                .map_err(error)
        });
    if let Err(problem) = written {
        let _ = std::fs::remove_file(&part);
        return Err(format!("Could not write the backup: {problem}"));
    }
    entry(&path).ok_or_else(|| "The backup was not written".to_owned())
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
            .is_some_and(|name| name.starts_with(PREFIX));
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
    let found = entry(&path).filter(|_| !name.contains(['/', '\\']));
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
    if name.contains(['/', '\\']) || entry(&path).is_none() {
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
        .and_then(|_| prepare(connection, &staged, library))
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
fn prepare(live: &Connection, staged: &Path, library: &Path) -> Result<Connection, String> {
    let mut source = Connection::open(staged).map_err(error)?;
    source
        .execute_batch("PRAGMA foreign_keys=ON;")
        .map_err(error)?;
    let version = schema::check(&source)?;
    schema::migrate(&mut source, library, version)?;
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
pub fn delete_sessions(
    connection: &mut Connection,
    library: &Path,
    utc: &str,
) -> Result<Value, String> {
    let safety = create(connection, library, "safety", utc)?;
    let ids: Vec<String> = connection
        .prepare("SELECT id FROM session")
        .map_err(error)?
        .query_map([], |row| row.get(0))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    for id in &ids {
        super::delete(connection, id)?;
    }
    Ok(json!({"deleted": ids.len(), "safety": safety}))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        for name in [safety, auto, "pre-migration-v3.db"] {
            std::fs::write(file(name), b"x").expect("file");
        }
        std::fs::write(&library, b"x").expect("library");
        let answer = delete(&library, safety).expect("deleted");
        assert_eq!(answer["deleted"]["name"], safety);
        assert!(!file(safety).exists() && file(auto).exists());
        for name in [safety, "pre-migration-v3.db", "../oosst.db", ""] {
            let refused = delete(&library, name).expect_err(name);
            assert!(refused.starts_with(NOT_FOUND), "{refused}");
        }
        assert!(library.exists() && file("pre-migration-v3.db").exists());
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
        let items = list(&dir.join("oosst.db"));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["utc"], "2026-11-21T10:15:00Z");
        assert_eq!(items[0]["kind"], "auto");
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
