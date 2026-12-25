//! Writes of the small JSON files of the station: the settings files and
//! the station lists of the hub (NFR-REL-009, docs/14 §10).
//!
//! A power cut must leave the former file or the new file, never an empty
//! file. So each write goes to a temporary file, the system stores its data
//! on the disk, and only then the temporary file replaces the former file.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Who can read a new file on Unix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// The default of the system.
    Default,
    /// Only the user of the station (a file with tokens).
    Owner,
}

/// Replaces `path` with `bytes`. After an error the former file is still
/// there. The caller lets only one writer of `path` run at a time.
pub fn replace(path: &Path, bytes: &[u8], access: Access) -> std::io::Result<()> {
    off_worker(|| {
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty());
        if let Some(parent) = parent {
            std::fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("json.tmp");
        write_synced(&temporary, bytes, access)?;
        std::fs::rename(&temporary, path)?;
        sync_folder(parent.unwrap_or(Path::new(".")));
        Ok(())
    })
}

/// Runs a disk write. The other tasks of an async worker move to a
/// different thread for this time, because a sync of a slow disk can take
/// more than 100 ms (NFR-REL-008).
fn off_worker<T>(write: impl FnOnce() -> T) -> T {
    use tokio::runtime::{Handle, RuntimeFlavor};
    match Handle::try_current().map(|handle| handle.runtime_flavor()) {
        Ok(RuntimeFlavor::MultiThread) => tokio::task::block_in_place(write),
        _ => write(),
    }
}

fn write_synced(path: &Path, bytes: &[u8], access: Access) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if access == Access::Owner {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = access;
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Stores the new name on the disk. The new file is complete without it, so
/// an error is not an error of the write.
fn sync_folder(folder: &Path) {
    #[cfg(unix)]
    if let Err(error) = std::fs::File::open(folder).and_then(|folder| folder.sync_all()) {
        tracing::debug!(%error, folder = %folder.display(), "folder not synced");
    }
    #[cfg(not(unix))]
    let _ = folder;
}

/// True while a file that the station could not read is still at its path.
/// The first write moves the file away, so the user does not lose it.
#[derive(Debug, Default)]
pub struct Damaged(AtomicBool);

impl Damaged {
    pub fn new(damaged: bool) -> Self {
        Self(AtomicBool::new(damaged))
    }

    /// Marks the file as damaged.
    pub fn mark(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// True until the damaged file is moved.
    pub fn is_marked(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    /// Moves a damaged file to [`damaged_path`]. Call it before
    /// [`replace`], with the lock of the writer.
    pub fn set_aside(&self, path: &Path) -> std::io::Result<()> {
        if !self.0.load(Ordering::Acquire) {
            return Ok(());
        }
        let target = damaged_path(path);
        match std::fs::rename(path, &target) {
            Ok(()) => tracing::warn!(copy = %target.display(), "kept the damaged file"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        self.0.store(false, Ordering::Release);
        Ok(())
    }
}

/// The path of a damaged file: `settings.v2.damaged.json` for
/// `settings.v2.json`.
pub fn damaged_path(path: &Path) -> PathBuf {
    path.with_extension("damaged.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("oosst-stored-file-{name}-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&folder).expect("folder");
        folder
    }

    #[test]
    fn nfr_rel_009_replace_leaves_only_the_new_file() {
        let folder = folder("replace");
        let path = folder.join("new").join("settings.v2.json");
        for text in ["first", "second"] {
            replace(&path, text.as_bytes(), Access::Default).expect("write");
            assert_eq!(std::fs::read_to_string(&path).expect("file"), text);
        }
        assert!(!path.with_extension("json.tmp").exists());
        std::fs::remove_dir_all(folder).expect("cleanup");
    }

    #[test]
    fn nfr_rel_009_failed_write_keeps_the_former_file() {
        let folder = folder("failed");
        let path = folder.join("settings.v2.json");
        replace(&path, b"former", Access::Default).expect("write");
        // A folder at the temporary path makes the write fail.
        std::fs::create_dir(path.with_extension("json.tmp")).expect("folder");
        assert!(replace(&path, b"new", Access::Default).is_err());
        assert_eq!(std::fs::read_to_string(&path).expect("file"), "former");
        std::fs::remove_dir_all(folder).expect("cleanup");
    }

    #[test]
    fn nfr_rel_009_damaged_file_moves_once() {
        let folder = folder("damaged");
        let path = folder.join("settings.v2.json");
        std::fs::write(&path, "").expect("damaged file");
        let damaged = Damaged::new(true);
        damaged.set_aside(&path).expect("move");
        replace(&path, b"new", Access::Default).expect("write");
        damaged.set_aside(&path).expect("nothing to move");
        assert_eq!(std::fs::read_to_string(&path).expect("file"), "new");
        assert_eq!(
            std::fs::read_to_string(folder.join("settings.v2.damaged.json")).expect("copy"),
            ""
        );
        std::fs::remove_dir_all(folder).expect("cleanup");
    }

    #[cfg(unix)]
    #[test]
    fn nfr_rel_009_only_the_user_reads_a_file_with_tokens() {
        use std::os::unix::fs::PermissionsExt;
        let folder = folder("access");
        let path = folder.join("tokens.json");
        replace(&path, b"{}", Access::Owner).expect("write");
        let mode = std::fs::metadata(&path).expect("file").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        std::fs::remove_dir_all(folder).expect("cleanup");
    }

    /// A write on an async worker works in both runtime kinds.
    #[test]
    fn nfr_rel_008_replace_runs_in_each_runtime() {
        let folder = folder("runtime");
        let path = folder.join("settings.v2.json");
        let multi = tokio::runtime::Builder::new_multi_thread().build();
        let single = tokio::runtime::Builder::new_current_thread().build();
        for runtime in [multi.expect("runtime"), single.expect("runtime")] {
            let path = path.clone();
            runtime
                .block_on(async move { replace(&path, b"new", Access::Default) })
                .expect("write");
        }
        std::fs::remove_dir_all(folder).expect("cleanup");
    }
}
