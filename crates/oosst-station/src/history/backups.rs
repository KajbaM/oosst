//! Library backups (FR-SET-009, docs/16 §8). The writer thread writes a
//! consistent copy with `VACUUM INTO` to `backups/` next to the library.
//! Automatic backups are daily and the newest 7 stay; manual and safety
//! backups are never pruned. A restore copies a backup into the live
//! library with the SQLite online backup API after a safety backup.

use super::{error, schema};
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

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
    let dir = folder(library);
    std::fs::create_dir_all(&dir).map_err(error)?;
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
    connection
        .execute("VACUUM INTO ?1", [path.to_string_lossy()])
        .map_err(|e| format!("Could not write the backup: {e}"))?;
    entry(&path).ok_or_else(|| "The backup was not written".to_owned())
}

/// Deletes the automatic backups after the newest `keep`
/// (`storage.backups_keep`, FR-DATA-006).
pub fn prune(library: &Path, keep: usize) -> Result<usize, String> {
    let old: Vec<String> = list(library)
        .into_iter()
        .filter(|item| item["kind"] == "auto")
        .skip(keep)
        .filter_map(|item| item["name"].as_str().map(str::to_owned))
        .collect();
    for name in &old {
        std::fs::remove_file(folder(library).join(name)).map_err(error)?;
    }
    Ok(old.len())
}

/// Copies the backup `name` into the live library after a safety backup.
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
    let source =
        Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(error)?;
    schema::check(&source)?;
    let safety = create(connection, library, "safety", utc)?;
    {
        let backup = rusqlite::backup::Backup::new(&source, connection).map_err(error)?;
        backup
            .run_to_completion(256, Duration::ZERO, None)
            .map_err(|e| format!("Could not restore the backup: {e}"))?;
    }
    let version = schema::check(connection)?;
    schema::migrate(connection, library, version)?;
    Ok(json!({"restored": name, "safety": safety}))
}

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
        assert_eq!(prune(&library, keep).expect("prune"), 2);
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
        assert_eq!(prune(&library, 3).expect("prune"), 2);
        assert_eq!(list(&library).len(), 3);
        // 0 keeps no automatic backup.
        assert_eq!(prune(&library, 0).expect("prune"), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
