//! The camera pipeline (capture, vision worker and preview threads,
//! docs/08 §1) on every platform. The device calls go to the simulator in
//! simulator mode, else to the platform adapter (`v4l2.rs` on Linux).

use super::debug::{DebugItem, DebugOutput};
use super::decode_ahead;
use super::frame_time::frame_time;
use super::preview::{downscale_luma, PreviewLimits};
use super::{
    CameraCalibration, CameraCircleObservation, CameraSettingsStore, DetectionSnapshot,
    FrameSource, LatestLumaFrame,
};
use oosst_core::vision::quality::{QualityMeter, QualityUpdate};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tokio::sync::mpsc::error::TrySendError;

pub use super::native::{controls, enumerate, modes, presence, set_control, set_mode};

/// One JPEG frame: the simulator frame in simulator mode, else a frame of
/// the platform adapter.
fn preview_frame(id: &str, settings: &CameraSettingsStore) -> Result<Vec<u8>, String> {
    if let Some(simulator) = super::simulator_for(settings, id)? {
        simulator.wait_for_answer();
        return crate::sim::camera::preview_jpeg(simulator);
    }
    super::native::preview_frame(id, settings)
}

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

/// Full-frame search with the configured detector cascade (the same
/// detectors and settings as live tracking, so the radius recorded at
/// scale lock matches what the tracker measures).
pub fn detect_target(
    id: &str,
    settings: &CameraSettingsStore,
) -> Result<Option<CameraCircleObservation>, String> {
    let frame = match settings.active_frame_for(id)? {
        Some(frame) => frame,
        None => {
            let jpeg = preview_frame(id, settings)?;
            let luma = image::load_from_memory(&jpeg)
                .map_err(|error| format!("Could not decode camera frame: {error}"))?
                .into_luma8();
            std::sync::Arc::new(LatestLumaFrame {
                width: luma.width(),
                height: luma.height(),
                luma: luma.into_raw(),
                mjpeg: None,
                arrived_at: std::time::Instant::now(),
                at: std::time::Instant::now(),
                disc: None,
            })
        }
    };
    let luma = oosst_core::vision::LumaFrame::packed(frame.width, frame.height, &frame.luma)
        .ok_or("Camera frame has an unexpected size")?;
    let app = settings.tracking.app.load_full();
    let search = oosst_core::vision::search::FrameSearch::from_settings(&app);
    let found = oosst_core::vision::Detector::detect(
        &search.with(&build_detector(&app)),
        &luma,
        &luma.full_roi(),
        &oosst_core::vision::Hints::default(),
    );
    Ok(found.first().map(|circle| CameraCircleObservation {
        image_width: frame.width,
        image_height: frame.height,
        center_x_px: circle.u,
        center_y_px: circle.v,
        radius_px: circle.r,
        confidence: circle.confidence,
    }))
}

/// Measures the scale from one frame and stores it. A disc below the
/// tracking gate gives an error, and the stored scale does not change: the
/// tracker would reject the correct disc with a wrong scale (FR-CAL-004).
pub fn lock_scale(
    id: &str,
    target_id: &str,
    black_diameter_mm: f64,
    settings: &CameraSettingsStore,
) -> Result<CameraCalibration, String> {
    if !black_diameter_mm.is_finite() || black_diameter_mm <= 0.0 {
        return Err("Target black diameter must be positive".to_owned());
    }
    let observation = detect_target(id, settings)?.ok_or_else(|| {
        "No dark circular target found; adjust lighting, focus or the detection threshold"
            .to_owned()
    })?;
    let min_confidence = settings.tracking.app.load().gate.min_confidence;
    let calibration = measured_scale(&observation, target_id, black_diameter_mm, min_confidence)?;
    settings.save_calibration(id, calibration.clone())?;
    Ok(calibration)
}

/// The calibration that a found disc gives.
fn measured_scale(
    observation: &CameraCircleObservation,
    target_id: &str,
    black_diameter_mm: f64,
    min_confidence: f64,
) -> Result<CameraCalibration, String> {
    if observation.confidence < min_confidence {
        return Err(format!(
            "The scale did not change: the station is not sure that it sees the black disc \
             (confidence {:.2}, the limit is {min_confidence:.2}). Aim at the target, correct the \
             focus or the light, then lock the scale again",
            observation.confidence
        ));
    }
    let px_per_nominal_mm =
        oosst_core::scale_from_black_diameter(observation.radius_px, black_diameter_mm)
            .map_err(|error| format!("Scale lock failed: {error:?}"))?;
    Ok(CameraCalibration {
        target_id: target_id.to_owned(),
        px_per_nominal_mm,
        image_width: observation.image_width,
        image_height: observation.image_height,
        zero_x_mm: 0.0,
        zero_y_mm: 0.0,
        quality_warning: scale_quality_warning(observation, min_confidence),
        radius_px: Some(observation.radius_px),
        saved_unix_ms: Some(super::unix_ms_now()),
    })
}

pub fn set_zero(
    id: &str,
    target_id: &str,
    zero_x_mm: f64,
    zero_y_mm: f64,
    settings: &CameraSettingsStore,
) -> Result<CameraCalibration, String> {
    settings.save_zero(id, target_id, zero_x_mm, zero_y_mm)
}

pub fn capture_aim(
    id: &str,
    target_id: &str,
    settings: &CameraSettingsStore,
) -> Result<oosst_core::AimPosition, String> {
    let calibration = settings.aim_calibration(id, target_id).map_err(|error| {
        match settings.calibration_for(id, target_id) {
            Some(_) => error,
            None => "Lock the camera scale for this target first".to_owned(),
        }
    })?;
    let observation =
        detect_target(id, settings)?.ok_or_else(|| "No dark target circle detected".to_owned())?;
    let min_confidence = settings.tracking.app.load().gate.min_confidence;
    if observation.image_width != calibration.camera.image_width
        || observation.image_height != calibration.camera.image_height
    {
        return Err("Camera mode changed; lock the scale again".to_owned());
    }
    if observation.confidence < min_confidence {
        return Err(format!(
            "Target confidence {:.2} is below the {min_confidence:.2} tracking gate",
            observation.confidence
        ));
    }
    calibration
        .transform
        .raw_to_aim(observation.center_x_px, observation.center_y_px)
        .map_err(|error| format!("Camera calibration failed: {error:?}"))
}

/// The quality of a target detection: `low_confidence` (below
/// `gate.min_confidence`), `too_small` (NFR-ACC-003) or `ok`.
pub fn detection_quality(
    observation: &CameraCircleObservation,
    min_confidence: f64,
) -> &'static str {
    if observation.confidence < min_confidence {
        "low_confidence"
    } else if !oosst_core::vision::quality::in_setup_range(observation.radius_px * 2.0) {
        "too_small"
    } else {
        "ok"
    }
}

fn scale_quality_warning(
    observation: &CameraCircleObservation,
    min_confidence: f64,
) -> Option<String> {
    match detection_quality(observation, min_confidence) {
        "low_confidence" => Some(format!(
            "Detection confidence {:.2} is below the {min_confidence:.2} tracking gate",
            observation.confidence
        )),
        "too_small" => Some(format!(
            "Detected black disc is {:.0} px; at least {:.0} px is recommended",
            observation.radius_px * 2.0,
            oosst_core::vision::quality::MIN_DIAMETER_PX
        )),
        _ => None,
    }
}

