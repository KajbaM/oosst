//! What the threads of one capture share: the capture thread
//! (`read_loop.rs`), the vision thread (`vision_loop.rs`) and the preview
//! thread (`preview_loop.rs`) (docs/08 §1, docs/14 §3).

use super::debug::DebugItem;
use super::{decode_ahead, CameraSettingsStore, LatestLumaFrame, PipelineCounters, SourceFormat};
use crossbeam_queue::ArrayQueue;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

/// One capture. Its threads read it, and change only the atomics, the
/// queues and the counters (A4).
pub(super) struct Pipeline<'a> {
    pub id: &'a str,
    pub settings: &'a CameraSettingsStore,
    pub format: SourceFormat,
    pub counters: Arc<PipelineCounters>,
    /// The session clock of the frames starts here (A7).
    pub started_at: Instant,
    pub driver_origin_us: Option<i64>,
    /// A replay source and the simulated camera in record mode drop no
    /// frame (FR-DATA-009).
    pub lossless: bool,
    /// Each frame with the instant when the capture thread read it and its
    /// number.
    pub captured: ArrayQueue<decode_ahead::Captured>,
    pub preview: ArrayQueue<Arc<LatestLumaFrame>>,
    pub debug: ArrayQueue<DebugItem>,
    pub decode: decode_ahead::Shared,
    /// False when the capture ends.
    pub running: AtomicBool,
    /// The vision thread is in its loop (`thread-start-priority` design D5).
    pub vision_ready: AtomicBool,
    /// A thread stopped with a panic.
    pub fault: AtomicBool,
}

impl Pipeline<'_> {
    /// The link state follows the camera that is selected at the time of the
    /// report (FR-CAP-008): a client can select another one during a capture.
    pub fn selected(&self) -> bool {
        self.settings.is_selected(self.id)
    }

    /// The error of the capture for the diagnostics.
    pub fn store_error(&self, error: &str) {
        self.counters.error.store(Some(Arc::new(error.to_owned())));
    }
}

/// The length of the frame queue between the capture and the vision thread:
/// all buffers of the driver (`camera.buffer_count`) plus two frames. After
/// a delay of the capture, the driver delivers all its buffers at once, and
/// this burst must not lose a frame (FR-CAP-003).
pub(super) fn frame_queue_len(driver_buffers: u32) -> usize {
    driver_buffers as usize + 2
}

pub(super) fn push_latest<T>(queue: &crossbeam_queue::ArrayQueue<T>, item: T) -> bool {
    queue.force_push(item).is_some()
}

/// The station instant at `t_us` on the session clock that starts at
/// `origin` (A7).
pub(super) fn session_instant(origin: std::time::Instant, t_us: i64) -> std::time::Instant {
    let offset = Duration::from_micros(t_us.unsigned_abs());
    if t_us >= 0 {
        origin + offset
    } else {
        origin.checked_sub(offset).unwrap_or(origin)
    }
}

/// The time from `origin` to `at` on the session clock, µs.
pub(super) fn session_us(origin: std::time::Instant, at: std::time::Instant) -> i64 {
    i64::try_from(at.saturating_duration_since(origin).as_micros()).unwrap_or(i64::MAX)
}

/// The error of a capture that ended with a panic of one of its threads.
pub(super) const PIPELINE_FAULT: &str = "The camera pipeline stopped after an internal error";

/// The bytes of a frame that stops the vision thread with a panic.
#[cfg(test)]
pub(super) const FAULT_FRAME: &[u8] = b"fault";

/// Ends the threads of a capture when the capture thread leaves its scope,
/// also with a panic. The scope waits for its threads.
pub(super) struct EndOnDrop<'a>(pub &'a AtomicBool);

impl Drop for EndOnDrop<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Tells the capture thread that its thread stopped with a panic.
pub(super) struct FaultOnPanic<'a>(pub &'a AtomicBool);

impl Drop for FaultOnPanic<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.store(true, Ordering::Release);
        }
    }
}

/// `crossbeam_utils::thread::scope` that gives a panic of `run` or of one
/// of its threads as an error.
pub(super) fn caught_scope<'env, R>(
    run: impl FnOnce(&crossbeam_utils::thread::Scope<'env>) -> R,
) -> std::thread::Result<R> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crossbeam_utils::thread::scope(run)
    }))
    .and_then(|result| result)
}
