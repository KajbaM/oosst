//! A library that the station cannot open (NFR-REL-010, docs/16 §8).
//!
//! The station does not start with such a library and does not change it.
//! [`start_error`] tells the user what is wrong and what to do.
//! `oosst-station restore-library` and the page of a failed start
//! (`start_error_page.rs`) use [`restore_damaged`]. It moves the damaged
//! library away and puts the newest good backup in its place. It runs only
//! when the user asks for it, because the newer sessions are not in the
//! backup.

use super::{backups, paired, schema, station};
use rusqlite::{config::DbConfig, Connection, ErrorCode, OpenFlags};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The result of [`restore_damaged`].
#[derive(Debug, PartialEq, Eq)]
pub struct Restored {
    /// The file name of the backup.
    pub backup: String,
    /// The UTC time of the backup.
    pub utc: String,
    /// Where the damaged library is now.
    pub kept: PathBuf,
    /// True when the paired devices of the damaged library stay paired.
    pub paired: bool,
}

/// Why the library file lost its content, or `None`. A power cut can leave
/// such a file. SQLite takes a file without content as a new database, so
/// the station would start with an empty library and no message.
///
/// SQLite deletes the WAL file of a file with 0 bytes when it opens it. The
/// WAL file can hold the only copy of the newest sessions, so do not open
/// such a library. A shorter file than one page with a WAL file is not a
/// loss: SQLite reads the content from the WAL file.
pub(super) fn lost_content(library: &Path) -> Option<&'static str> {
    let [file, wal, _] = files(library);
    let size = |path: &Path| std::fs::metadata(path).map(|data| data.len());
    let content = size(&file).ok()?;
    match size(&wal).unwrap_or(0) {
        0 if content < SMALLEST_PAGE && newest_good(library).is_some() => {
            Some("the file is empty, but there is a backup")
        }
        1.. if content == 0 => Some("the file is empty, but its WAL file has content"),
        _ => None,
    }
}

/// The smallest page of a SQLite file, bytes.
const SMALLEST_PAGE: u64 = 512;

/// Why the library is damaged, or `None` for a good library. An error
/// means that the check itself was not possible. The library does not
/// change.
fn damage(library: &Path) -> Result<Option<String>, String> {
    if let Some(reason) = lost_content(library) {
        return Ok(Some(reason.to_owned()));
    }
    let connection = open_unchanged(library)?;
    let answer: rusqlite::Result<String> =
        connection.query_row("PRAGMA quick_check(1)", [], |row| row.get(0));
    match answer {
        Ok(text) if text == "ok" => Ok(None),
        Ok(text) => Ok(Some(text)),
        Err(problem)
            if matches!(
                problem.sqlite_error_code(),
                Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
            ) =>
        {
            Ok(Some(problem.to_string()))
        }
        Err(problem) => Err(problem.to_string()),
    }
}

/// Opens an existing library. The close does not write the WAL file into
/// the library, so a damaged library stays as it is.
fn open_unchanged(library: &Path) -> Result<Connection, String> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(library, flags).map_err(super::error)?;
    connection
        .set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .map_err(super::error)?;
    connection
        .busy_timeout(Duration::from_secs(1))
        .map_err(super::error)?;
    Ok(connection)
}

/// True when another program, for example the station, has the library
/// open. A library with a damaged header answers false, because the
/// station cannot have it open.
fn in_use(library: &Path) -> Result<bool, String> {
    let connection = open_unchanged(library)?;
    let answer = connection
        .execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN IMMEDIATE; ROLLBACK;")
        .err()
        .and_then(|problem| problem.sqlite_error_code());
    Ok(matches!(
        answer,
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
    ))
}