/// The driver buffers of the capture stream (`camera.buffer_count`, applied
/// at the next open).
// Only the V4L2 adapter opens driver buffers.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(super) fn buffer_count(settings: &CameraSettingsStore) -> u32 {
    settings.tracking.app.load().camera.buffer_count
}

/// `camera.reapply_on_open` (FR-CAP-007): write the stored control values
/// when the device opens.
pub(super) fn reapply_on_open(settings: &CameraSettingsStore) -> bool {
    settings.tracking.app.load().camera.reapply_on_open
}

/// The JPEG quality of the preview (`preview.jpeg_quality`, apply `live`).
pub(super) fn preview_quality(settings: &CameraSettingsStore) -> u8 {
    u8::try_from(settings.tracking.app.load().preview.jpeg_quality).unwrap_or(70)
}

/// The preview JPEG of a frame of the pipeline. An MJPEG frame goes to the
/// client as the camera sent it when it is not wider than the client limit.
fn preview_jpeg(
    frame: &LatestLumaFrame,
    quality: u8,
    limits: PreviewLimits,
) -> Result<Vec<u8>, String> {
    match &frame.mjpeg {
        Some(mjpeg) if frame.width <= limits.max_width => Ok(mjpeg.clone()),
        _ => encode_limited_jpeg(&frame.luma, frame.width, frame.height, quality, limits),
    }
}

/// A preview JPEG of a luma frame, reduced to the client width limit
/// (`preview.max_width`).
fn encode_limited_jpeg(
    luma: &[u8],
    width: u32,
    height: u32,
    quality: u8,
    limits: PreviewLimits,
) -> Result<Vec<u8>, String> {
    let factor = limits.factor(width);
    if factor == 1 {
        return encode_luma_jpeg(luma, width, height, quality);
    }
    let (small, small_w, small_h) = downscale_luma(luma, width, height, factor);
    encode_luma_jpeg(&small, small_w, small_h, quality)
}

/// The preview JPEG of one raw frame: an MJPEG frame as it is, else the
/// luma plane encoded as JPEG.
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
pub(super) fn encode_preview_jpeg(
    frame: &[u8],
    geometry: &super::luma::FrameGeometry<'_>,
    quality: u8,
) -> Result<Vec<u8>, String> {
    if geometry.fourcc == "MJPG" {
        // The setup view and the scale lock use this frame, so a frame with
        // lost data is refused here too (FR-CAP-004).
        return super::luma::decode_luma(frame, geometry)
            .map(|_| frame.to_vec())
            .map_err(|error| format!("Camera returned an incomplete frame: {error}"));
    }
    let luma = super::luma::decode_luma(frame, geometry)?;
    encode_luma_jpeg(&luma, geometry.width, geometry.height, quality)
}

/// The longest wait for the first frame after the stream starts.
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
pub(super) const FIRST_FRAME_TIMEOUT: Duration = Duration::from_secs(2);

/// The longest wait for a frame after the first frame: four frame
/// periods, from 300 ms to 800 ms. A stall longer than this is a lost
/// camera, so the station detects a disconnect within 1 s (NFR-REL-003,
/// docs/21 Q-CAP-3).
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
pub(super) fn lost_timeout(period_us: i64) -> Duration {
    Duration::from_micros((period_us.max(1) as u64).saturating_mul(4))
        .clamp(Duration::from_millis(300), Duration::from_millis(800))
}

/// Nominal frame period of a camera mode, µs (1/30 s when the driver
/// reports a degenerate interval).
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
pub(super) fn nominal_period_us(mode: &super::CameraModeSetting) -> i64 {
    let period = 1_000_000.0 * f64::from(mode.interval_numerator)
        / f64::from(mode.interval_denominator.max(1));
    if period.is_finite() && period >= 1.0 {
        period.round() as i64
    } else {
        33_333
    }
}

/// The mode to open the camera in: the saved mode when the camera has it,
/// else the start mode of the `camera.*` keys (FR-CAP-002). A profile can
/// hold a mode that the camera does not have, for example of another camera.
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
pub(super) fn start_mode(
    id: &str,
    settings: &CameraSettingsStore,
) -> Result<super::CameraModeSetting, String> {
    let saved = settings.saved_modes(id);
    let report = super::native::modes(id, settings)?;
    let mode = super::mode_choice::start(&report, &saved, &settings.tracking.app.load().camera)
        .ok_or_else(|| "The camera reports no capture mode".to_owned())?;
    if let Some(wanted) = saved.first().filter(|wanted| **wanted != mode) {
        tracing::warn!(
            camera = id,
            saved = super::bandwidth::describe(wanted),
            used = super::bandwidth::describe(&mode),
            "The camera does not have the saved mode"
        );
    }
    Ok(mode)
}

pub(super) fn encode_luma_jpeg(
    luma: &[u8],
    width: u32,
    height: u32,
    quality: u8,
) -> Result<Vec<u8>, String> {
    oosst_codec::encode_luma(luma, width, height, quality)
        .map_err(|error| format!("Camera preview: {error}"))
}
#[cfg(test)]
mod tests {
    use super::{measured_scale, scale_quality_warning, CameraCircleObservation};
    use oosst_core::vision::flags;
    use std::sync::atomic::Ordering;

    #[test]
    fn nfr_acc_003_scale_lock_warns_only_about_a_small_disc() {
        let observation = |radius_px: f64, confidence: f64| CameraCircleObservation {
            image_width: 640,
            image_height: 480,
            center_x_px: 320.0,
            center_y_px: 240.0,
            radius_px,
            confidence,
        };
        assert_eq!(scale_quality_warning(&observation(50.0, 0.9), 0.5), None);
        assert_eq!(
            scale_quality_warning(&observation(20.0, 0.9), 0.5).as_deref(),
            Some("Detected black disc is 40 px; at least 60 px is recommended")
        );
        assert_eq!(
            scale_quality_warning(&observation(169.5, 0.9), 0.5),
            None,
            "more pixels are better: no upper limit"
        );
        assert!(scale_quality_warning(&observation(50.0, 0.4), 0.5)
            .is_some_and(|warning| warning.contains("confidence 0.40")));
        // The gate is the setting, not a fixed value.
        assert_eq!(scale_quality_warning(&observation(50.0, 0.4), 0.3), None);
    }

