//! The loop of the capture thread: it reads the frames of the camera and
//! gives them to the vision thread (docs/08 §1, FR-CAP-003).

use super::drop_log::DropLog;
use super::pipeline::{push_latest, session_us, Pipeline, PIPELINE_FAULT};
use super::{FrameSource, PipelineCounters};
use oosst_core::devices::damage::DamageMeter;
use std::{
    sync::{atomic::Ordering, Arc},
    thread::Thread,
    time::{Duration, Instant},
};

/// The longest wait for the vision thread before the first read.
const VISION_START: Duration = Duration::from_secs(1);

/// The frame numbers of one capture run (FR-CAP-003). They start with the
/// driver number of the first frame and always increase. The history ring
/// and its readers use them, so a driver that repeats a number or starts
/// again at 0 causes no lost sample. The driver number only shows how many
/// frames are missing.
#[derive(Default)]
pub(super) struct FrameNumbers {
    /// The driver number and the frame number of the last frame.
    last: Option<(u32, u64)>,
}

/// The number of one frame in its capture run.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct FrameNumber {
    pub number: u64,
    /// The count of missing frames before this frame, `None` when the
    /// driver number did not increase.
    pub missing: Option<u64>,
}

impl FrameNumbers {
    pub fn next(&mut self, driver: u32) -> FrameNumber {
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

/// Hands a captured frame to the vision thread. A live source drops the
/// oldest frame when the queue is full (A4). A lossless source (`replay`
/// and `record-raw --simulate`, FR-DATA-009) waits in steps of 1 ms until the queue has space, or until
/// `stop` returns true. Returns true when a frame was dropped (A10).
pub(super) fn hand_over<T>(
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

/// The end of the read loop.
pub(super) struct ReadEnd {
    pub result: Result<(), String>,
    /// The arrival of the last frame.
    pub last_arrival: Option<Instant>,
}

/// Reads the frames of `source` until no client uses the capture, the
/// camera is lost, or a thread of the pipeline stopped.
pub(super) fn run(
    pipeline: &Pipeline<'_>,
    source: &mut dyn FrameSource,
    frames: &tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    vision: &Thread,
) -> ReadEnd {
    let counters = &*pipeline.counters;
    let mut numbers = FrameNumbers::default();
    let mut rate = oosst_core::devices::rate::RateMeter::default();
    let mut overload = Overload::new(pipeline.id);
    let mut drop_log = DropLog::default();
    let mut last_arrival: Option<Instant> = None;
    let mut last_read: Option<Instant> = None;
    let unused = || frames.is_closed() && !counters.session_capture.load(Ordering::Acquire);
    // The first read waits for the vision thread, at most 1 s. Under a
    // full CPU load a new thread can start 100 ms late, and the frames
    // of this time would overflow the frame queue (`thread-start-priority`
    // design D5). The source keeps its frames until the first read.
    let wait_from = Instant::now();
    while !pipeline.vision_ready.load(Ordering::Acquire) && wait_from.elapsed() < VISION_START {
        std::thread::sleep(Duration::from_millis(1));
    }
    let result = loop {
        if unused() {
            break Ok(());
        }
        if pipeline.fault.load(Ordering::Acquire) {
            break Err(PIPELINE_FAULT.to_owned());
        }
        if counters.reopen.load(Ordering::Acquire) {
            break Ok(());
        }
        // The time outside `next_frame` since the last read (A10).
        let read_at = Instant::now();
        if let Some(last) = last_read {
            counters
                .max_read_gap_us
                .fetch_max(micros(read_at.duration_since(last)), Ordering::Relaxed);
        }
        let frame = match source.next_frame() {
            Ok(frame) => frame,
            Err(error) => break Err(error),
        };
        let read_done = Instant::now();
        if last_read.is_none() {
            let first = micros(read_done.duration_since(pipeline.started_at));
            counters
                .first_frame_us
                .store(first.max(1), Ordering::Relaxed);
        }
        last_read = Some(read_done);
        counters.note_read(read_done);
        if last_arrival.is_none() && pipeline.selected() {
            pipeline.settings.link.connected(pipeline.id);
        }
        last_arrival = Some(frame.arrived_at);
        // Delivered rate over the last 2 s (FR-CAP-012); no allocation.
        rate.push(session_us(pipeline.started_at, frame.arrived_at));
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
        let stop = || pipeline.fault.load(Ordering::Acquire) || unused();
        let captured = (read_done, number, frame);
        let dropped = hand_over(&pipeline.captured, captured, pipeline.lossless, stop);
        if dropped {
            counters.pipeline_drops.fetch_add(1, Ordering::Relaxed);
        }
        let t_us = session_us(pipeline.started_at, read_done);
        overload.push(counters, t_us, dropped);
        if let Some(report) = drop_log.push(counters, t_us, dropped) {
            tracing::warn!(
                camera = pipeline.id,
                lost = report.lost,
                lost_since_last_line = report.lost_since_last_line,
                processed = report.processed,
                with_target = report.with_target,
                processing_mean_us = report.mean_us,
                processing_max_us = report.max_us,
                preview_images = report.preview_images,
                "Camera frames lost: the image processing did not keep up"
            );
        }
        vision.unpark();
    };
    ReadEnd {
        result,
        last_arrival,
    }
}

/// Tells that this computer is too slow for the camera mode (FR-CAP-016).
pub(super) struct Overload<'a> {
    camera: &'a str,
    /// The meter of the damaged frames: the same span and the same limits.
    meter: DamageMeter,
    warn: bool,
}

impl<'a> Overload<'a> {
    pub fn new(camera: &'a str) -> Self {
        Self {
            camera,
            meter: DamageMeter::default(),
            warn: false,
        }
    }

    /// Counts one frame. Without a calibrated scale it does not count: the
    /// search for a disc of any size then needs much more time than the
    /// tracking in a session, so the result would be wrong for a session.
    pub fn push(&mut self, counters: &PipelineCounters, t_us: i64, dropped: bool) {
        let scale = counters.tracker_scale.load();
        if !scale
            .as_ref()
            .is_some_and(|scale| scale.px_per_mm.is_some())
        {
            self.meter = DamageMeter::default();
            self.warn = false;
            if counters.overload.load().is_some() {
                counters.overload.store(None);
            }
            return;
        }
        let Some(check) = self.meter.push(t_us, dropped) else {
            return;
        };
        counters.overload.store(Some(Arc::new(check)));
        // One log line for each change of the warning.
        if check.warn != self.warn {
            self.warn = check.warn;
            tracing::warn!(
                camera = self.camera,
                frames = check.frames,
                dropped = check.damaged,
                too_slow = check.warn,
                "Frames that this computer did not process"
            );
        }
    }
}

fn micros(time: Duration) -> u64 {
    u64::try_from(time.as_micros()).unwrap_or(u64::MAX)
}
