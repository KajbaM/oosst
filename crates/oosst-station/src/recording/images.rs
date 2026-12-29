//! Camera images for a problem report (FR-DATA-011, docs/19 §3.2).
//!
//! The station records the frames as captured for [`DURATION`], while it
//! continues to track. The recording is a docs/19 §3.1 dataset without
//! sound, in one `tar` file together with the diagnostics bundle. A
//! developer unpacks the file and gives the folder to `replay`. The file
//! has images of the room, so only the owner gets it, the station sends it
//! nowhere (A14), and it deletes the file at its next start.

use super::{
    recording_info, session_origin, us_after, write_dataset, RecorderTap, RecordingInfo,
    SIZE_LIMIT_REASON,
};
use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The length of a recording.
pub const DURATION: Duration = Duration::from_secs(10);
/// The most frame bytes of a recording. The recording ends earlier when the
/// camera delivers more. The value also limits the memory of the queue.
const LIMIT_BYTES: u64 = 256 * 1024 * 1024;
/// The folder of the recording beside the library.
const FOLDER: &str = "camera-images";
/// The file of the recording in [`FOLDER`].
const FILE: &str = "oosst-camera-images.tar";

/// The state of the recording for the UI.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Status {
    #[default]
    None,
    Recording,
    Ready(Summary),
    Failed {
        message: String,
    },
}

/// The values of a finished recording.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Summary {
    pub recorded_s: f64,
    pub frames: u64,
    /// Frames that the recorder lost because the disk was slow (A10).
    pub dropped_frames: u64,
    /// The recording ended before [`DURATION`], at [`LIMIT_BYTES`].
    pub size_limit: bool,
    pub file_bytes: u64,
}

/// The one recording of the station.
#[derive(Default)]
pub struct ImageRecording(Mutex<Status>);

impl ImageRecording {
    pub fn status(&self) -> Status {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set(&self, status: Status) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = status;
    }

    /// Sets `next`. False when a recording runs.
    fn replace_idle(&self, next: Status) -> bool {
        let mut status = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if *status == Status::Recording {
            return false;
        }
        *status = next;
        true
    }
}

/// Why the station refuses a start or a delete.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// The camera delivers no frames.
    NoCamera,
    /// A recording runs.
    Busy,
}

/// The folder of the recording: beside the library, else in the temporary
/// folder of the system.
fn folder(state: &crate::AppState) -> PathBuf {
    state
        .history
        .as_ref()
        .and_then(|history| history.path().parent().map(Path::to_owned))
        .unwrap_or_else(std::env::temp_dir)
        .join(FOLDER)
}

/// The file of the finished recording.
pub fn file(state: &crate::AppState) -> Option<PathBuf> {
    matches!(state.camera_settings.images.status(), Status::Ready(_))
        .then(|| folder(state).join(FILE))
}