    /// FR-CAL-004: seen on 2026-12-24 with the simulated camera beside the
    /// target: a spot of 5.9 px with the confidence 0.00 replaced a good
    /// scale of 1.7 px/mm with 0.198 px/mm.
    #[test]
    fn fr_cal_004_an_uncertain_disc_does_not_lock_the_scale() {
        let observation = |radius_px: f64, confidence: f64| CameraCircleObservation {
            image_width: 640,
            image_height: 480,
            center_x_px: 320.0,
            center_y_px: 240.0,
            radius_px,
            confidence,
        };
        let lock = |radius_px, confidence| {
            measured_scale(&observation(radius_px, confidence), "t", 59.5, 0.5)
        };
        let error = lock(5.89, 0.0).expect_err("a spot");
        assert!(error.starts_with("The scale did not change"), "{error}");
        assert!(
            error.contains("confidence 0.00, the limit is 0.50"),
            "{error}"
        );
        assert!(lock(50.575, 0.49).is_err());
        let locked = lock(50.575, 0.5).expect("at the limit");
        assert!((locked.px_per_nominal_mm - 1.7).abs() < 1e-9);
        assert_eq!(locked.quality_warning, None);
        // A small disc is certain: it locks with the warning.
        assert!(lock(20.0, 0.9).expect("small").quality_warning.is_some());
    }

    /// A calibration from before `robust-detection` can hold the warning of
    /// the former upper limit. The station removes it and keeps the others.
    #[test]
    fn nfr_acc_003_the_former_warning_about_a_large_disc_goes_away() {
        let calibration = |radius_px: f64, warning: &str| super::super::CameraCalibration {
            target_id: "issf_10m_air_pistol".to_owned(),
            px_per_nominal_mm: 5.7,
            image_width: 640,
            image_height: 480,
            zero_x_mm: 0.0,
            zero_y_mm: 0.0,
            quality_warning: Some(warning.to_owned()),
            radius_px: Some(radius_px),
            saved_unix_ms: None,
        };
        let former = "px; 60-250 px is recommended";
        let mut settings = super::super::CameraSettings::default();
        settings.calibrations.extend([
            ("large".to_owned(), calibration(169.5, former)),
            ("small".to_owned(), calibration(20.0, former)),
            (
                "weak".to_owned(),
                calibration(169.5, "Detection confidence"),
            ),
        ]);
        settings.drop_former_size_warnings();
        let warning = |key: &str| settings.calibrations[key].quality_warning.is_some();
        assert_eq!(
            (warning("large"), warning("small"), warning("weak")),
            (false, true, true)
        );
    }

    #[test]
    fn fr_live_002_trace_settings_persist_and_reject_invalid_updates() {
        let mut store = settings_with_frame(std::time::Instant::now());
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        store.path = std::env::temp_dir().join(format!(
            "oosst-trace-settings-{}-{unique}.json",
            std::process::id()
        ));
        store
            .save_trace_settings(oosst_core::trace::TraceSettings {
                outside_hold_ms: 2000,
            })
            .expect("save");
        let before = std::fs::read(&store.path).expect("saved settings");
        let restored: super::super::CameraSettings =
            serde_json::from_slice(&before).expect("reload");
        assert_eq!(restored.trace.outside_hold_ms, 2000);
        assert!(store
            .save_trace_settings(oosst_core::trace::TraceSettings {
                outside_hold_ms: 99
            })
            .is_err());
        assert_eq!(
            std::fs::read(&store.path).expect("unchanged settings"),
            before
        );
        assert_eq!(store.snapshot().trace.outside_hold_ms, 2000);
        let legacy: super::super::CameraSettings =
            serde_json::from_str("{\"schema_version\":1}").expect("legacy defaults");
        assert_eq!(legacy.trace.outside_hold_ms, 1500);
        std::fs::remove_file(&store.path).expect("cleanup");
    }

    fn settings_folder(name: &str) -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("oosst-camera-{name}-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&folder).expect("folder");
        folder
    }

    #[test]
    fn nfr_rel_009_damaged_camera_settings_do_not_stop_the_next_save() {
        // A power cut can leave an empty file or a file with zeros.
        for damaged in [&b""[..], &[0; 64], b"{\"schema_version\":1,"] {
            let folder = settings_folder("damaged");
            let path = folder.join("station-settings.v1.json");
            std::fs::write(&path, damaged).expect("damaged file");
            let store = super::CameraSettingsStore::load_from(path.clone());
            assert!(store.load_error().is_some());
            assert_eq!(std::fs::read(&path).expect("file"), damaged);
            for outside_hold_ms in [2000, 2500] {
                store
                    .save_trace_settings(oosst_core::trace::TraceSettings { outside_hold_ms })
                    .expect("save");
            }
            let restored = super::CameraSettingsStore::load_from(path);
            assert_eq!(restored.load_error(), None);
            assert_eq!(restored.snapshot().trace.outside_hold_ms, 2500);
            let copy = folder.join("station-settings.v1.damaged.json");
            assert_eq!(std::fs::read(copy).expect("copy"), damaged);
            std::fs::remove_dir_all(folder).expect("cleanup");
        }
    }

