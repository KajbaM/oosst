//! The receive step of a session file import (FR-DATA-005, NFR-SEC-003),
//! also of the collection of a hub (FR-HUB-007).
//!
//! A session file can have 1 GiB, and a small computer has not much more
//! memory. So the body goes to a temporary file part by part, and a file of
//! another kind is refused after its first bytes.

use crate::history::archive;
use crate::library_lock::beside;
use crate::shooters_api::ApiError;
use axum::{body::Bytes, http::StatusCode};
use futures_util::{Stream, StreamExt};
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

/// The first bytes of each SQLite file, thus of each session file.
const HEADER: &[u8] = b"SQLite format 3\0";

/// The bytes of one write to the disk. Each write uses another thread, so
/// small writes are slow.
const WRITE_BYTES: usize = 1 << 20;

/// The part of the name of each [`ImportFolder`] after the name of its
/// library. Two stations can have their libraries in one folder.
const FOLDER_SUFFIX: &str = ".import-";

/// A folder of its own for one import; the migration of a file writes a
/// `backups` folder next to it. The end of the value deletes the folder,
/// also when the client goes away during the upload.
///
/// The folder is next to the library and not in the temporary folder of the
/// OS: on a Raspberry Pi, that folder is in the memory.
pub struct ImportFolder(PathBuf);

impl ImportFolder {
    /// Only the user of the station can read the folder.
    pub fn new(library: &Path) -> Result<Self, ApiError> {
        let folder = beside(library, &format!("{FOLDER_SUFFIX}{}", uuid::Uuid::now_v7()));
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder
            .create(&folder)
            .map_err(|error| ApiError::internal(error.to_string()))?;
        Ok(Self(folder))
    }

    /// The path of the session file.
    pub fn file(&self) -> PathBuf {
        self.0.join("session.oosst")
    }
}

impl Drop for ImportFolder {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            tracing::warn!(%error, "Could not delete the temporary folder of an import");
        }
    }
}

/// Deletes the import folders of a station that crashed. The caller has the
/// lock of `library`, so no import runs.
pub fn remove_leftovers(library: &Path) {
    let start = beside(library, FOLDER_SUFFIX);
    let (Some(Ok(entries)), Some(start)) =
        (library.parent().map(std::fs::read_dir), start.file_name())
    else {
        return;
    };
    let start = start.as_encoded_bytes();
    for entry in entries.flatten() {
        let ours = entry.file_name().as_encoded_bytes().starts_with(start)
            && entry.file_type().is_ok_and(|kind| kind.is_dir());
        if ours {
            let folder = entry.path();
            match std::fs::remove_dir_all(&folder) {
                Ok(()) => {
                    tracing::info!(folder = %folder.display(), "Deleted an old import folder")
                }
                Err(error) => {
                    tracing::warn!(%error, folder = %folder.display(), "Could not delete an old import folder");
                }
            }
        }
    }
}

/// Writes the `parts` of a body to the file `path`. The rest of a file of another kind is
/// read and not kept: a browser shows the answer only after it sent the
/// complete file.
pub async fn receive<E: std::fmt::Display>(
    mut parts: impl Stream<Item = Result<Bytes, E>> + Unpin,
    path: &Path,
    limit: usize,
) -> Result<(), ApiError> {
    let failed = |error: std::io::Error| ApiError::internal(error.to_string());
    let file = tokio::fs::File::create(path).await.map_err(failed)?;
    let mut file = tokio::io::BufWriter::with_capacity(WRITE_BYTES, file);
    let mut length = 0_usize;
    let mut start = Vec::with_capacity(HEADER.len());
    while let Some(part) = parts.next().await {
        let part = part.map_err(|error| {
            ApiError::new(
                StatusCode::BAD_REQUEST,
                "invalid_args",
                format!("The file did not arrive completely: {error}"),
            )
        })?;
        length = length.saturating_add(part.len());
        if length > limit {
            return Err(ApiError::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "too_large",
                format!("A session file can have at most {} MiB", limit >> 20),
            ));
        }
        let missing = HEADER.len() - start.len();
        start.extend_from_slice(&part[..part.len().min(missing)]);
        if HEADER.starts_with(&start) {
            file.write_all(&part).await.map_err(failed)?;
        }
    }
    file.flush().await.map_err(failed)?;
    if start == HEADER {
        Ok(())
    } else {
        Err(refused(archive::not_a_session_file()))
    }
}

/// Reads the rest of a refused upload, at most `limit` bytes, and keeps
/// nothing (FR-DATA-005). A client sends the complete file before it reads
/// the answer. Without this step the connection ends with a reset, and a
/// browser shows a network error in place of the reason.
pub async fn discard<E>(parts: &mut (impl Stream<Item = Result<Bytes, E>> + Unpin), limit: usize) {
    let mut length = 0_usize;
    while let Some(Ok(part)) = parts.next().await {
        length = length.saturating_add(part.len());
        if length > limit {
            return;
        }
    }
}