/// Deletes the files of a recording. A folder that is not there is correct.
fn remove(folder: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Deletes the recording of the last run at the start of the station.
pub fn clean(state: &crate::AppState) {
    if let Err(error) = remove(&folder(state)) {
        tracing::warn!(%error, "the camera images of the last run are not deleted");
    }
}

/// Deletes the finished recording.
pub fn delete(state: &crate::AppState) -> Result<std::io::Result<()>, Refused> {
    let images = &state.camera_settings.images;
    // No recording starts while the files go away.
    if !images.replace_idle(Status::Recording) {
        return Err(Refused::Busy);
    }
    let result = remove(&folder(state));
    images.set(Status::None);
    Ok(result)
}

/// Starts a recording in its own task. The answer to the request does not
/// wait for its end, and a client that goes away does not end it.
pub fn start(state: &crate::AppState) -> Result<(), Refused> {
    let camera = &state.camera_settings;
    let running = camera
        .snapshot()
        .selected_device_id
        .and_then(|id| camera.performance_for(&id))
        .is_some_and(|performance| performance["running"] == true);
    if !running {
        return Err(Refused::NoCamera);
    }
    if !camera.images.replace_idle(Status::Recording) {
        return Err(Refused::Busy);
    }
    let state = state.clone();
    drop(tokio::spawn(async move {
        let result = record(&state).await;
        state.camera_settings.recorder.store(None);
        state.camera_settings.images.set(match result {
            Ok(summary) => Status::Ready(summary),
            Err(message) => {
                tracing::warn!(%message, "the recording of camera images failed");
                Status::Failed { message }
            }
        });
    }));
    Ok(())
}

async fn record(state: &crate::AppState) -> Result<Summary, String> {
    let target_id = state.camera_settings.tracking.target_id.load_full();
    let info = recording_info(state, target_id.as_deref().map_or("", String::as_str));
    // Without a session clock, the times count from the start.
    let origin = session_origin(state).await?.unwrap_or_else(Instant::now);
    let tap = Arc::new(RecorderTap::limited(LIMIT_BYTES));
    state.camera_settings.recorder.store(Some(Arc::clone(&tap)));
    let folder = folder(state);
    let written = {
        let folder = folder.clone();
        tokio::task::spawn_blocking(move || {
            remove(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
            write_images(&tap, &folder, DURATION, &info, origin)
        })
    };
    let mut summary = written.await.map_err(|error| error.to_string())??;
    state.camera_settings.recorder.store(None);
    // The bundle after the recording: its counters include the recording.
    let bundle = crate::about_api::bundle_document(state).await;
    summary.file_bytes = tokio::task::spawn_blocking(move || pack(&folder, &bundle))
        .await
        .map_err(|error| error.to_string())??;
    Ok(summary)
}

fn write_images(
    tap: &RecorderTap,
    folder: &Path,
    duration: Duration,
    info: &RecordingInfo,
    origin: Instant,
) -> Result<Summary, String> {
    let manifest = write_dataset(
        tap,
        folder,
        duration,
        info,
        |us| us,
        |at| us_after(origin, at),
    )?;
    if manifest.frames == 0 {
        return Err("the camera delivered no frames".to_owned());
    }
    Ok(Summary {
        recorded_s: manifest.duration_s,
        frames: manifest.frames,
        dropped_frames: manifest.dropped_frames,
        size_limit: manifest.notes == SIZE_LIMIT_REASON,
        file_bytes: 0,
    })
}

/// Packs the dataset in `folder` and the diagnostics bundle into [`FILE`]
/// and deletes the single files. Returns the size of the file.
fn pack(folder: &Path, bundle: &serde_json::Value) -> Result<u64, String> {
    let named = |name: &str, error: std::io::Error| format!("{name}: {error}");
    let text = serde_json::to_vec_pretty(bundle).map_err(|error| error.to_string())?;
    let bundle_name = "diagnostics.json";
    std::fs::write(folder.join(bundle_name), text).map_err(|error| named(bundle_name, error))?;
    let path = folder.join(FILE);
    let mut out = std::fs::File::create(&path).map_err(|error| named(FILE, error))?;
    for name in ["manifest.json", bundle_name, "audio.flac", "frames.raw.zst"] {
        let part = folder.join(name);
        append(&mut out, name, &part).map_err(|error| named(name, error))?;
        std::fs::remove_file(&part).map_err(|error| named(name, error))?;
    }
    // Two empty blocks end a `tar` file.
    out.write_all(&[0; 2 * BLOCK])
        .and_then(|()| out.sync_all())
        .and_then(|()| out.metadata())
        .map(|metadata| metadata.len())
        .map_err(|error| named(FILE, error))
}

/// The block size of a `tar` file.
const BLOCK: usize = 512;

/// Adds the file `path` with the name `name` to the `tar` file `out`.
fn append(out: &mut std::fs::File, name: &str, path: &Path) -> std::io::Result<()> {
    let mut file = std::fs::File::open(path)?;
    let size = file.metadata()?.len();
    out.write_all(&header(name, size))?;
    std::io::copy(&mut file, out)?;
    let end = usize::try_from(size % BLOCK as u64).unwrap_or(0);
    if end > 0 {
        out.write_all(&[0; BLOCK][end..])?;
    }
    Ok(())
}

/// The header of a normal file in the POSIX `ustar` format.
fn header(name: &str, size: u64) -> [u8; BLOCK] {
    let mut block = [0; BLOCK];
    let mut put = |at: usize, text: &str| {
        block[at..at + text.len()].copy_from_slice(text.as_bytes());
    };
    put(0, name);
    put(100, "0000644\0");
    put(108, "0000000\0");
    put(116, "0000000\0");
    put(124, &format!("{size:011o}\0"));
    put(136, "00000000000\0");
    // The checksum counts its own field as spaces.
    put(148, "        ");
    put(156, "0");
    put(257, "ustar\x0000");
    let sum: u32 = block.iter().map(|byte| u32::from(*byte)).sum();
    block[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    block
}

#[cfg(test)]
#[path = "images_tests.rs"]
mod tests;
