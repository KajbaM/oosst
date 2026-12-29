//! The camera pipeline (capture, vision worker and preview threads,
//! docs/08 §1) on every platform. The device calls go to the simulator in
//! simulator mode, else to the platform adapter (`v4l2.rs` on Linux).

use super::adapter::{buffer_count, reapply_on_open};
use super::debug::{DebugItem, DebugOutput};
use super::decode_ahead;
use super::frame_time::frame_time;
use super::jpeg::{preview_jpeg, preview_quality};
use super::preview::PreviewLimits;
use super::{CameraSettingsStore, DetectionSnapshot, FrameSource, LatestLumaFrame};
use oosst_core::vision::quality::{QualityMeter, QualityUpdate};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tokio::sync::mpsc::error::TrySendError;

pub use super::native::{controls, enumerate, modes, presence, set_control, set_mode};

/// The next preview time: `interval` (`preview.max_fps`) after the last
/// one, or after `captured_at` when the capture stalled.
fn advance_preview_deadline(
    deadline: Duration,
    captured_at: Duration,
    interval: Duration,
) -> Duration {
    let next = deadline + interval;
    if next <= captured_at {
        captured_at + interval
    } else {
        next
    }
}

/// The longest wait of the vision thread for a frame. A frame and the end of
/// the capture wake the thread at once.
const VISION_PARK: Duration = Duration::from_millis(20);

fn push_latest<T>(queue: &crossbeam_queue::ArrayQueue<T>, item: T) -> bool {
    queue.force_push(item).is_some()
}

/// The length of the frame queue between the capture and the vision thread:
/// all buffers of the driver (`camera.buffer_count`) plus two frames. After
/// a delay of the capture, the driver delivers all its buffers at once, and
/// this burst must not lose a frame (FR-CAP-003).
fn frame_queue_len(driver_buffers: u32) -> usize {
    driver_buffers as usize + 2
}

/// The frame numbers of one capture run (FR-CAP-003). They start with the
/// driver number of the first frame and always increase. The history ring
/// and its readers use them, so a driver that repeats a number or starts
/// again at 0 causes no lost sample. The driver number only shows how many
/// frames are missing.
#[derive(Default)]
struct FrameNumbers {
    /// The driver number and the frame number of the last frame.
    last: Option<(u32, u64)>,
}

/// The number of one frame in its capture run.
#[derive(Debug, PartialEq, Eq)]
struct FrameNumber {
    number: u64,
    /// The count of missing frames before this frame, `None` when the
    /// driver number did not increase.
    missing: Option<u64>,
}

impl FrameNumbers {
    fn next(&mut self, driver: u32) -> FrameNumber {
        let (number, missing) = match self.last {
            None => (u64::from(driver), Some(0)),
            Some((previous, number)) => {
                let distance = driver.wrapping_sub(previous);
                let missing = (1..u32::MAX / 2)
                    .contains(&distance)
                    .then(|| u64::from(distance - 1));
                (number + 1 + missing.unwrap_or(0), missing)
            }
        };
        self.last = Some((driver, number));
        FrameNumber { number, missing }
    }
}

/// The time that a session waits for the start of its camera. The open goes
/// on after it.
const START_LIMIT: Duration = Duration::from_secs(5);

/// The error of a capture that ended with a panic of one of its threads.
const PIPELINE_FAULT: &str = "The camera pipeline stopped after an internal error";

/// The bytes of a frame that stops the vision thread with a panic.
#[cfg(test)]
pub(super) const FAULT_FRAME: &[u8] = b"fault";

/// Ends the threads of a capture when the capture thread leaves its scope,
/// also with a panic. The scope waits for its threads.
struct EndOnDrop<'a>(&'a AtomicBool);

impl Drop for EndOnDrop<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Tells the capture thread that its thread stopped with a panic.
struct FaultOnPanic<'a>(&'a AtomicBool);

impl Drop for FaultOnPanic<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.store(true, Ordering::Release);
        }
    }
}

/// `crossbeam_utils::thread::scope` that gives a panic of `run` or of one
/// of its threads as an error.
fn caught_scope<'env, R>(
    run: impl FnOnce(&crossbeam_utils::thread::Scope<'env>) -> R,
) -> std::thread::Result<R> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crossbeam_utils::thread::scope(run)
    }))
    .and_then(|result| result)
}