/// The answer to a refused session file.
pub fn refused(message: String) -> ApiError {
    let mut refused = ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", message.clone());
    refused.details = serde_json::json!({ "problems": [message] });
    refused
}

#[cfg(test)]
mod tests {
    use super::{discard, receive, remove_leftovers, ImportFolder, HEADER};
    use axum::body::Bytes;
    use futures_util::Stream;
    use std::path::PathBuf;

    /// A body of `parts`, each as one read.
    fn body(parts: &[&[u8]]) -> impl Stream<Item = std::io::Result<Bytes>> + Unpin {
        let parts: Vec<_> = parts
            .iter()
            .map(|part| Ok(Bytes::copy_from_slice(part)))
            .collect();
        futures_util::stream::iter(parts)
    }

    /// The path of a library in a new folder.
    fn library() -> PathBuf {
        let folder = std::env::temp_dir().join(format!("oosst-upload-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&folder).expect("folder");
        folder.join("oosst.db")
    }

    fn remove(library: &std::path::Path) {
        std::fs::remove_dir_all(library.parent().expect("parent")).expect("remove");
    }

    /// FR-DATA-005: a power cut in an import leaves its folder.
    #[test]
    fn fr_data_005_the_start_deletes_the_import_folders_of_a_crash() {
        let library = library();
        std::fs::write(&library, b"library").expect("library");
        let folder = ImportFolder::new(&library).expect("folder");
        assert_eq!(
            folder.file().parent().and_then(|f| f.parent()),
            library.parent()
        );
        std::fs::write(folder.file(), b"part").expect("part");
        let old = folder.file();
        std::mem::forget(folder);
        let other = library.with_file_name("backups");
        std::fs::create_dir(&other).expect("backups");
        // A hub can have its library in the same folder.
        let hub = ImportFolder::new(&library.with_file_name("hub.db")).expect("hub");
        std::fs::write(hub.file(), b"part").expect("part");
        remove_leftovers(&library);
        assert!(!old.exists() && other.exists() && library.exists());
        assert!(hub.file().exists(), "an import of the other station runs");
        drop(hub);
        remove(&library);
    }

    #[tokio::test]
    async fn fr_data_005_the_parts_of_a_file_arrive_in_sequence() {
        let library = library();
        let folder = ImportFolder::new(&library).expect("folder");
        let path = folder.file();
        let (first, second) = HEADER.split_at(5);
        receive(body(&[first, b"", second, b"abc"]), &path, 19)
            .await
            .expect("received");
        let expected = [HEADER, b"abc"].concat();
        assert_eq!(std::fs::read(&path).expect("file"), expected);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let parent = path.parent().expect("parent");
            let mode = std::fs::metadata(parent).expect("folder").permissions();
            assert_eq!(mode.mode() & 0o777, 0o700);
        }
        drop(folder);
        assert!(!path.exists());
        remove(&library);
    }

    /// NFR-SEC-003: the station keeps nothing of a file of another kind.
    #[tokio::test]
    async fn nfr_sec_003_a_file_of_another_kind_is_not_kept() {
        let library = library();
        let folder = ImportFolder::new(&library).expect("folder");
        let path = folder.file();
        let large = vec![0_u8; 1 << 20];
        for parts in [
            &[b"PK\x03\x04".as_slice(), &large, &large][..],
            &[],
            &[b"SQLite"],
        ] {
            let error = receive(body(parts), &path, 1 << 30)
                .await
                .expect_err("refused");
            assert_eq!(error.code(), "invalid_args");
            assert!(error.message().contains("not an OOSST session file"));
            assert!(std::fs::metadata(&path).expect("file").len() < 16);
        }
        drop(folder);
        remove(&library);
    }

    #[tokio::test]
    async fn nfr_sec_003_a_file_above_the_limit_is_refused() {
        let library = library();
        let folder = ImportFolder::new(&library).expect("folder");
        let large = vec![0_u8; 3 << 20];
        let error = receive(body(&[HEADER, &large]), &folder.file(), 3 << 20)
            .await
            .expect_err("refused");
        assert_eq!(error.code(), "too_large");
        assert_eq!(error.message(), "A session file can have at most 3 MiB");
        drop(folder);
        remove(&library);
    }

    /// FR-DATA-005: the client sends the complete file before it reads the
    /// answer, so the station reads the rest of a refused upload.
    #[tokio::test]
    async fn fr_data_005_the_rest_of_a_refused_upload_is_read() {
        let mut parts = body(&[&[0_u8; 4], &[0_u8; 4], &[0_u8; 4]]);
        discard(&mut parts, 12).await;
        assert!(futures_util::StreamExt::next(&mut parts).await.is_none());
        // A client that never ends its upload does not hold the station.
        let mut endless = Box::pin(futures_util::stream::repeat_with(|| {
            Ok::<_, std::io::Error>(Bytes::from_static(&[0_u8; 4]))
        }));
        discard(&mut endless, 12).await;
    }
}
