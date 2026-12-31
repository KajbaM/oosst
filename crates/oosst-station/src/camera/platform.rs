//! The camera pipeline (capture, vision worker and preview threads,
//! docs/08 §1) on every platform. The device calls go to the simulator in
//! simulator mode, else to the platform adapter (`v4l2.rs` on Linux).

use super::adapter::{buffer_count, reapply_on_open};
use super::jpeg::{preview_jpeg, preview_quality};
use super::pipeline::{
    caught_scope, frame_queue_len, EndOnDrop, FaultOnPanic, Pipeline, PIPELINE_FAULT,
};
use super::preview::PreviewLimits;
use super::{preview_loop, read_loop, vision_loop, CameraSettingsStore, FrameSource};
use crossbeam_queue::ArrayQueue;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tokio::sync::mpsc::error::TrySendError;

pub use super::native::{controls, enumerate, modes, presence, set_control, set_mode};

/// The time that a session waits for the start of its camera. The open goes
/// on after it.
const START_LIMIT: Duration = Duration::from_secs(5);

/// Opens the device in its saved mode: the simulator camera in
/// simulator mode, else the camera of the platform adapter.
pub(super) fn open_source(
    id: &str,
    settings: &CameraSettingsStore,
) -> Result<Box<dyn FrameSource>, String> {
    #[cfg(test)]
    if let Some(source) = settings.take_test_source() {
        return Ok(source);
    }
    if let Some(simulator) = super::simulator_for(settings, id)? {
        let mode = settings.mode_for(id).unwrap_or_else(|| simulator.mode());
        let source = crate::sim::camera::open(simulator, &mode)?;
        // The device forgets its values when it loses power (FR-CAP-007);
        // `camera.reapply_on_open` false keeps the device values.
        if reapply_on_open(settings) {
            simulator.set_reapply_errors(super::devices::reapply_simulated(simulator, settings));
        }
        return Ok(source);
    }
    super::native::open_source(id, settings)
}

pub fn stream_preview(
    id: &str,
    settings: &CameraSettingsStore,
    frames: tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    limits: PreviewLimits,
) -> Result<(), String> {
    stream_pipeline(id, settings, frames, false, None, limits)
}

pub fn ensure_session_capture(
    id: String,
    settings: std::sync::Arc<CameraSettingsStore>,
) -> Result<(), String> {
    if let Some(counters) = settings
        .performance
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&id)
        .cloned()
    {
        if counters.elapsed_us.load(Ordering::Acquire) == 0 {
            counters.session_capture.store(true, Ordering::Release);
            return Ok(());
        }
    }
    // An open of this camera still runs, for example after the time limit
    // below. It gives the capture; another thread would only wait for it.
    if matches!(
        settings.capture_start(&id).try_lock(),
        Err(std::sync::TryLockError::WouldBlock)
    ) {
        return Ok(());
    }
    let (ready, result) = std::sync::mpsc::sync_channel(1);
    let capture = std::thread::Builder::new()
        .name("cam-capture".to_owned())
        .spawn(move || {
            crate::thread_priority::raise(crate::thread_priority::Class::Critical);
            let (sender, receiver) = tokio::sync::mpsc::channel(2);
            drop(receiver);
            if let Err(error) = stream_pipeline(
                &id,
                &settings,
                sender,
                true,
                Some(&ready),
                PreviewLimits::default(),
            ) {
                let _ = ready.try_send(Err(error.clone()));
                // The device link logs the loss and each new reason. The
                // station tries again each second (docs/14 §10).
                tracing::debug!(camera=id, %error, "Session camera capture failed");
            }
        })
        .map_err(|error| format!("Could not start the camera pipeline: {error}"))?;
    crate::thread_priority::raise_started(&capture, crate::thread_priority::Class::Critical);
    drop(capture);
    result
        .recv_timeout(START_LIMIT)
        .map_err(|error| match error {
            std::sync::mpsc::RecvTimeoutError::Timeout => format!(
                "The camera did not start within {} s; the station waits for it",
                START_LIMIT.as_secs()
            ),
            std::sync::mpsc::RecvTimeoutError::Disconnected => PIPELINE_FAULT.to_owned(),
        })?
}