/// Hands a captured frame to the vision thread. A live source drops the
/// oldest frame when the queue is full (A4). A lossless source (`replay`
/// and `record-raw --simulate`, FR-DATA-009) waits in steps of 1 ms until the queue has space, or until
/// `stop` returns true. Returns true when a frame was dropped (A10).
fn hand_over<T>(
    queue: &crossbeam_queue::ArrayQueue<T>,
    item: T,
    lossless: bool,
    stop: impl Fn() -> bool,
) -> bool {
    if !lossless {
        return push_latest(queue, item);
    }
    let mut item = item;
    loop {
        match queue.push(item) {
            Ok(()) => return false,
            Err(_) if stop() => return true,
            Err(back) => {
                item = back;
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

/// The station instant at `t_us` on the session clock that starts at
/// `origin` (A7).
fn session_instant(origin: std::time::Instant, t_us: i64) -> std::time::Instant {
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

/// Opens the device in its saved mode: the simulator camera in
/// simulator mode, else the V4L2 node.
fn open_source(id: &str, settings: &CameraSettingsStore) -> Result<Box<dyn FrameSource>, String> {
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

/// The configured detector fusion (docs/08 §5; default cascade: D1
/// detects, D2 refines, D3 when D1 finds nothing). Each method is timed
/// with the monotonic clock for the performance endpoint (FR-SET-004).
pub(super) fn build_detector(
    app: &oosst_core::settings::Settings,
) -> oosst_core::vision::fusion::FusedDetector {
    let base = std::time::Instant::now();
    oosst_core::vision::fusion::FusedDetector::new(
        app.detector.clone(),
        vec![
            Box::new(oosst_core::vision::live_d1::LiveD1::new(
                app.d1.clone(),
                None,
            )),
            Box::new(oosst_core::vision::d2::D2::from_settings(app)),
            Box::new(oosst_core::vision::d3::D3::from_settings(app)),
        ],
    )
    .with_clock(Box::new(move || {
        u64::try_from(base.elapsed().as_micros()).unwrap_or(u64::MAX)
    }))
}

/// Whether two settings documents configure the same detectors, so
/// detector work counters stay comparable across a rebuild.
fn same_detection(
    left: &oosst_core::settings::Settings,
    right: &oosst_core::settings::Settings,
) -> bool {
    left.detector == right.detector
        && left.d1 == right.d1
        && left.d2 == right.d2
        && left.d3 == right.d3
}

/// Tracker configuration from the app settings and, during a camera
/// session, the session target's calibration: the current version, else
/// the camera calibration (docs/10 §4.2).
fn tracker_config(
    settings: &CameraSettingsStore,
    device_id: &str,
    app: &oosst_core::settings::Settings,
    target_id: Option<&String>,
    period_us: i64,
    size: (u32, u32),
    measure_radius: bool,
) -> oosst_core::vision::TrackerConfig {
    // The scale lock measures the radius, so it does not hold it
    // (FR-CAL-004).
    let scale = settings
        .tracker_scale(
            device_id,
            target_id.map(String::as_str),
            size,
            measure_radius,
        )
        .with_limits(&app.d1, size.0);
    oosst_core::vision::TrackerConfig::from_settings(app, period_us, scale)
        .or_else(|error| {
            tracing::warn!(?error, "invalid tracking settings; using defaults");
            oosst_core::vision::TrackerConfig::from_settings(
                &oosst_core::settings::Settings::default(),
                period_us,
                scale,
            )
        })
        // Invariant: default settings with a positive period are valid
        // (nominal_period_us never returns < 1).
        .expect("default tracker configuration")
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
    // The session clock of the frames starts at `started_at` (A7).
    let driver_origin_us = source.driver_origin_us(started_at);
    // A replay source and the simulated camera in record mode drop no
    // frame (FR-DATA-009).
    let lossless = source.lossless();
    let running = AtomicBool::new(true);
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
    // The link state follows the camera that is selected at the time of the
    // report (FR-CAP-008): a client can select another one during a capture.
    let selected = || settings.is_selected(id);
    opened();
    // Each frame with the instant when this thread read it and its number.
    let captured = crossbeam_queue::ArrayQueue::<decode_ahead::Captured>::new(frame_queue_len(
        buffer_count(settings),
    ));
    let preview = crossbeam_queue::ArrayQueue::<std::sync::Arc<LatestLumaFrame>>::new(1);
    let debug = crossbeam_queue::ArrayQueue::<DebugItem>::new(super::debug::QUEUE_FRAMES);
    let demand = &settings.tracking.debug;
    // The scope of `crossbeam_utils`: its thread handle gives the Windows
    // handle that raises the priority of the vision thread before the
    // thread runs (`thread-start-priority`).
    // Set when the vision thread enters its loop (`thread-start-priority`
    // design D5).
    let vision_ready = AtomicBool::new(false);
    let fault = AtomicBool::new(false);
    let decode_shared = decode_ahead::Shared::new();
    let result = caught_scope(|scope| {
        let running = &running;
        let fault = &fault;
        let _end = EndOnDrop(running);
        let priority = std::sync::Arc::clone(&counters);
        let counters = counters.as_ref();
        let captured = &captured;
        let preview = &preview;
        let debug = &debug;
        let fourcc = &format.fourcc;
        let period_us = format.period_us;
        let vision_ready = &vision_ready;
        let decode_shared = &decode_shared;
        let vision = scope
            .builder()
            .name("cam-vision".to_owned())
            .spawn(move |scope| {
                let _fault = FaultOnPanic(fault);
                let raised = move || {
                    priority
                        .vision_priority_raised
                        .store(true, Ordering::Relaxed)
                };
                if crate::thread_priority::raise_and_tell(
                    crate::thread_priority::Class::High,
                    raised.clone(),
                ) {
                    raised();
                }
                let mut app = settings.tracking.app.load_full();
                let mut target = settings.tracking.target_id.load_full();
                let measure_radius = &settings.tracking.measure_radius;
                let mut measuring = measure_radius.load(Ordering::Acquire);
                // A new calibration version rebuilds the configuration
                // (FR-CAL-015). Only the `Arc` is compared (A4).
                let mut versions = settings.calibration_versions();
                let mut tracker = oosst_core::vision::Tracker::new(tracker_config(
                    settings,
                    id,
                    &app,
                    target.as_deref(),
                    period_us,
                    (format.width, format.height),
                    measuring,
                ));
                // The scale hints are visible in diagnostics (docs/10 §4.2).
                let mut scale = tracker.config().scale;
                counters
                    .tracker_scale
                    .store(Some(std::sync::Arc::new(scale)));
                let mut detector = build_detector(&app);
                let mut search = oosst_core::vision::search::FrameSearch::from_settings(&app);
                // The luma buffer of a frame is the buffer of an earlier
                // frame when no reader holds that frame (A4).
                let frame_format = decode_ahead::Format {
                    width: format.width,
                    height: format.height,
                    stride: format.stride,
                    fourcc,
                    period_us,
                };
                let processors = std::thread::available_parallelism().map_or(1, usize::from);
                let mut decoder =
                    decode_ahead::Decoder::new(decode_shared, frame_format, processors, |number| {
                        let helper = scope
                            .builder()
                            .name(format!("cam-decode-{number}"))
                            .spawn(move |_| {
                                let _fault = FaultOnPanic(fault);
                                crate::thread_priority::raise(crate::thread_priority::Class::High);
                                decode_shared.help(frame_format);
                            })
                            .inspect_err(|error| {
                                tracing::warn!(%error, "Could not start a decode thread");
                            })
                            .ok()?;
                        crate::thread_priority::raise_started(
                            &helper,
                            crate::thread_priority::Class::High,
                        );
                        Some(helper.thread().clone())
                    });
                // Frame means for the flicker check (FR-PAR-011). The report is
                // made every 25 frames; the mean uses every 8th pixel (A4).
                let mut flicker = oosst_core::vision::flicker::FlickerDetector::default();
                let mut flicker_frames = 0_u32;
                let mut quality_meter = QualityMeter::default();
                let mut damage = super::damage_log::DamageLog::new(id);
                vision_ready.store(true, Ordering::Release);
                while running.load(Ordering::Acquire)
                    || !captured.is_empty()
                    || decoder.has_frames()
                {
                    // A helper thread that stopped gives no frame back.
                    if fault.load(Ordering::Acquire) {
                        break;
                    }
                    // The capture thread wakes this thread with each frame.
                    let Some(decoded) = decoder.next(captured, app.camera.y16_bits) else {
                        std::thread::park_timeout(VISION_PARK);
                        continue;
                    };
                    let decode_ahead::Decoded {
                        number: sequence,
                        frame,
                        luma,
                        problem,
                        decode_us,
                        waited_us,
                    } = decoded;
                    counters
                        .max_queue_wait_us
                        .fetch_max(waited_us, Ordering::Relaxed);
                    // Test hook of `replay` and `record-raw --simulate`: a slow
                    // vision thread (FR-DATA-009, docs/19 §3.2). Only a
                    // lossless source reads it.
                    if lossless {
                        let delay_us = settings.replay_vision_delay_us();
                        if delay_us > 0 {
                            std::thread::sleep(Duration::from_micros(delay_us));
                        }
                    }
                    let processing_started_at = std::time::Instant::now();
                    let (now_app, now_target, now_measuring, now_versions) = (
                        settings.tracking.app.load_full(),
                        settings.tracking.target_id.load_full(),
                        measure_radius.load(Ordering::Acquire),
                        settings.calibration_versions(),
                    );
                    if !std::sync::Arc::ptr_eq(&now_app, &app)
                        || now_target != target
                        || now_measuring != measuring
                        || !std::sync::Arc::ptr_eq(&now_versions, &versions)
                    {
                        if !std::sync::Arc::ptr_eq(&now_app, &app) {
                            let kept = same_detection(&now_app, &app).then(|| detector.stats());
                            detector = build_detector(&now_app);
                            search =
                                oosst_core::vision::search::FrameSearch::from_settings(&now_app);
                            // Counters restart when the detection settings
                            // change, so they show the new choice's cost.
                            if let Some(stats) = kept {
                                detector.restore_stats(stats);
                            }
                        }
                        (app, target, measuring, versions) =
                            (now_app, now_target, now_measuring, now_versions);
                        tracker.set_config(tracker_config(
                            settings,
                            id,
                            &app,
                            target.as_deref(),
                            period_us,
                            (format.width, format.height),
                            measuring,
                        ));
                        if tracker.config().scale != scale {
                            scale = tracker.config().scale;
                            counters
                                .tracker_scale
                                .store(Some(std::sync::Arc::new(scale)));
                        }
                    }
                    damage.push(
                        counters,
                        session_us(started_at, frame.arrived_at),
                        &frame,
                        problem.as_deref(),
                    );
                    if problem.is_some() {
                        counters.decode_errors.fetch_add(1, Ordering::Relaxed);
                        decoder.give_back(luma);
                        continue;
                    }
                    let Some(luma_frame) =
                        oosst_core::vision::LumaFrame::packed(format.width, format.height, &luma)
                    else {
                        counters.decode_errors.fetch_add(1, Ordering::Relaxed);
                        decoder.give_back(luma);
                        continue;
                    };
                    // Mid-exposure driver time, else the arrival time with the
                    // fallback counted (FR-CAP-003).
                    let arrival_us = session_us(started_at, frame.arrived_at);
                    let time =
                        frame_time(frame.stamp, frame.exposure_us, driver_origin_us, arrival_us);
                    counters.count_frame_time(&time, arrival_us);
                    // `record-raw` (FR-DATA-009): a copy of the frame as captured
                    // goes to the bounded recorder queue. It never waits (A4),
                    // except in a lossless recording of the simulated camera.
                    if let Some(tap) = settings.recorder.load().as_ref() {
                        if let Some(pixel) = oosst_core::dataset::FrameFormat::from_fourcc(fourcc) {
                            tap.push_frame(
                                started_at,
                                oosst_core::dataset::FrameRecord {
                                    t_us: time.t_us,
                                    seq: sequence,
                                    width: format.width,
                                    height: format.height,
                                    format: pixel,
                                    exposure_us: frame.exposure_us.unwrap_or(0),
                                    bytes: frame.bytes.clone(),
                                },
                            );
                        }
                    }
                    if let Some(mean) = oosst_core::vision::flicker::subsampled_mean(
                        &luma,
                        format.width as usize,
                        format.height as usize,
                        8,
                    ) {
                        flicker.push(time.t_us, mean);
                        flicker_frames = flicker_frames.wrapping_add(1);
                        if flicker_frames.is_multiple_of(25) {
                            let report = flicker.report(app.ui.footer.flicker_warn_pct);
                            counters.flicker.store(report.map(std::sync::Arc::new));
                        }
                    }
                    // One atomic read; no debug work without a client mode
                    // (FR-DET-012, A4).
                    let debug_request = demand.request();
                    if let Some(request) = debug_request {
                        detector.request_debug(request);
                    }
                    // A full-frame search of a large frame uses a reduced
                    // image first (FR-DET-015).
                    let released = tracker.process(
                        &luma_frame,
                        time.t_us,
                        sequence,
                        &detector,
                        Some(&search.with(&detector)),
                    );
                    // Image quality of the circle in this frame (FR-CAL-003).
                    // Without the spike filter, the tracker holds no sample.
                    let circle = released
                        .held
                        .or_else(|| {
                            released
                                .iter()
                                .map(|item| item.sample)
                                .find(|sample| sample.seq == sequence && sample.is_valid())
                        })
                        .map(|sample| {
                            (
                                f64::from(sample.u_px),
                                f64::from(sample.v_px),
                                f64::from(sample.r_px),
                            )
                        });
                    match quality_meter.update(
                        &luma_frame,
                        time.t_us,
                        circle,
                        frame.exposure_us.map(f64::from),
                    ) {
                        QualityUpdate::Keep => {}
                        QualityUpdate::Lost => counters.image_quality.store(None),
                        QualityUpdate::New(quality) => counters
                            .image_quality
                            .store(Some(std::sync::Arc::new(quality))),
                    }
                    if let Some(frame) = debug_request.and_then(|_| detector.take_debug()) {
                        counters.debug.frames.fetch_add(1, Ordering::Relaxed);
                        let item = DebugItem {
                            seq: sequence,
                            t_us: time.t_us,
                            width: format.width,
                            height: format.height,
                            frame,
                        };
                        if push_latest(debug, item) {
                            counters.debug.dropped.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    let used_us = decode_us + processing_started_at.elapsed().as_micros() as u64;
                    counters.processing_us.fetch_add(used_us, Ordering::Relaxed);
                    decoder.record(used_us, captured.len());
                    counters
                        .decode_helpers
                        .store(decoder.helpers() as u64, Ordering::Relaxed);
                    counters.processed.fetch_add(1, Ordering::Relaxed);
                    // Released samples lag one frame (spike look-ahead). The
                    // sample time is the frame time of its own frame.
                    counters.record_released(
                        &released,
                        |t_us| session_instant(started_at, t_us),
                        (format.width, format.height),
                    );
                    settings.tracking.samples_ready.notify_one();
                    counters
                        .tracker
                        .store(Some(std::sync::Arc::new(*tracker.counters())));
                    counters
                        .detection
                        .store(Some(std::sync::Arc::new(DetectionSnapshot::of(&detector))));
                    counters
                        .last_driver_timestamp_us
                        .store(frame.stamp.map_or(0, |stamp| stamp.t_us), Ordering::Relaxed);
                    let latest = std::sync::Arc::new(LatestLumaFrame {
                        luma,
                        mjpeg: (fourcc == "MJPG").then_some(frame.bytes),
                        width: format.width,
                        height: format.height,
                        arrived_at: frame.arrived_at,
                        at: session_instant(started_at, time.t_us),
                        disc: disc_of(&released, sequence),
                    });
                    if push_latest(preview, std::sync::Arc::clone(&latest)) {
                        counters.preview_superseded.fetch_add(1, Ordering::Relaxed);
                    }
                    // Push the preview first: it releases the preview's
                    // reference to the earlier frame, so its buffer is free
                    // for the next frame more often.
                    if let Some(previous) = counters.latest_frame.swap(Some(latest)) {
                        if let Ok(previous) = std::sync::Arc::try_unwrap(previous) {
                            decoder.give_back(previous.luma);
                        }
                    }
                }
                // No frame comes after the last one, so its sample does not
                // wait for the look-ahead (docs/08 §6.2).
                let last = tracker.flush();
                if last.iter().next().is_some() {
                    counters.record_released(
                        &last,
                        |t_us| session_instant(started_at, t_us),
                        (format.width, format.height),
                    );
                    settings.tracking.samples_ready.notify_one();
                }
            });
        let preview_sender = frames.clone();
        // The preview thread also sends the debug data (FR-DET-012). It
        // runs while a preview client or a debug client is present.
        let preview_thread = scope
            .builder()
            .name("cam-preview".to_owned())
            .spawn(move |_| {
                let _fault = FaultOnPanic(fault);
                let mut next_preview_at = Duration::ZERO;
                let mut debug_output = DebugOutput::default();
                while running.load(Ordering::Acquire) {
                    let open = !preview_sender.is_closed();
                    if !open && demand.request().is_none() && debug.is_empty() {
                        std::thread::park_timeout(Duration::from_millis(40));
                        continue;
                    }
                    debug_output.collect(debug, &counters.debug);
                    let now = started_at.elapsed();
                    let ready = (open && !preview.is_empty()) || debug_output.has_pending();
                    if now < next_preview_at || !ready {
                        // Fewer polls before the next preview time. At 250 fps,
                        // the debug queue holds 16 ms: 5 ms cannot fill it.
                        let wait = next_preview_at.saturating_sub(now);
                        std::thread::park_timeout(
                            wait.clamp(Duration::from_millis(1), Duration::from_millis(5)),
                        );
                        continue;
                    }
                    debug_output.publish(now, demand, &counters.debug, |item| {
                        settings.calibrated_centres(id, item.width, item.height)
                    });
                    next_preview_at =
                        advance_preview_deadline(next_preview_at, now, limits.interval());
                    let Some(frame) = preview.pop().filter(|_| open) else {
                        continue;
                    };
                    match preview_jpeg(&frame, preview_quality(settings), limits) {
                        Ok(jpeg) => {
                            if preview_sender.try_send(Ok(jpeg)).is_ok() {
                                counters.preview_sent.fetch_add(1, Ordering::Relaxed);
                            } else {
                                counters.backpressure_drops.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        Err(_) => {
                            counters.preview_errors.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
            });
        let mut numbers = FrameNumbers::default();
        let mut rate = oosst_core::devices::rate::RateMeter::default();
        let mut last_arrival: Option<std::time::Instant> = None;
        let mut last_read: Option<std::time::Instant> = None;
        if let Ok(vision) = &vision {
            crate::thread_priority::raise_started(vision, crate::thread_priority::Class::High);
        }
        let started = vision.as_ref().and(preview_thread.as_ref()).map(|_| ());
        let capture_result = if let Err(error) = started {
            Err(format!("Could not start the camera threads: {error}"))
        } else {
            // The first read waits for the vision thread, at most 1 s. Under a
            // full CPU load a new thread can start 100 ms late, and the frames
            // of this time would overflow the frame queue (`thread-start-priority`
            // design D5). The source keeps its frames until the first read.
            let wait_from = std::time::Instant::now();
            while !vision_ready.load(Ordering::Acquire)
                && wait_from.elapsed() < Duration::from_secs(1)
            {
                std::thread::sleep(Duration::from_millis(1));
            }
            loop {
                if frames.is_closed() && !counters.session_capture.load(Ordering::Acquire) {
                    break Ok(());
                }
                if fault.load(Ordering::Acquire) {
                    break Err(PIPELINE_FAULT.to_owned());
                }
                if counters.reopen.load(Ordering::Acquire) {
                    break Ok(());
                }
                // The time outside `next_frame` since the last read (A10).
                let read_at = std::time::Instant::now();
                if let Some(last) = last_read {
                    let gap =
                        u64::try_from(read_at.duration_since(last).as_micros()).unwrap_or(u64::MAX);
                    counters.max_read_gap_us.fetch_max(gap, Ordering::Relaxed);
                }
                let frame = match source.next_frame() {
                    Ok(frame) => frame,
                    Err(error) => break Err(error),
                };
                let read_done = std::time::Instant::now();
                if last_read.is_none() {
                    let first = u64::try_from(read_done.duration_since(started_at).as_micros())
                        .unwrap_or(u64::MAX);
                    counters
                        .first_frame_us
                        .store(first.max(1), Ordering::Relaxed);
                }
                last_read = Some(read_done);
                counters.note_read(read_done);
                if last_arrival.is_none() && selected() {
                    settings.link.connected(id);
                }
                last_arrival = Some(frame.arrived_at);
                // Delivered rate over the last 2 s (FR-CAP-012); no allocation.
                rate.push(
                    i64::try_from(
                        frame
                            .arrived_at
                            .saturating_duration_since(started_at)
                            .as_micros(),
                    )
                    .unwrap_or(i64::MAX),
                );
                counters
                    .delivered_fps_bits
                    .store(rate.fps().unwrap_or(f64::NAN).to_bits(), Ordering::Relaxed);
                let FrameNumber { number, missing } = numbers.next(frame.sequence);
                match missing {
                    Some(missing) => counters.driver_gaps.fetch_add(missing, Ordering::Relaxed),
                    None => counters
                        .driver_sequence_anomalies
                        .fetch_add(1, Ordering::Relaxed),
                };
                counters.captured.fetch_add(1, Ordering::Relaxed);
                let stop = || {
                    fault.load(Ordering::Acquire)
                        || frames.is_closed() && !counters.session_capture.load(Ordering::Acquire)
                };
                if hand_over(captured, (read_done, number, frame), lossless, stop) {
                    counters.pipeline_drops.fetch_add(1, Ordering::Relaxed);
                }
                if let Ok(vision) = &vision {
                    vision.thread().unpark();
                }
            }
        };
        running.store(false, Ordering::Release);
        // The threads end at once and not after their wait.
        for thread in [&vision, &preview_thread].into_iter().flatten() {
            thread.thread().unpark();
        }
        match &capture_result {
            Err(error) => {
                counters
                    .error
                    .store(Some(std::sync::Arc::new(error.clone())));
                if selected() {
                    settings.link.lost(id, error, last_arrival);
                }
            }
            Ok(()) if selected() => settings.link.idle(),
            Ok(()) => {}
        }
        capture_result
    });
    // A panic of a pipeline thread must not leave the capture without an
    // end mark: the station then could not open the camera again. The panic
    // becomes the loss of the camera, which the session retries (FR-CAP-008).
    let result = match result {
        Ok(result) => result,
        Err(_) => {
            tracing::error!(camera = id, "{PIPELINE_FAULT}");
            // The frame of the fault and the frames that still waited (A10).
            let lost = counters
                .captured
                .load(Ordering::Relaxed)
                .saturating_sub(counters.processed.load(Ordering::Relaxed))
                .saturating_sub(counters.pipeline_drops.load(Ordering::Relaxed))
                .saturating_sub(counters.decode_errors.load(Ordering::Relaxed));
            counters.pipeline_drops.fetch_add(lost, Ordering::Relaxed);
            counters
                .error
                .store(Some(std::sync::Arc::new(PIPELINE_FAULT.to_owned())));
            if selected() && settings.link.status() != crate::device_link::LinkStatus::Lost {
                settings.link.lost(id, PIPELINE_FAULT, None);
            }
            Err(PIPELINE_FAULT.to_owned())
        }
    };
    // Close the device before the end mark: a preview client that shared
    // this capture then opens the device again (see the shared branch).
    drop(source);
    let elapsed_s = started_at.elapsed().as_secs_f64();
    counters
        .elapsed_us
        .store(started_at.elapsed().as_micros() as u64, Ordering::Release);
    let processed = counters.processed.load(Ordering::Relaxed);
    tracing::info!(
        camera = id,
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
    // The preview client of this capture keeps its stream over a mode
    // change (FR-CAP-002), also when a read failed at the same time. The
    // input loop opens the capture of a session.
    if counters.reopen.load(Ordering::Acquire) {
        return Ok(next_capture(&counters, frames));
    }
    result.map(|()| Next::End)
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

/// The disc centre of the frame `sequence`: the tracker holds its sample
/// for look-ahead, or released it at once.
fn disc_of(released: &oosst_core::vision::Released, sequence: u64) -> Option<(f64, f64)> {
    released
        .held
        .into_iter()
        .chain(released.iter().map(|item| item.sample))
        .find(|sample| sample.seq == sequence && sample.is_valid())
        .map(|sample| (f64::from(sample.u_px), f64::from(sample.v_px)))
}

#[cfg(test)]
mod tests;
