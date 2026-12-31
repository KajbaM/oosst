//! One station for each library (NFR-REL-013, A5, docs/14 §10).
//!
//! The station holds a lock of the operating system on `<library>.lock`
//! while it runs. The system releases the lock when the process ends, also
//! after a crash. `<library>.port` has the port of the station that holds
//! the lock, so a second start can open the browser at this station.

use std::{
    fs::{File, OpenOptions, TryLockError},
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::time::Instant;

/// A second start waits this long for a station that starts or stops now:
/// the limit of the shutdown and some reserve.
const WAIT: Duration = crate::start::SHUTDOWN_TIMEOUT.saturating_add(Duration::from_secs(5));

/// The time between two tries.
const RETRY: Duration = Duration::from_millis(200);

/// The lock of the library. The station keeps it until its end.
#[derive(Debug)]
pub struct LibraryLock {
    /// `None`: the file system has no locks.
    _file: Option<File>,
    port_file: PathBuf,
}

impl LibraryLock {
    /// Tells a second start the port of this station.
    pub fn publish(&self, port: u16) {
        if let Err(error) = std::fs::write(&self.port_file, port.to_string()) {
            tracing::warn!(%error, path = %self.port_file.display(), "port file not written");
        }
    }
}

impl Drop for LibraryLock {
    fn drop(&mut self) {
        // The lock is still held, so the file belongs to this station.
        let _ = std::fs::remove_file(&self.port_file);
    }
}

/// The result of [`acquire`].
#[derive(Debug)]
pub enum Start {
    /// This process can open the library.
    Free(LibraryLock),
    /// The station at this port of this computer has the library open.
    Running(u16),
    /// Another program holds the lock, but no station answers.
    Blocked,
}

/// `<library><suffix>`, for example `oosst.db.lock`.
pub(crate) fn beside(library: &Path, suffix: &str) -> PathBuf {
    let mut name = library.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Takes the lock of `library`. It waits while another station starts or
/// stops.
pub async fn acquire(library: &Path) -> Start {
    acquire_within(library, WAIT).await
}

async fn acquire_within(library: &Path, wait: Duration) -> Start {
    let port_file = beside(library, ".port");
    let deadline = Instant::now() + wait;
    loop {
        match try_lock(&beside(library, ".lock")) {
            Ok(Some(file)) => {
                // The files of a station that crashed.
                let _ = std::fs::remove_file(&port_file);
                crate::session_upload::remove_leftovers(library);
                return Start::Free(LibraryLock {
                    _file: Some(file),
                    port_file,
                });
            }
            Ok(None) => {}
            // For example a network folder without locks. A folder that is
            // not writable gives its own error when the library opens.
            Err(error) => {
                tracing::warn!(%error, library = %library.display(), "no lock for the library");
                return Start::Free(LibraryLock {
                    _file: None,
                    port_file,
                });
            }
        }
        if let Some(port) = running_port(&port_file).await {
            return Start::Running(port);
        }
        if Instant::now() >= deadline {
            return Start::Blocked;
        }
        tokio::time::sleep(RETRY).await;
    }
}

/// Holds the lock of `library` for a restore, so that no station starts in
/// this time. `None`: the file system has no locks.
pub fn hold(library: &Path) -> Result<Option<File>, String> {
    match try_lock(&beside(library, ".lock")) {
        Ok(Some(file)) => Ok(Some(file)),
        Ok(None) => Err(format!(
            "Another program uses the library {}. Stop OOSST first",
            library.display()
        )),
        Err(error) => {
            tracing::warn!(%error, library = %library.display(), "no lock for the library");
            Ok(None)
        }
    }
}

/// Why this version did not start: another version runs at `port`, for
/// example after an update without a Quit. `None` for the same version, and
/// for a station that does not tell its version.
pub async fn other_version(port: u16) -> Option<String> {
    use crate::hub_client::{call, Call, Limits};
    let limits = Limits {
        connect: Duration::from_secs(1),
        total: Duration::from_secs(3),
        body_bytes: 64 * 1024,
    };
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let about = Call::get("/api/v1/about");
    let (_, about) = call(address, &address.to_string(), about, limits)
        .await
        .ok()?;
    let (running, own) = (about["version"].as_str()?, env!("CARGO_PKG_VERSION"));
    (running != own).then(|| {
        format!(
            "OOSST {running} still runs at `http://{address}/`, so OOSST {own} did not start. \
             End the session. Then stop OOSST {running}: right-click its icon and select \
             Quit, or restart the computer. Then start OOSST again."
        )
    })
}

/// The locked file, or `None` when another process holds the lock.
fn try_lock(path: &Path) -> std::io::Result<Option<File>> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// The port of the station that holds the lock, when it accepts
/// connections. A station that stops accepts none.
async fn running_port(port_file: &Path) -> Option<u16> {
    let port = std::fs::read_to_string(port_file)
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let connect = tokio::net::TcpStream::connect(("127.0.0.1", port));
    matches!(
        tokio::time::timeout(Duration::from_secs(1), connect).await,
        Ok(Ok(_))
    )
    .then_some(port)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn nfr_rel_013_the_second_start_finds_the_running_station() {
        let folder = std::env::temp_dir().join(format!("oosst-lock-{}", uuid::Uuid::now_v7()));
        let library = folder.join("oosst.db");
        let short = Duration::from_millis(50);
        // The port file of a crashed station does not count.
        std::fs::create_dir_all(&folder).expect("folder");
        std::fs::write(folder.join("oosst.db.port"), "1").expect("old port file");
        let Start::Free(first) = acquire_within(&library, short).await else {
            panic!("the library is free");
        };
        assert!(!folder.join("oosst.db.port").exists());
        // The first station starts now and has no port yet.
        assert!(matches!(
            acquire_within(&library, short).await,
            Start::Blocked
        ));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("port");
        let port = listener.local_addr().expect("address").port();
        first.publish(port);
        match acquire_within(&library, short).await {
            Start::Running(found) => assert_eq!(found, port),
            other => panic!("{other:?}"),
        }
        // The first station stops while the second start waits.
        drop(listener);
        let stop = async {
            tokio::time::sleep(short).await;
            drop(first);
        };
        let (second, ()) = tokio::join!(acquire_within(&library, Duration::from_secs(10)), stop);
        assert!(matches!(second, Start::Free(_)));
        drop(second);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