    /// A4: the vision thread reads the settings while the disk is slow. A
    /// named pipe without a reader stands for a disk that does not answer.
    #[cfg(target_os = "linux")]
    #[test]
    fn nfr_rel_009_a_slow_save_does_not_stop_a_reader() {
        use std::sync::mpsc::channel;
        use std::time::Duration;
        let folder = settings_folder("slow");
        let path = folder.join("station-settings.v1.json");
        let pipe = path.with_extension("json.tmp");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.expect("mkfifo").success());
        let store = std::sync::Arc::new(super::CameraSettingsStore::load_from(path));
        let former = store.snapshot().trace.outside_hold_ms;
        let (saved, save_result) = channel();
        let writer = std::sync::Arc::clone(&store);
        let thread = std::thread::Builder::new().name("settings-save".to_owned());
        thread
            .spawn(move || {
                let trace = oosst_core::trace::TraceSettings {
                    outside_hold_ms: 2000,
                };
                let _ = saved.send(writer.save_trace_settings(trace));
            })
            .expect("thread");
        // The save now waits for the pipe.
        assert!(save_result
            .recv_timeout(Duration::from_millis(300))
            .is_err());
        let (read, value) = channel();
        let reader = std::sync::Arc::clone(&store);
        let thread = std::thread::Builder::new().name("settings-read".to_owned());
        thread
            .spawn(move || {
                let _ = read.send(reader.snapshot().trace.outside_hold_ms);
            })
            .expect("thread");
        let value = value.recv_timeout(Duration::from_secs(5));
        // A reader of the pipe ends the wait. The system cannot sync a
        // pipe, so the save fails and nothing changes.
        std::fs::read(&pipe).expect("pipe");
        let result = save_result.recv_timeout(Duration::from_secs(5));
        assert_eq!(value, Ok(former));
        assert!(result.expect("the save ends").is_err());
        assert_eq!(store.snapshot().trace.outside_hold_ms, former);
        std::fs::remove_dir_all(folder).expect("cleanup");
    }

    /// NFR-REL-009 "Equal settings": a save without a change does not write
    /// the file. Each write waits for the disk and wears an SD card.
    #[cfg(unix)]
    #[test]
    fn nfr_rel_009_equal_settings_are_not_written_again() {
        use std::os::unix::fs::MetadataExt;
        let folder = settings_folder("equal");
        let path = folder.join("station-settings.v1.json");
        let store = super::CameraSettingsStore::load_from(path.clone());
        let save = |outside_hold_ms| {
            let trace = oosst_core::trace::TraceSettings { outside_hold_ms };
            store.save_trace_settings(trace).expect("save");
            std::fs::metadata(&path).expect("file").ino()
        };
        let first = save(2000);
        assert_eq!(save(2000), first, "an equal value writes nothing");
        assert_ne!(save(1500), first, "a change replaces the file");
        std::fs::remove_file(&path).expect("remove");
        save(1500);
        std::fs::remove_dir_all(folder).expect("cleanup");
    }

    /// FR-DATA-009, A4, A10: a lossless source (a replay) and a slow vision
    /// thread lose no frame. A live source drops the oldest frame and
    /// counts it. A lossless source drops only when the capture stops.
    #[test]
    fn fr_data_009_lossless_source_waits_and_live_source_drops_the_oldest() {
        let queue = crossbeam_queue::ArrayQueue::new(3);
        let received = std::thread::scope(|scope| {
            let consumer = scope.spawn(|| {
                let mut got = Vec::new();
                while got.len() < 50 {
                    match queue.pop() {
                        Some(frame) => {
                            got.push(frame);
                            std::thread::sleep(std::time::Duration::from_millis(1));
                        }
                        None => std::thread::yield_now(),
                    }
                }
                got
            });
            let dropped = (0..50)
                .filter(|&frame| super::hand_over(&queue, frame, true, || false))
                .count();
            assert_eq!(dropped, 0);
            consumer.join().expect("consumer")
        });
        assert_eq!(received, (0..50).collect::<Vec<_>>());
        let live = crossbeam_queue::ArrayQueue::new(3);
        let dropped = (0..10)
            .filter(|&frame| super::hand_over(&live, frame, false, || false))
            .count();
        assert_eq!(dropped, 7);
        assert_eq!(
            std::iter::from_fn(|| live.pop()).collect::<Vec<_>>(),
            vec![7, 8, 9]
        );
        let full = crossbeam_queue::ArrayQueue::new(1);
        full.push(0).expect("space");
        assert!(super::hand_over(&full, 1, true, || true));
    }

    /// FR-TRK-001, A4, A10: at 250 fps and a 20 ms input loop, every
    /// sample reaches the actor in order, rejected ones without an aim
    /// point. When the loop falls behind by more than the history ring,
    /// the overwritten samples are counted.
    #[test]
    fn fr_trk_001_camera_samples_are_forwarded_at_250_fps_and_overruns_counted() {
        let store = super::super::CameraSettingsStore::with_test_frames(&[]);
        let (id, target) = ("synthetic-audio-camera", "issf_10m_air_pistol");
        let counters = store
            .performance
            .read()
            .expect("performance")
            .get(id)
            .expect("pipeline")
            .clone();
        let start = std::time::Instant::now();
        let write = |seq: u64| {
            let mut sample = super::super::valid_test_sample(seq, 48.0, 48.0, 20.0);
            if seq % 5 == 4 {
                sample.flags = flags::REJECTED | flags::REJ_JUMP;
            }
            counters.keep_released(super::super::TimedDetection {
                at: start + std::time::Duration::from_micros(seq * 4_000),
                vision_end: start + std::time::Duration::from_micros(seq * 4_000),
                sample,
                interpolated_join: seq.is_multiple_of(5) && seq > 0,
                width: 96,
                height: 96,
            });
        };
        let (mut last, mut forwarded) = (None, Vec::new());
        for seq in 0..250 {
            write(seq);
            if seq % 5 == 4 {
                let aims = store.live_aims_since(id, target, last, None);
                last = aims.latest;
                forwarded.extend(aims.samples);
            }
        }
        let seqs: Vec<u64> = forwarded.iter().map(|s| s.sample.seq).collect();
        assert_eq!(seqs, (0..250).collect::<Vec<_>>());
        for sample in &forwarded {
            let rejected = sample.sample.seq % 5 == 4;
            assert_eq!(sample.aim.is_none(), rejected);
            assert_eq!(sample.sample.flags & flags::REJ_JUMP != 0, rejected);
            assert_eq!(
                sample.interpolated_join,
                sample.sample.seq.is_multiple_of(5) && sample.sample.seq > 0
            );
        }
        assert_eq!(counters.forward_overruns.load(Ordering::Relaxed), 0);
        for seq in 250..850 {
            write(seq);
        }
        let aims = store.live_aims_since(id, target, last, None);
        assert_eq!(aims.samples.len(), 512);
        assert_eq!(counters.forward_overruns.load(Ordering::Relaxed), 600 - 512);
    }

    /// FR-TRK-001 "Late samples": large frames need 60 ms for their decode,
    /// and three decode threads release their samples in groups. The camera
    /// gives each frame, so the target is not lost.
    #[test]
    fn fr_trk_001_late_samples_are_no_stall_and_a_silent_camera_is_one() {
        let store = super::super::CameraSettingsStore::with_test_frames(&[]);
        let (id, target) = ("synthetic-audio-camera", "issf_10m_air_pistol");
        let counters = store.performance.read().expect("performance")[id].clone();
        let ms = std::time::Duration::from_millis;
        let start = std::time::Instant::now();
        let release = |seq: u64, released_ms: u64| {
            counters.keep_released(super::super::TimedDetection {
                at: start + ms(seq * 8),
                vision_end: start + ms(released_ms),
                sample: super::super::valid_test_sample(seq, 48.0, 48.0, 20.0),
                interpolated_join: false,
                width: 96,
                height: 96,
            });
        };
        let stalled = |now_ms: u64| {
            let aims = store.live_aims_since(id, target, None, None);
            assert_eq!(aims.gap_break.as_millis(), 116, "auto at 30 fps");
            store.stalled(&aims, None, start + ms(now_ms))
        };
        assert!(stalled(0), "no sample yet");
        // The newest frame is 192 ms old at its release.
        release(1, 200);
        assert!(!stalled(201));
        // The camera gives frames, and the next group comes after 150 ms.
        store.note_test_read(id, start + ms(345));
        assert!(!stalled(350));
        release(4, 350);
        assert!(!stalled(351));
        // The camera is silent for longer than the gap break.
        assert!(!stalled(462));
        assert!(stalled(468));
        // Frames without a sample for more than 1 s: the pipeline does not
        // work.
        store.note_test_read(id, start + ms(1_350));
        assert!(!stalled(1_350));
        store.note_test_read(id, start + ms(1_351));
        assert!(stalled(1_351));
    }

    /// FR-DATA-009 "Replay on a loaded computer", A15: the first poll of a
    /// session uses each sample of a replay, also when the replay is late.
    /// With a live source, it uses only the samples of the last gap-break
    /// interval.
    #[test]
    fn fr_data_009_a_late_replay_keeps_its_first_samples() {
        let (id, target) = ("synthetic-audio-camera", "issf_10m_air_pistol");
        let first_poll = |lossless: bool| {
            let store = super::super::CameraSettingsStore::with_test_frames(&[]);
            let counters = store.start_performance(id);
            counters.lossless.store(lossless, Ordering::Release);
            let late = std::time::Instant::now() - std::time::Duration::from_secs(5);
            for seq in 0..10 {
                counters.keep_released(super::super::TimedDetection {
                    at: late,
                    vision_end: late,
                    sample: super::super::valid_test_sample(seq, 48.0, 48.0, 20.0),
                    interpolated_join: false,
                    width: 96,
                    height: 96,
                });
            }
            store.live_aims_since(id, target, None, None).samples.len()
        };
        assert_eq!(first_poll(true), 10);
        assert_eq!(first_poll(false), 0);
    }

    /// FR-CAP-003 "Frame numbers of the station": a repeated driver number,
    /// a step back and the wrap of the 32-bit counter give a larger frame
    /// number, and only a jump forward counts missing frames.
    #[test]
    fn fr_cap_003_frame_numbers_always_increase() {
        let numbers = |driver: &[u32]| {
            let mut numbers = super::FrameNumbers::default();
            driver
                .iter()
                .map(|&driver| numbers.next(driver))
                .map(|frame| (frame.number, frame.missing))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            numbers(&[7, 8, 10, 10, 2, 3]),
            [
                (7, Some(0)),
                (8, Some(0)),
                (10, Some(1)),
                (11, None),
                (12, None),
                (13, Some(0))
            ]
        );
        let max = u64::from(u32::MAX);
        assert_eq!(
            numbers(&[u32::MAX, 0, 2]),
            [(max, Some(0)), (max + 1, Some(0)), (max + 3, Some(1))]
        );
    }

    /// FR-TRK-001, FR-CAP-008: after a new start of the capture, the reader
    /// gets each sample of the new run, also when the new frame numbers are
    /// near the last number of the former run.
    #[test]
    fn fr_trk_001_a_new_capture_run_loses_no_sample() {
        let store = super::super::CameraSettingsStore::with_test_frames(&[]);
        let (id, target) = ("synthetic-audio-camera", "issf_10m_air_pistol");
        let mut last = None;
        for seqs in [0..100_u64, 95..105, 0..3] {
            let counters = store.start_performance(id);
            for seq in seqs.clone() {
                let at = std::time::Instant::now();
                counters.keep_released(super::super::TimedDetection {
                    at,
                    vision_end: at,
                    sample: super::super::valid_test_sample(seq, 48.0, 48.0, 20.0),
                    interpolated_join: false,
                    width: 96,
                    height: 96,
                });
            }
            let aims = store.live_aims_since(id, target, last, None);
            last = aims.latest;
            let got: Vec<u64> = aims.samples.iter().map(|s| s.sample.seq).collect();
            assert_eq!(got, seqs.collect::<Vec<_>>());
            assert!(store
                .live_aims_since(id, target, last, None)
                .samples
                .is_empty());
        }
    }

    #[test]
    fn fr_shot_008_uses_bracketing_camera_history_and_rejects_lost_target() {
        let started = std::time::Instant::now() - std::time::Duration::from_secs(1);
        let settings = settings_with_frame(std::time::Instant::now());
        settings
            .settings
            .write()
            .expect("settings")
            .calibrations
            .insert(
                "not-a-connected-camera|test".to_owned(),
                super::CameraCalibration {
                    target_id: "test".to_owned(),
                    px_per_nominal_mm: 1.0,
                    image_width: 96,
                    image_height: 96,
                    zero_x_mm: 0.0,
                    zero_y_mm: 0.0,
                    quality_warning: None,
                    radius_px: None,
                    saved_unix_ms: None,
                },
            );
        let counters = settings
            .performance
            .read()
            .expect("performance")
            .get("not-a-connected-camera")
            .expect("pipeline")
            .clone();
        for index in 0..41 {
            counters.keep_released(super::super::TimedDetection {
                at: started + std::time::Duration::from_millis(index as u64 * 10),
                vision_end: started + std::time::Duration::from_millis(index as u64 * 10),
                sample: super::super::valid_test_sample(
                    index as u64,
                    47.5 + index as f64 - 30.0,
                    47.5,
                    20.0,
                ),
                interpolated_join: false,
                width: 96,
                height: 96,
            });
        }
        let at = |ms: u64| started + std::time::Duration::from_millis(ms);
        let trigger = |ms: u64| settings.aim_at("not-a-connected-camera", "test", at(ms));
        let aim = trigger(305).expect("interpolated");
        assert!((aim.aim.x_mm + 0.5).abs() < 0.001);
        assert!(!aim.pos_approx);
        // FR-SHOT-008: the bracketing frames 30 and 31, halfway.
        let interp = aim.interp.expect("interpolation record");
        assert_eq!((interp.seq_a, interp.seq_b, interp.weight), (30, 31, 0.5));
        // FR-CAL-013: a zero change after the shot and before its decision
        // is in the position, and the result has this zero.
        assert_eq!((aim.zero.x_mm, aim.zero.y_mm), (0.0, 0.0));
        let set_zero = |x_mm: f64| {
            let mut store = settings.settings.write().expect("settings");
            let calibration = store.calibrations.values_mut().next();
            calibration.expect("calibration").zero_x_mm = x_mm;
        };
        set_zero(4.0);
        let later = trigger(305).expect("interpolated");
        assert_eq!(later.zero.x_mm, 4.0);
        assert!((later.aim.x_mm - aim.aim.x_mm - 4.0).abs() < 1e-9);
        set_zero(0.0);
        let rejected = |index: usize| {
            let mut sample = super::super::valid_test_sample(index as u64, 0.0, 0.0, 20.0);
            sample.flags = 0;
            let detection = super::super::TimedDetection {
                at: at(index as u64 * 10),
                vision_end: at(index as u64 * 10),
                sample,
                interpolated_join: false,
                width: 96,
                height: 96,
            };
            let slot = counters.slot(index as u64);
            slot.store(Some(std::sync::Arc::new(detection)));
        };
        // Isolated rejected frames are gaps within `gap_break` (docs/09
        // §7), not failures: the shot still interpolates.
        for index in [12, 20, 25, 31] {
            rejected(index);
        }
        let aim = trigger(305).expect("bridged rejected frames");
        assert!((aim.aim.x_mm + 0.5).abs() < 0.001);
        // A gap longer than `gap_break` (auto 116 ms at 30 fps) inside the
        // 300 ms before the trigger fails the G4 aiming context.
        for index in 5..20 {
            rejected(index);
        }
        assert!(trigger(305)
            .expect_err("G4")
            .contains("continuous tracking"));
        let valid_until = |last: usize| {
            for (index, slot) in counters.history.iter().enumerate().take(41) {
                if index <= last {
                    slot.store(Some(std::sync::Arc::new(super::super::TimedDetection {
                        at: at(index as u64 * 10),
                        vision_end: at(index as u64 * 10),
                        sample: super::super::valid_test_sample(index as u64, 47.5, 47.5, 20.0),
                        interpolated_join: false,
                        width: 96,
                        height: 96,
                    })));
                } else {
                    rejected(index);
                }
            }
        };
        // Target lost at the trigger: the last valid sample is 145 ms
        // before it, beyond interp_max (83 ms at 30 fps).
        valid_until(25);
        assert!(trigger(395).expect_err("lost").contains("not visible"));
        // One-sided edge within interp_max: nearest sample, `pos_approx`.
        valid_until(33);
        let edge = trigger(360).expect("edge");
        assert!(edge.pos_approx);
        assert!(edge.aim.x_mm.abs() < 0.001);
        let interp = edge.interp.expect("interpolation record");
        assert_eq!((interp.seq_a, interp.seq_b, interp.weight), (33, 33, 0.0));
    }
    fn settings_with_frame(arrived_at: std::time::Instant) -> super::CameraSettingsStore {
        let settings = super::CameraSettingsStore {
            preview_slots: crate::camera::preview::Slots::default(),
            tracking: super::super::TrackingInputs::default(),
            link: crate::device_link::DeviceLink::default(),
            capture_starts: std::sync::Mutex::default(),
            path: std::path::PathBuf::new(),
            persist: true,
            simulator: None,
            settings: std::sync::RwLock::new(super::super::CameraSettings::default()),
            equipment: std::sync::RwLock::new(None),
            load_error: None,
            save: std::sync::Mutex::default(),
            damaged: crate::stored_file::Damaged::default(),
            performance: std::sync::RwLock::new(std::collections::BTreeMap::new()),
            versions: arc_swap::ArcSwap::default(),
            recorder: arc_swap::ArcSwapOption::empty(),
            images: std::sync::Arc::default(),
            replay_vision_delay_us: std::sync::atomic::AtomicU64::new(0),
            fallback_modes: std::sync::RwLock::default(),
            reapply_errors: std::sync::RwLock::default(),
            usb_limits: std::sync::RwLock::default(),
            test_source: std::sync::Mutex::new(None),
        };
        let mut luma = vec![220; 96 * 96];
        for row in 0..96 {
            for column in 0..96 {
                let dx = column as i32 - 48;
                let dy = row as i32 - 48;
                if dx * dx + dy * dy <= 400 {
                    luma[row * 96 + column] = 24;
                }
            }
        }
        settings
            .start_performance("not-a-connected-camera")
            .latest_frame
            .store(Some(std::sync::Arc::new(super::LatestLumaFrame {
                luma,
                mjpeg: None,
                width: 96,
                height: 96,
                arrived_at,
                at: arrived_at,
                disc: None,
            })));
        settings
    }

    /// A6, A10: a reader gets each sample after its position once, in
    /// sequence order. A frame without a sample is no loss. A sample that
    /// the vision thread overwrote before the read is counted.
    #[test]
    fn fr_trk_001_released_samples_are_read_from_the_position_of_the_reader() {
        let counters = super::super::PipelineCounters::default();
        let keep = |seq: u64| {
            let at = std::time::Instant::now();
            counters.keep_released(super::super::TimedDetection {
                at,
                vision_end: at,
                sample: super::super::valid_test_sample(seq, 48.0, 48.0, 20.0),
                interpolated_join: false,
                width: 96,
                height: 96,
            });
        };
        let read = |after: Option<u64>| {
            let released = counters.released_since(after);
            let seqs: Vec<u64> = released.samples.iter().map(|s| s.sample.seq).collect();
            (seqs, released.newest, released.overwritten)
        };
        assert_eq!(read(None), (vec![], None, 0));
        [0, 1, 4, 5].into_iter().for_each(keep);
        assert_eq!(read(None), (vec![0, 1, 4, 5], Some(5), 0));
        assert_eq!(read(Some(0)), (vec![1, 4, 5], Some(5), 0));
        assert_eq!(read(Some(5)), (vec![], Some(5), 0));
        // The ring holds 512 samples: 6 to 87 are gone, and the slots of the
        // frames 2 and 3 do not count as a loss.
        (6..600).for_each(keep);
        let (seqs, newest, overwritten) = read(Some(5));
        assert_eq!((seqs.len(), seqs[0], newest), (512, 88, Some(599)));
        assert_eq!(overwritten, 82);
        // The vision thread writes the sample 598 + 512 during the read.
        let at = std::time::Instant::now();
        let newer = super::super::TimedDetection {
            at,
            vision_end: at,
            sample: super::super::valid_test_sample(598 + 512, 48.0, 48.0, 20.0),
            interpolated_join: false,
            width: 96,
            height: 96,
        };
        let slot = counters.slot(598);
        slot.store(Some(std::sync::Arc::new(newer)));
        assert_eq!(read(Some(597)), (vec![599], Some(599), 1));
    }

    /// A10 (`drop-count-restart`): a new start of the pipeline sets
    /// `pipeline_drops` to zero, but the count since the station start
    /// keeps the drops of the earlier starts.
    #[test]
    fn nfr_rel_002_pipeline_drops_since_station_start_survive_a_restart() {
        use std::sync::atomic::Ordering;
        let settings = settings_with_frame(std::time::Instant::now());
        let id = "not-a-connected-camera";
        let drops = |count: u64| {
            settings.performance.read().expect("performance")[id]
                .pipeline_drops
                .fetch_add(count, Ordering::Relaxed);
        };
        let counts = || {
            let doc = settings.performance_for(id).expect("performance");
            (
                doc["pipeline_drops"].as_u64(),
                doc["pipeline_drops_since_station_start"].as_u64(),
            )
        };
        drops(4);
        assert_eq!(counts(), (Some(4), Some(4)));
        settings.start_performance(id);
        assert_eq!(counts(), (Some(0), Some(4)));
        drops(1);
        settings.start_performance(id);
        drops(2);
        assert_eq!(counts(), (Some(2), Some(7)));
        // Another camera has its own count.
        settings.start_performance("another-camera");
        assert_eq!(
            settings
                .performance_for("another-camera")
                .expect("performance")["pipeline_drops_since_station_start"],
            0
        );
    }

    #[test]
    fn fr_det_001_find_target_reuses_live_luma_without_opening_device() {
        let settings = settings_with_frame(std::time::Instant::now());
        let circle = super::detect_target("not-a-connected-camera", &settings)
            .expect("cached detection without device access")
            .expect("disk");
        assert!((circle.center_x_px - 48.0).abs() < 0.1);
        assert!((circle.radius_px - 20.0).abs() < 1.0);
        // With D1 alone and a fixed threshold below the disk level the
        // probe finds nothing: it uses the configured detector settings.
        // (The default cascade would fall back to D3, which needs no
        // threshold.)
        // A new frame: on a busy computer, the first probe can take longer
        // than the age limit of a frame.
        let settings = settings_with_frame(std::time::Instant::now());
        let fixed = oosst_core::settings::Settings::default()
            .apply_patch(
                &serde_json::json!({"detector": {"fusion": "single", "primary": "D1"}, "d1": {"threshold_mode": "fixed", "threshold": 20}}),
            )
            .expect("valid settings");
        settings.tracking.app.store(std::sync::Arc::new(fixed));
        assert!(super::detect_target("not-a-connected-camera", &settings)
            .expect("configured threshold applied")
            .is_none());
    }

    #[test]
    fn fr_set_004_fr_det_014_detection_snapshot_reports_the_chosen_methods_and_their_cost() {
        let mut luma = vec![220u8; 96 * 96];
        for row in 0..96i32 {
            for column in 0..96i32 {
                if (column - 48).pow(2) + (row - 48).pow(2) <= 400 {
                    luma[(row * 96 + column) as usize] = 24;
                }
            }
        }
        let frame = oosst_core::vision::LumaFrame::packed(96, 96, &luma).expect("frame");
        let app = oosst_core::settings::Settings::default()
            .apply_patch(&serde_json::json!({"detector": {"cascade_refine": false}}))
            .expect("valid settings");
        let detector = super::build_detector(&app);
        for _ in 0..4 {
            let out = detector.run(
                &frame,
                &frame.full_roi(),
                &oosst_core::vision::Hints::default(),
            );
            assert!(out.fused.is_some());
        }
        let json = super::DetectionSnapshot::of(&detector).to_json();
        assert_eq!(json["detector"]["cascade_refine"], false);
        assert_eq!(
            (json["calls"].as_u64(), json["fused"].as_u64()),
            (Some(4), Some(4))
        );
        let methods = &json["methods"];
        assert_eq!(methods["D1"]["runs"], 4);
        assert_eq!(methods["D1"]["used"], 4);
        assert!(methods["D1"]["mean_us"].as_f64().expect("timed") > 0.0);
        // D2 is switched off; D3 is not needed when D1 finds the disk.
        assert_eq!(
            (
                methods["D2"]["runs"].as_u64(),
                methods["D3"]["runs"].as_u64()
            ),
            (Some(0), Some(0))
        );
        assert_eq!(methods["D2"]["available"], true);
        // The live result of each method; D2 and D3 did not run.
        let last = &methods["D1"]["last"];
        assert_eq!(last["calls_ago"], 0);
        for (key, expected) in [("u", 48.0), ("v", 48.0), ("r", 20.0)] {
            let value = last["result"][key].as_f64().expect("result");
            assert!((value - expected).abs() < 0.5, "{key} {value}");
        }
        let confidence = last["result"]["confidence"].as_f64().expect("result");
        assert!(confidence > 0.0 && confidence <= 1.0);
        assert!(methods["D2"]["last"].is_null() && methods["D3"]["last"].is_null());
        // Only a change of the detection settings restarts the counters.
        let trace_only = app
            .apply_patch(&serde_json::json!({"trace": {"gap_break_ms": 80}}))
            .expect("valid settings");
        assert!(super::same_detection(&app, &trace_only));
        assert!(!super::same_detection(
            &app,
            &oosst_core::settings::Settings::default()
        ));
    }

    #[test]
    fn fr_set_004_fr_det_013_d2_and_d3_parameters_reach_the_station_detector() {
        // D2: the edge points of the refinement follow `d2.rays`.
        let edge_count = |patch: serde_json::Value| {
            let app = oosst_core::settings::Settings::default()
                .apply_patch(&patch)
                .expect("valid settings");
            let mut pixels = vec![220u8; 96 * 96];
            for row in 0..96i32 {
                for column in 0..96i32 {
                    if (column - 48).pow(2) + (row - 48).pow(2) <= 400 {
                        pixels[(row * 96 + column) as usize] = 24;
                    }
                }
            }
            let luma = oosst_core::vision::LumaFrame::packed(96, 96, &pixels).expect("frame");
            let detector = super::build_detector(&app);
            detector.request_debug(oosst_core::vision::debug::DebugRequest {
                edges: true,
                ..Default::default()
            });
            assert!(detector
                .run(
                    &luma,
                    &luma.full_roi(),
                    &oosst_core::vision::Hints::default()
                )
                .fused
                .is_some());
            let debug = detector.take_debug().expect("debug frame");
            debug.calls[0]
                .per_method
                .iter()
                .find(|method| method.method == oosst_core::vision::Method::D2)
                .map_or(0, |method| method.detail.edges.len())
        };
        assert!(edge_count(serde_json::json!({})) > 24);
        let few = edge_count(serde_json::json!({"d2": {"rays": 24}}));
        assert!((12..=24).contains(&few), "{few} edge points");

        // D3: the dark-interior contrast check follows `d3.min_contrast`.
        let d3_only = |patch: serde_json::Value| {
            let mut doc = serde_json::json!({"detector": {"fusion": "single", "primary": "D3"}});
            doc.as_object_mut()
                .expect("object")
                .extend(patch.as_object().expect("object").clone());
            std::sync::Arc::new(
                oosst_core::settings::Settings::default()
                    .apply_patch(&doc)
                    .expect("valid settings"),
            )
        };
        // Each probe gets a new frame: on a loaded host the first probe can
        // take so long that its frame is too old for the second one.
        let settings = settings_with_frame(std::time::Instant::now());
        settings.tracking.app.store(d3_only(serde_json::json!({})));
        assert!(super::detect_target("not-a-connected-camera", &settings)
            .expect("probe")
            .is_some());
        // The disk is 196 levels darker than its surround: a minimum
        // contrast of 255 rejects it.
        let settings = settings_with_frame(std::time::Instant::now());
        settings
            .tracking
            .app
            .store(d3_only(serde_json::json!({"d3": {"min_contrast": 255}})));
        assert!(super::detect_target("not-a-connected-camera", &settings)
            .expect("probe")
            .is_none());
    }

    #[test]
    fn fr_det_001_find_target_rejects_stale_live_frames_without_reopening() {
        let settings =
            settings_with_frame(std::time::Instant::now() - std::time::Duration::from_secs(1));
        let error = super::detect_target("not-a-connected-camera", &settings)
            .err()
            .expect("stale frame rejected");
        assert!(error.contains("falling behind"));
    }

    /// FR-CAL-004 "Target check with a slow camera": in weak light a camera with
    /// automatic exposure can deliver 5 fps. Its newest frame is then up to
    /// 200 ms old, and the station is not late.
    #[test]
    fn fr_cal_004_find_target_works_at_a_low_delivered_rate() {
        let arrived = std::time::Instant::now() - std::time::Duration::from_millis(220);
        let settings = settings_with_frame(arrived);
        let id = "not-a-connected-camera";
        let find = |delivered_fps: f64| {
            settings.performance.read().expect("performance")[id]
                .delivered_fps_bits
                .store(delivered_fps.to_bits(), Ordering::Relaxed);
            settings.active_frame_for(id).map(|frame| frame.is_some())
        };
        assert_eq!(find(5.0), Ok(true));
        assert!(find(30.0).expect_err("late").contains("falling behind"));
        assert!(find(f64::NAN).expect_err("late").contains("falling behind"));
    }

    /// FR-CAL-004 "Target check with a slow camera": a very low measured rate
    /// does not make an old frame acceptable. The limit is at most 1 s.
    #[test]
    fn fr_cal_004_find_target_refuses_an_old_frame_at_each_rate() {
        let arrived = std::time::Instant::now() - std::time::Duration::from_millis(1_500);
        let settings = settings_with_frame(arrived);
        let id = "not-a-connected-camera";
        for delivered_fps in [0.0, 0.01, 1.0, 5.0] {
            settings.performance.read().expect("performance")[id]
                .delivered_fps_bits
                .store(f64::to_bits(delivered_fps), Ordering::Relaxed);
            let error = settings.active_frame_for(id).err().expect("old frame");
            assert!(error.contains("falling behind"), "{delivered_fps} fps");
        }
    }

    use super::super::luma::decode_luma;
    use super::{advance_preview_deadline, encode_luma_jpeg, push_latest};
    use super::{encode_limited_jpeg, session_instant, session_us, PreviewLimits};
    use crate::camera::luma::FrameGeometry;
    use std::time::Duration;

    /// The interval of the schema default `preview.max_fps` 25.
    const FORTY_MS: Duration = Duration::from_millis(40);

    fn geometry(width: u32, height: u32, stride: u32, fourcc: &str) -> FrameGeometry<'_> {
        FrameGeometry {
            width,
            height,
            stride,
            fourcc,
            y16_bits: oosst_core::vision::luma::Y16_DEFAULT_BITS,
        }
    }

    #[test]
    fn fr_cap_003_full_rate_queue_drops_oldest_without_waiting() {
        let queue = crossbeam_queue::ArrayQueue::new(3);
        for sequence in 0..100 {
            assert_eq!(push_latest(&queue, sequence), sequence >= 3);
        }
        assert_eq!(queue.pop(), Some(97));
        assert_eq!(queue.pop(), Some(98));
        assert_eq!(queue.pop(), Some(99));
        assert_eq!(queue.pop(), None);
    }

    /// FR-CAP-003: after a delay of the capture, the driver delivers all its
    /// buffers at once, and the camera then delivers the next frame. The
    /// queue keeps them all for each value of `camera.buffer_count`.
    #[test]
    fn fr_cap_003_frame_queue_holds_a_burst_of_the_driver() {
        for buffers in 2..=8 {
            let queue = crossbeam_queue::ArrayQueue::new(super::frame_queue_len(buffers));
            for sequence in 0..=buffers {
                assert!(!push_latest(&queue, sequence), "{buffers}: {sequence}");
            }
            assert_eq!(queue.pop(), Some(0), "{buffers}");
        }
    }

    #[test]
    fn fr_cap_004_extracts_packed_luma_without_jpeg_roundtrip() {
        let yuyv = [12, 128, 34, 128, 0, 0, 56, 128, 78, 128, 0, 0];
        let uyvy = [128, 12, 128, 34, 0, 0, 128, 56, 128, 78, 0, 0];
        for (bytes, fourcc) in [(&yuyv, "YUYV"), (&uyvy, "UYVY")] {
            assert_eq!(
                decode_luma(bytes, &geometry(2, 2, 6, fourcc)).expect("luma"),
                [12, 34, 56, 78]
            );
            assert!(decode_luma(&bytes[..8], &geometry(2, 2, 6, fourcc)).is_err());
        }
    }

    #[test]
    fn fr_set_001_preview_jpeg_quality_follows_the_setting() {
        // A noisy 64×64 image: a lower quality gives a smaller file.
        let luma: Vec<u8> = (0..64 * 64_u32)
            .map(|i| ((i.wrapping_mul(2_654_435_761) >> 24) & 0xFF) as u8)
            .collect();
        let low = encode_luma_jpeg(&luma, 64, 64, 30).expect("low");
        let high = encode_luma_jpeg(&luma, 64, 64, 95).expect("high");
        assert!(low.len() < high.len(), "{} vs {}", low.len(), high.len());
        let store =
            super::super::CameraSettingsStore::with_audio_test_history(std::time::Instant::now());
        assert_eq!(super::preview_quality(&store), 70, "schema default");
        let mut settings = oosst_core::settings::Settings::default();
        settings.preview.jpeg_quality = 40;
        store.tracking.app.store(std::sync::Arc::new(settings));
        assert_eq!(super::preview_quality(&store), 40);
        // `camera.buffer_count` sets the V4L2 buffers of the next open.
        assert_eq!(super::buffer_count(&store), 4, "schema default");
        let mut settings = oosst_core::settings::Settings::default();
        settings.camera.buffer_count = 6;
        store.tracking.app.store(std::sync::Arc::new(settings));
        assert_eq!(super::buffer_count(&store), 6);
    }

    #[test]
    fn fr_cap_004_decodes_mjpeg_and_checks_frame_dimensions() {
        let jpeg = encode_luma_jpeg(&[64; 64], 8, 8, 70).expect("JPEG");
        let luma = decode_luma(&jpeg, &geometry(8, 8, 0, "MJPG")).expect("decoded luma");
        assert_eq!(luma.len(), 64);
        assert!(luma.iter().all(|value| value.abs_diff(64) <= 2));
        assert!(decode_luma(&jpeg, &geometry(16, 8, 0, "MJPG")).is_err());
        assert!(decode_luma(&jpeg[..10], &geometry(8, 8, 0, "MJPG")).is_err());
    }

    #[test]
    fn fr_cap_003_session_instants_and_times_round_trip() {
        let origin = std::time::Instant::now();
        let later = session_instant(origin, 1_500);
        assert_eq!(session_us(origin, later), 1_500);
        assert_eq!(session_us(later, origin), 0);
        assert_eq!(session_instant(later, -1_500), origin);
    }

    #[test]
    fn fr_cap_003_preview_cadence_does_not_halve_nearby_capture_rates() {
        for capture_fps in [30_u64, 100] {
            let mut deadline = Duration::ZERO;
            let mut previews = 0;
            for frame_index in 0..capture_fps * 10 {
                let captured_at = Duration::from_micros(frame_index * 1_000_000 / capture_fps);
                if captured_at >= deadline {
                    previews += 1;
                    deadline = advance_preview_deadline(deadline, captured_at, FORTY_MS);
                }
            }
            assert_eq!(previews, 250, "capture rate {capture_fps}");
        }
    }

    #[test]
    fn fr_set_001_preview_cadence_follows_the_client_max_fps() {
        let limits = PreviewLimits {
            max_fps: 10,
            max_width: 640,
        };
        let mut deadline = Duration::ZERO;
        let mut previews = 0;
        for frame_index in 0..1000_u64 {
            let captured_at = Duration::from_micros(frame_index * 10_000);
            if captured_at >= deadline {
                previews += 1;
                deadline = advance_preview_deadline(deadline, captured_at, limits.interval());
            }
        }
        assert_eq!(previews, 100, "10 s at 100 fps capture, 10 fps preview");
    }

    #[test]
    fn fr_set_001_preview_jpeg_respects_the_client_max_width() {
        let luma = vec![128_u8; 1280 * 960];
        let size = |jpeg: &[u8]| {
            let image = image::load_from_memory(jpeg).expect("jpeg");
            (image.width(), image.height())
        };
        let wide = PreviewLimits {
            max_fps: 25,
            max_width: 1920,
        };
        let narrow = PreviewLimits {
            max_fps: 25,
            max_width: 640,
        };
        let full = encode_limited_jpeg(&luma, 1280, 960, 70, wide).expect("full");
        assert_eq!(size(&full), (1280, 960));
        let small = encode_limited_jpeg(&luma, 1280, 960, 70, narrow).expect("small");
        assert_eq!(size(&small), (640, 480));
    }

    #[test]
    fn fr_cap_003_preview_cadence_resets_after_capture_stall() {
        let deadline = advance_preview_deadline(Duration::ZERO, Duration::from_secs(5), FORTY_MS);
        assert_eq!(deadline, Duration::from_millis(5040));
    }
}