/// What a preview client does after a capture ended.
#[derive(Clone, Copy, PartialEq)]
enum Next {
    End,
    /// The capture ended while the client still reads: open it again.
    Reopen,
    /// As `Reopen`, but the capture belongs to a session.
    ReopenAfterSession,
}

/// The longest wait of a preview client for the session that opens its
/// capture again: one retry of the input loop (1 s) and the open.
const SESSION_REOPEN: Duration = Duration::from_secs(3);

/// Runs the capture of one client, or shares the running one, until the
/// client leaves. Each new capture starts with free buffers.
fn stream_pipeline(
    id: &str,
    settings: &CameraSettingsStore,
    frames: tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    session_capture: bool,
    ready: Option<&std::sync::mpsc::SyncSender<Result<(), String>>>,
    limits: PreviewLimits,
) -> Result<(), String> {
    let mut next = run_pipeline(id, settings, &frames, session_capture, ready, limits, true)?;
    while next != Next::End {
        let waits = next == Next::ReopenAfterSession;
        if waits {
            // The session opens its capture again (FR-CAP-002). A second
            // open of this client would only delay it.
            let deadline = std::time::Instant::now() + SESSION_REOPEN;
            while !settings.is_capturing(id)
                && !frames.is_closed()
                && std::time::Instant::now() < deadline
            {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        // A client that waited opens the camera, also without the session.
        next = run_pipeline(id, settings, &frames, false, None, limits, !waits)?;
    }
    Ok(())
}

fn run_pipeline(
    id: &str,
    settings: &CameraSettingsStore,
    frames: &tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    session_capture: bool,
    ready: Option<&std::sync::mpsc::SyncSender<Result<(), String>>>,
    limits: PreviewLimits,
    waits_for_session: bool,
) -> Result<Next, String> {
    let start = settings.capture_start(id);
    let starting = start
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // A client that left during the wait for the lock needs no camera.
    if !session_capture && frames.is_closed() {
        return Ok(Next::End);
    }
    let existing = settings
        .performance
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(id)
        .cloned();
    // A client that comes during a mode change waited for the lock above.
    // The thread of the session opens the camera again, as for the clients
    // of the capture that stopped.
    if waits_for_session
        && !session_capture
        && existing.as_ref().is_some_and(|counters| {
            counters.elapsed_us.load(Ordering::Acquire) != 0
                && next_capture(counters, frames) == Next::ReopenAfterSession
        })
    {
        return Ok(Next::ReopenAfterSession);
    }
    if let Some(counters) =
        existing.filter(|counters| counters.elapsed_us.load(Ordering::Acquire) == 0)
    {
        if session_capture {
            counters.session_capture.store(true, Ordering::Release);
            if let Some(ready) = ready {
                let _ = ready.send(Ok(()));
            }
            return Ok(Next::End);
        }
        drop(starting);
        let mut sent = None;
        while !frames.is_closed() && counters.elapsed_us.load(Ordering::Acquire) == 0 {
            if let Some(frame) = counters.latest_frame.load_full() {
                // A camera that is slower than the preview: each frame once.
                if frame.arrived_at.elapsed() <= counters.fresh_limit() && sent != Some(frame.at) {
                    sent = Some(frame.at);
                    match frames.try_reserve() {
                        Ok(place) => {
                            let quality = preview_quality(settings);
                            place.send(Ok(preview_jpeg(&frame, quality, limits)?));
                            // A client that shares the running capture counts in
                            // `preview_sent` too, so diagnostics show each preview
                            // frame (FR-COACH-002).
                            counters.preview_sent.fetch_add(1, Ordering::Relaxed);
                        }
                        // The client did not read the frames before (A10).
                        Err(TrySendError::Full(())) => {
                            counters.preview_skipped.fetch_add(1, Ordering::Relaxed);
                        }
                        // The client left.
                        Err(TrySendError::Closed(())) => {}
                    }
                }
            }
            std::thread::park_timeout(limits.interval());
        }
        // The capture that this client shared stopped (its owner left)
        // while this client still reads: this client starts the capture.
        return Ok(next_capture(&counters, frames));
    }
    if session_capture {
        return run_capture(id, settings, frames, true, limits, || {
            drop(starting);
            if let Some(ready) = ready {
                let _ = ready.send(Ok(()));
            }
        });
    }
    // The pool thread of a preview client keeps its priority. A session can
    // join this capture at any time (NFR-PERF-011), so the capture has its
    // own thread from the start.
    let (signal, opened) = std::sync::mpsc::channel::<()>();
    caught_scope(|scope| {
        let capture = scope
            .builder()
            .name("cam-capture".to_owned())
            .spawn(move |_| {
                crate::thread_priority::raise(crate::thread_priority::Class::Critical);
                run_capture(id, settings, frames, false, limits, || drop(signal))
            })
            .map_err(|error| format!("Could not start the camera pipeline: {error}"))?;
        crate::thread_priority::raise_started(&capture, crate::thread_priority::Class::Critical);
        // The signal ends when the capture has its counters, and also when
        // the open failed.
        let _ = opened.recv();
        drop(starting);
        capture
            .join()
            .unwrap_or_else(|_| Err(PIPELINE_FAULT.to_owned()))
    })
    .unwrap_or_else(|_| Err(PIPELINE_FAULT.to_owned()))
}

/// Opens the camera and runs its capture on this thread until the client
/// leaves and no session uses it. It calls `opened` when other clients can
/// share the capture.
fn run_capture(
    id: &str,
    settings: &CameraSettingsStore,
    frames: &tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    session_capture: bool,
    limits: PreviewLimits,
    opened: impl FnOnce(),
) -> Result<Next, String> {
    let mut source = open_source(id, settings)?;
    let format = source.format().clone();
    let started_at = std::time::Instant::now();
    let driver_origin_us = source.driver_origin_us(started_at);
    let lossless = source.lossless();
    let counters = settings.start_performance(id);
    counters
        .session_capture
        .store(session_capture, Ordering::Release);
    counters.lossless.store(lossless, Ordering::Release);
    counters
        .period_us
        .store(format.period_us, Ordering::Relaxed);
    // The counters are new, so the cell is empty.
    let _ = counters.format.set(format.clone());
    opened();
    let pipeline = Pipeline {
        id,
        settings,
        format,
        counters,
        started_at,
        driver_origin_us,
        lossless,
        captured: ArrayQueue::new(frame_queue_len(buffer_count(settings))),
        preview: ArrayQueue::new(1),
        debug: ArrayQueue::new(super::debug::QUEUE_FRAMES),
        decode: super::decode_ahead::Shared::new(),
        running: AtomicBool::new(true),
        vision_ready: AtomicBool::new(false),
        fault: AtomicBool::new(false),
    };
    let result = run_threads(&pipeline, source.as_mut(), frames, limits)
        .unwrap_or_else(|_| Err(record_fault(&pipeline)));
    // Close the device before the end mark: a preview client that shared
    // this capture then opens the device again (see the shared branch).
    drop(source);
    pipeline
        .counters
        .elapsed_us
        .store(started_at.elapsed().as_micros() as u64, Ordering::Release);
    log_end(&pipeline);
    // The preview client of this capture keeps its stream over a mode
    // change (FR-CAP-002), also when a read failed at the same time. The
    // input loop opens the capture of a session.
    if pipeline.counters.reopen.load(Ordering::Acquire) {
        return Ok(next_capture(&pipeline.counters, frames));
    }
    result.map(|()| Next::End)
}

/// Runs the threads of the capture. This thread reads the camera. A panic
/// of one of the threads is the outer error.
fn run_threads<'env>(
    pipeline: &'env Pipeline<'env>,
    source: &mut dyn FrameSource,
    frames: &tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    limits: PreviewLimits,
) -> std::thread::Result<Result<(), String>> {
    // The scope of `crossbeam_utils`: its thread handle gives the Windows
    // handle that raises the priority of the vision thread before the
    // thread runs (`thread-start-priority`).
    caught_scope(|scope| {
        let _end = EndOnDrop(&pipeline.running);
        let vision = scope
            .builder()
            .name("cam-vision".to_owned())
            .spawn(move |scope| {
                let _fault = FaultOnPanic(&pipeline.fault);
                vision_loop::run(pipeline, scope);
            });
        let preview_sender = frames.clone();
        let preview = scope
            .builder()
            .name("cam-preview".to_owned())
            .spawn(move |_| {
                let _fault = FaultOnPanic(&pipeline.fault);
                preview_loop::run(pipeline, &preview_sender, limits);
            });
        if let Ok(vision) = &vision {
            crate::thread_priority::raise_started(vision, crate::thread_priority::Class::High);
        }
        let ended = match (&vision, &preview) {
            (Ok(vision), Ok(_)) => read_loop::run(pipeline, source, frames, vision.thread()),
            (Err(error), _) | (_, Err(error)) => read_loop::ReadEnd {
                result: Err(format!("Could not start the camera threads: {error}")),
                last_arrival: None,
            },
        };
        pipeline.running.store(false, Ordering::Release);
        // The threads end at once and not after their wait.
        for thread in [&vision, &preview].into_iter().flatten() {
            thread.thread().unpark();
        }
        let link = &pipeline.settings.link;
        match &ended.result {
            Err(error) => {
                pipeline.store_error(error);
                if pipeline.selected() {
                    link.lost(pipeline.id, error, ended.last_arrival);
                }
            }
            Ok(()) if pipeline.selected() => link.idle(),
            Ok(()) => {}
        }
        ended.result
    })
}

/// Records the panic of a pipeline thread. The panic must not leave the
/// capture without an end mark: the station then could not open the camera
/// again. It becomes the loss of the camera, which the session retries
/// (FR-CAP-008).
fn record_fault(pipeline: &Pipeline<'_>) -> String {
    let (id, counters) = (pipeline.id, &pipeline.counters);
    tracing::error!(camera = id, "{PIPELINE_FAULT}");
    // The frame of the fault and the frames that still waited (A10).
    let lost = counters
        .captured
        .load(Ordering::Relaxed)
        .saturating_sub(counters.processed.load(Ordering::Relaxed))
        .saturating_sub(counters.pipeline_drops.load(Ordering::Relaxed))
        .saturating_sub(counters.decode_errors.load(Ordering::Relaxed));
    counters.pipeline_drops.fetch_add(lost, Ordering::Relaxed);
    pipeline.store_error(PIPELINE_FAULT);
    let link = &pipeline.settings.link;
    if pipeline.selected() && link.status() != crate::device_link::LinkStatus::Lost {
        link.lost(id, PIPELINE_FAULT, None);
    }
    PIPELINE_FAULT.to_owned()
}

/// Logs the counters of a capture that ended.
fn log_end(pipeline: &Pipeline<'_>) {
    let counters = &pipeline.counters;
    let elapsed_s = pipeline.started_at.elapsed().as_secs_f64();
    let processed = counters.processed.load(Ordering::Relaxed);
    tracing::info!(
        camera = pipeline.id,
        capture_fps = counters.captured.load(Ordering::Relaxed) as f64 / elapsed_s,
        processing_fps = processed as f64 / elapsed_s,
        preview_fps = counters.preview_sent.load(Ordering::Relaxed) as f64 / elapsed_s,
        processing_mean_us = counters.processing_us.load(Ordering::Relaxed) / processed.max(1),
        driver_gaps = counters.driver_gaps.load(Ordering::Relaxed),
        pipeline_drops = counters.pipeline_drops.load(Ordering::Relaxed),
        decode_errors = counters.decode_errors.load(Ordering::Relaxed),
        preview_superseded = counters.preview_superseded.load(Ordering::Relaxed),
        backpressure_drops = counters.backpressure_drops.load(Ordering::Relaxed),
        preview_skipped = counters.preview_skipped.load(Ordering::Relaxed),
        "Camera pipeline stopped"
    );
}

/// The next step of a preview client whose capture ended.
fn next_capture(
    counters: &super::PipelineCounters,
    frames: &tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
) -> Next {
    if frames.is_closed() {
        Next::End
    } else if counters.reopen.load(Ordering::Acquire)
        && counters.session_capture.load(Ordering::Acquire)
    {
        Next::ReopenAfterSession
    } else {
        Next::Reopen
    }
}

#[cfg(test)]
mod tests;