/// The newest backup with good content: `(name, utc)`.
fn newest_good(library: &Path) -> Option<(String, String)> {
    backups::list(library).into_iter().find_map(|item| {
        let (name, utc) = (item["name"].as_str()?, item["utc"].as_str()?);
        match backups::check(library, name) {
            Ok(()) => Some((name.to_owned(), utc.to_owned())),
            Err(problem) => {
                tracing::warn!(%problem, "backup not used");
                None
            }
        }
    })
}

/// The library is damaged, and [`restore_damaged`] can replace it with the
/// newest good backup.
#[derive(Debug)]
pub struct Damaged {
    pub library: PathBuf,
    /// What is wrong, without the advice to run the command.
    pub problem: String,
    /// The UTC time of the backup.
    pub utc: String,
}

impl std::fmt::Display for Damaged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} To use the newest good backup (from {}), run \
             `oosst-station restore-library`. It keeps the damaged library as a copy.",
            self.problem, self.utc
        )
    }
}

impl std::error::Error for Damaged {}

/// The error for a library that did not open with `reason`. It is a
/// [`Damaged`] when the user can restore a backup.
pub fn start_error(library: &Path, reason: &str) -> anyhow::Error {
    let path = library.display();
    if super::room::cannot_open(library) {
        return anyhow::anyhow!(
            "OOSST cannot open the library {path}, because its disk is full: {reason}. \
             Delete files on this disk, then start OOSST again."
        );
    }
    if !matches!(damage(library), Ok(Some(_))) {
        return anyhow::anyhow!(
            "OOSST cannot open the library {path}: {reason}. \
             Make sure that this user can write to the library and to its folder."
        );
    }
    let problem = format!("The library {path} is damaged: {reason}. OOSST did not change it.");
    match newest_good(library) {
        Some((_, utc)) => anyhow::Error::new(Damaged {
            library: library.to_owned(),
            problem,
            utc,
        }),
        None => anyhow::anyhow!(
            "{problem} There is no good backup. To start with an empty library, \
             move the library file and the files with `-wal` and `-shm` after \
             its name to another folder."
        ),
    }
}

/// Moves the damaged library away and puts the newest good backup in its
/// place (`oosst-station restore-library`). Refuses a good library, a
/// library in use, and a library without a good backup; then nothing
/// changes. The paired devices come from the damaged library. When it does
/// not give them, no device stays paired: a revoked device must not come
/// back with the backup (FR-NET-006).
pub fn restore_damaged(library: &Path) -> Result<Restored, String> {
    let path = library.display();
    if !library.is_file() {
        return Err(format!("There is no library at {path}"));
    }
    let _lock = crate::library_lock::hold(library)?;
    // A program cannot use an empty library, and the check would delete the
    // WAL file.
    let empty = lost_content(library).is_some();
    if !empty && in_use(library)? {
        return Err(format!(
            "Another program uses the library {path}. Stop OOSST first"
        ));
    }
    if damage(library)?.is_none() {
        return Err(format!(
            "The library {path} is not damaged. To go back to a backup, start OOSST \
             and open Settings → Station → Data"
        ));
    }
    let (backup, utc) = newest_good(library)
        .ok_or_else(|| format!("There is no good backup of {path}. No changes made"))?;
    let backup_file = backups::folder(library).join(&backup);
    let staged = staged(library);
    let prepared = prepare((!empty).then_some(library), &backup_file, &staged);
    let paired = match prepared {
        Ok(paired) => paired,
        Err(problem) => {
            remove_library(&staged);
            return Err(format!("Could not restore {backup}: {problem}"));
        }
    };
    let kept = set_aside(library).map_err(|problem| {
        remove_library(&staged);
        format!("Could not move the damaged library: {problem}. No changes made")
    })?;
    if let Err(problem) = std::fs::rename(&staged, library) {
        // Without a library, the next start would make an empty one.
        let text = format!("Could not put the backup in place: {problem}");
        return Err(match move_library(&kept, library) {
            Ok(()) => {
                remove_library(&staged);
                format!("{text}. No changes made")
            }
            Err(_) => format!(
                "{text}. The damaged library is {}. The next start of OOSST puts the \
                 backup in place",
                kept.display()
            ),
        });
    }
    Ok(Restored {
        backup,
        utc,
        kept,
        paired,
    })
}

