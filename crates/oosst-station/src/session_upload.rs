//! The receive step of a session file import (FR-DATA-005, NFR-SEC-003).
//!
//! A session file can have 1 GiB, and a small computer has not much more
//! memory. So the body goes to a temporary file part by part, and a file of
//! another kind is refused after its first bytes.

use crate::history::archive;
use crate::shooters_api::ApiError;
use axum::{body::Body, http::StatusCode};
use futures_util::StreamExt;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

/// The first bytes of each SQLite file, thus of each session file.
const HEADER: &[u8] = b"SQLite format 3\0";

/// The bytes of one write to the disk. Each write uses another thread, so
/// small writes are slow.
const WRITE_BYTES: usize = 1 << 20;

/// A folder of its own for one import; the migration of a file writes a
/// `backups` folder next to it. The end of the value deletes the folder,
/// also when the client goes away during the upload.
pub struct ImportFolder(PathBuf);

impl ImportFolder {
    /// Only the user of the station can read the folder.
    pub fn new() -> Result<Self, ApiError> {
        let folder = std::env::temp_dir().join(format!("oosst-import-{}", uuid::Uuid::now_v7()));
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

/// Writes `body` to the file `path`. The rest of a file of another kind is
/// read and not kept: a browser shows the answer only after it sent the
/// complete file.
pub async fn receive(body: Body, path: &Path, limit: usize) -> Result<(), ApiError> {
    let failed = |error: std::io::Error| ApiError::internal(error.to_string());
    let file = tokio::fs::File::create(path).await.map_err(failed)?;
    let mut file = tokio::io::BufWriter::with_capacity(WRITE_BYTES, file);
    let mut parts = body.into_data_stream();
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

/// The answer to a refused session file.
pub fn refused(message: String) -> ApiError {
    let mut refused = ApiError::new(StatusCode::BAD_REQUEST, "invalid_args", message.clone());
    refused.details = serde_json::json!({ "problems": [message] });
    refused
}

#[cfg(test)]
mod tests {
    use super::{receive, ImportFolder, HEADER};
    use axum::body::{Body, Bytes};

    /// A body of `parts`, each as one read.
    fn body(parts: &[&[u8]]) -> Body {
        let parts: Vec<_> = parts
            .iter()
            .map(|part| Ok::<_, std::io::Error>(Bytes::copy_from_slice(part)))
            .collect();
        Body::from_stream(futures_util::stream::iter(parts))
    }

    #[tokio::test]
    async fn fr_data_005_the_parts_of_a_file_arrive_in_sequence() {
        let folder = ImportFolder::new().expect("folder");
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
    }

    /// NFR-SEC-003: the station keeps nothing of a file of another kind.
    #[tokio::test]
    async fn nfr_sec_003_a_file_of_another_kind_is_not_kept() {
        let folder = ImportFolder::new().expect("folder");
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
    }

    #[tokio::test]
    async fn nfr_sec_003_a_file_above_the_limit_is_refused() {
        let folder = ImportFolder::new().expect("folder");
        let large = vec![0_u8; 3 << 20];
        let error = receive(body(&[HEADER, &large]), &folder.file(), 3 << 20)
            .await
            .expect_err("refused");
        assert_eq!(error.code(), "too_large");
        assert_eq!(error.message(), "A session file can have at most 3 MiB");
    }
}