/// Makes `staged` from the file `backup`: the latest schema, and the paired
/// devices and the station id of the damaged library (`None` for a library
/// without content). True when the paired devices were readable.
fn prepare(damaged: Option<&Path>, backup: &Path, staged: &Path) -> Result<bool, String> {
    remove_library(staged);
    std::fs::copy(backup, staged).map_err(super::error)?;
    let mut copy = Connection::open(staged).map_err(super::error)?;
    copy.execute_batch("PRAGMA foreign_keys=ON;")
        .map_err(super::error)?;
    let version = schema::check(&copy)?;
    schema::migrate_copy(&mut copy, version)?;
    super::settle(&mut copy)?;
    let damaged = damaged.map(open_unchanged).transpose()?;
    let clients = damaged
        .as_ref()
        .and_then(|damaged| paired::all(damaged).ok());
    paired::replace_all(&mut copy, clients.as_deref().unwrap_or(&[]))?;
    if let Some(Err(problem)) = damaged.map(|damaged| station::copy(&damaged, &copy)) {
        tracing::warn!(%problem, "the station id comes from the backup");
    }
    copy.close().map_err(|(_, problem)| problem.to_string())?;
    std::fs::OpenOptions::new()
        .write(true)
        .open(staged)
        .and_then(|file| file.sync_all())
        .map_err(super::error)?;
    Ok(clients.is_some())
}

/// The files of a library: the file itself, the WAL file and its index.
fn files(library: &Path) -> [PathBuf; 3] {
    ["", "-wal", "-shm"].map(|suffix| {
        let mut name = library.as_os_str().to_owned();
        name.push(suffix);
        PathBuf::from(name)
    })
}

fn remove_library(library: &Path) {
    for file in files(library) {
        let _ = std::fs::remove_file(file);
    }
}

/// Renames the files of the damaged library to a new name beside it. The
/// WAL file must go too: SQLite would write it into the backup.
fn set_aside(library: &Path) -> std::io::Result<PathBuf> {
    let mut number = 1;
    let kept = loop {
        let path = library.with_extension(format!("damaged-{number}.db"));
        if !path.exists() {
            break path;
        }
        number += 1;
    };
    move_library(library, &kept)?;
    Ok(kept)
}

/// Renames the files of a library. After an error, all files have their old
/// names again. The library is the last file: when it is gone, its WAL file
/// is gone too.
pub(super) fn move_library(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut moved = Vec::new();
    for (from, to) in files(from).into_iter().zip(files(to)).rev() {
        match std::fs::rename(&from, &to) {
            Ok(()) => moved.push((from, to)),
            Err(problem) if problem.kind() == std::io::ErrorKind::NotFound => {}
            Err(problem) => {
                for (from, to) in moved.iter().rev() {
                    if let Err(problem) = std::fs::rename(to, from) {
                        tracing::error!(%problem, file = %to.display(), "file not moved back");
                    }
                }
                return Err(problem);
            }
        }
    }
    Ok(())
}

/// Completes a restore that a power cut stopped after [`set_aside`]: the
/// library is absent and its complete copy waits. Without this step, the
/// station would start with an empty library.
pub(super) fn finish_restore(library: &Path) {
    let staged = staged(library);
    if library.exists() || !staged.is_file() || !matches!(damage(&staged), Ok(None)) {
        return;
    }
    match std::fs::rename(&staged, library) {
        Ok(()) => tracing::warn!(library = %library.display(), "completed the restore of a backup"),
        Err(problem) => tracing::error!(%problem, "could not complete the restore of a backup"),
    }
}

/// The copy of the backup before it gets the name of the library.
fn staged(library: &Path) -> PathBuf {
    library.with_extension("db.restore")
}
