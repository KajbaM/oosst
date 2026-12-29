use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering},
        Arc, Mutex, RwLock,
    },
    time::Instant,
};

mod aim;
pub(crate) mod bandwidth;
pub(crate) mod check_images;
pub(crate) mod controls;
mod damage_log;
pub(crate) mod debug;
mod decode_ahead;
mod devices;
pub(crate) mod frame_time;
mod live_mode;
mod luma;
// Only the V4L2 and the Media Foundation adapters open a camera without a
// saved mode.
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
pub(crate) mod mode_choice;
// The pure model of the Media Foundation adapter (windows-support design
// 2). The Windows adapter uses it; the Linux tests cover it.
#[cfg(any(windows, test))]
pub(crate) mod mf_model;
#[cfg(any(windows, test))]
pub(crate) mod mf_stream;
// The Windows adapter uses the id format and the identity match of the
// V4L2 adapter (docs/21 Q-CAP-1).
#[cfg(any(target_os = "linux", windows, test))]
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
mod nodes;
pub(crate) mod preview;
mod radius_tail;
mod source;
#[cfg(target_os = "linux")]
pub(crate) mod sysfs;

pub use aim::{with_camera, CalibrationVersion, CalibrationVersions};
#[cfg(test)]
pub use devices::set_mode;
use devices::simulator_for;
pub use devices::{controls, enumerate, modes, read_controls, reapply, set_control};
pub use live_mode::change_mode;
pub use source::{FrameSource, RawFrame, SourceFormat};

struct LatestLumaFrame {
    luma: Vec<u8>,
    /// The frame as the camera sent it, in an MJPEG mode. A preview client
    /// gets it without a new encoding.
    mjpeg: Option<Vec<u8>>,
    width: u32,
    height: u32,
    arrived_at: Instant,
    /// Mid-exposure time (A7).
    at: Instant,
    /// The disc centre in this frame, raw pixels, when the tracker accepted
    /// one. The hole detection uses it (FR-CAL-013).
    disc: Option<(f64, f64)>,
}

/// The newest camera frame with its disc, for the hole detection
/// (FR-CAL-013). It shares the frame with the camera pipeline.
pub(crate) struct NewestFrame(Arc<LatestLumaFrame>);

impl NewestFrame {
    pub(crate) fn captured_at(&self) -> Instant {
        self.0.at
    }

    /// The frame, when the tracker found the disc in it.
    pub(crate) fn disc_frame(&self) -> Option<crate::hole_watch::DiscFrame<'_>> {
        let (u_px, v_px) = self.0.disc?;
        let frame = &self.0;
        Some(crate::hole_watch::DiscFrame {
            luma: oosst_core::vision::LumaFrame::packed(frame.width, frame.height, &frame.luma)?,
            at: frame.at,
            u_px,
            v_px,
        })
    }
}

/// The bin width of the arrival latency histogram, µs.
pub(crate) const ARRIVAL_BIN_US: u64 = 500;
/// Bins of 0.5 ms; the last bin holds 31.5 ms and more.
pub(crate) const ARRIVAL_BINS: usize = 64;

/// A lock-free histogram of the frame arrival latency (FR-CAP-003). The
/// vision thread records into it without a lock or an allocation (A4).
struct ArrivalHistogram {
    bins: [AtomicU64; ARRIVAL_BINS],
}

impl Default for ArrivalHistogram {
    fn default() -> Self {
        Self {
            bins: std::array::from_fn(|_| AtomicU64::new(0)),
        }
    }
}

impl ArrivalHistogram {
    /// Records one latency; a negative latency goes to the first bin.
    fn record(&self, latency_us: i64) {
        let bin = usize::try_from(latency_us.max(0) as u64 / ARRIVAL_BIN_US).unwrap_or(usize::MAX);
        self.bins[bin.min(ARRIVAL_BINS - 1)].fetch_add(1, Ordering::Relaxed);
    }

    fn counts(&self) -> Vec<u64> {
        self.bins
            .iter()
            .map(|bin| bin.load(Ordering::Relaxed))
            .collect()
    }
}

struct PipelineCounters {
    session_capture: AtomicBool,
    /// The source gives each frame without a drop: a replay or `record-raw`
    /// (FR-DATA-009). Its frames can be late on a loaded computer.
    lossless: AtomicBool,
    /// The capture stops and starts again, for a new mode (FR-CAP-002).
    reopen: AtomicBool,
    /// The format of the open camera.
    format: std::sync::OnceLock<SourceFormat>,
    /// The last released samples; the sample `seq` is in the slot
    /// `seq % len`.
    history: Vec<arc_swap::ArcSwapOption<TimedDetection>>,
    /// The number of the newest released sample + 1; 0 before the first
    /// one. The vision thread writes it after the slot of the sample.
    released_end: AtomicU64,
    /// The valid sample that the tracker holds for look-ahead after the
    /// newest frame (FR-DET-009, docs/08 §6.2), if any.
    held: arc_swap::ArcSwapOption<TimedDetection>,
    latest_frame: arc_swap::ArcSwapOption<LatestLumaFrame>,
    started_at: Instant,
    elapsed_us: AtomicU64,
    captured: AtomicU64,
    processed: AtomicU64,
    detected: AtomicU64,
    driver_gaps: AtomicU64,
    /// Frames whose driver number did not increase (a repeat or a new start
    /// of the driver count). The station keeps these frames (A10).
    driver_sequence_anomalies: AtomicU64,
    pipeline_drops: AtomicU64,
    /// The pipeline drops of the earlier starts of the pipeline of this
    /// camera since the station started (A10, `drop-count-restart`). A new
    /// start sets the other counters to zero; this count keeps the drops.
    pipeline_drops_before: AtomicU64,
    /// The number of this capture run. It is different for each start of a
    /// capture, also on another camera.
    run: u64,
    decode_errors: AtomicU64,
    /// The damaged frames of the last measurement, and why the station
    /// refused the last one (FR-CAP-013).
    damage: arc_swap::ArcSwapOption<damage_log::DamageReport>,
    preview_superseded: AtomicU64,
    preview_sent: AtomicU64,
    /// Preview frames that a client of the running capture did not get,
    /// because it read too slowly (A10). The camera lost no frame, so `drops`
    /// of the `perf` message does not have this count.
    preview_skipped: AtomicU64,
    preview_errors: AtomicU64,
    backpressure_drops: AtomicU64,
    processing_us: AtomicU64,
    /// The helper threads that decode frames now (NFR-PERF-018).
    decode_helpers: AtomicU64,
    last_processed_sequence: AtomicU64,
    last_driver_timestamp_us: AtomicI64,
    /// Frames timed by the arrival time: no usable driver timestamp
    /// (FR-CAP-003, A10).
    timestamp_fallbacks: AtomicU64,
    /// Frames timed by the driver timestamp without the mid-exposure
    /// correction: the exposure time is not known (FR-CAP-003, A10).
    exposure_unknown: AtomicU64,
    /// Arrival time minus frame time of the frames with a driver time
    /// (FR-CAP-003): cumulative counts per bin.
    arrival_latency: ArrivalHistogram,
    /// Latest tracker counters (gating, spikes, drops), for diagnostics.
    tracker: arc_swap::ArcSwapOption<oosst_core::vision::TrackerCounters>,
    /// The scale hints of the current tracker configuration: expected
    /// radius and radius gate (docs/10 §4.2), for diagnostics.
    tracker_scale: arc_swap::ArcSwapOption<oosst_core::vision::ScaleHints>,
    /// Latest per-method detector work counters (FR-SET-004), copied from
    /// the vision worker's detector after each frame.
    detection: arc_swap::ArcSwapOption<DetectionSnapshot>,
    /// Latest light modulation report of the vision worker (FR-PAR-011).
    pub(crate) flicker: arc_swap::ArcSwapOption<oosst_core::vision::flicker::FlickerReport>,
    /// Latest image-quality metrics of the tracked circle (FR-CAL-003).
    /// `None` before a detection and after a lost target.
    pub(crate) image_quality: arc_swap::ArcSwapOption<oosst_core::vision::quality::ImageQuality>,
    /// Nominal frame period of the opened mode, µs (0 before the open).
    period_us: AtomicI64,
    /// Delivered frames per second over the last 2 s (FR-CAP-012), as
    /// `f64` bits; NaN until the window spans 1 s.
    delivered_fps_bits: AtomicU64,
    /// Why the capture stopped, when it stopped with an error.
    error: arc_swap::ArcSwapOption<String>,
    /// Samples that the vision thread overwrote in the history ring before
    /// the input loop forwarded them to the session actor (A10).
    forward_overruns: AtomicU64,
    /// Time from the device open to the first frame, µs (0 before it).
    first_frame_us: AtomicU64,
    /// Time from the device open to the newest frame read, µs (0 before the
    /// first one). The stall check uses it (docs/08 §7).
    last_read_us: AtomicU64,
    /// Longest time between two frame reads of the capture thread, µs. A
    /// long pause makes the driver drop frames (A10).
    max_read_gap_us: AtomicU64,
    /// Longest wait of a frame in the queue before the vision thread, µs
    /// (A10). It shows a vision thread that did not get CPU time.
    max_queue_wait_us: AtomicU64,
    /// The vision thread runs at the raised priority (NFR-PERF-011).
    vision_priority_raised: std::sync::atomic::AtomicBool,
    /// Debug channel counters (FR-DET-012).
    debug: debug::DebugCounters,
    /// The measured disc radius of the last 10 s (FR-DET-014).
    radius: radius_tail::RadiusTail,
}

/// The vision worker's detector settings and work counters since those
/// settings last changed (docs/08 §5, docs/17 performance endpoint).
struct DetectionSnapshot {
    settings: oosst_core::settings::DetectorSettings,
    stats: oosst_core::vision::fusion::FusionStats,
    /// Methods the station built a detector for (D1–D3).
    available: [bool; 3],
    /// The newest run of each method (FR-DET-014).
    last: [Option<oosst_core::vision::fusion::LastRun>; 3],
}

const DETECTION_METHODS: [(&str, oosst_core::vision::Method); 3] = [
    ("D1", oosst_core::vision::Method::D1),
    ("D2", oosst_core::vision::Method::D2),
    ("D3", oosst_core::vision::Method::D3),
];

impl DetectionSnapshot {
    fn of(detector: &oosst_core::vision::fusion::FusedDetector) -> Self {
        Self {
            settings: detector.settings().clone(),
            stats: detector.stats(),
            available: DETECTION_METHODS.map(|(_, method)| detector.has(method)),
            last: DETECTION_METHODS.map(|(_, method)| detector.last_run(method)),
        }
    }

    fn to_json(&self) -> Value {
        let methods: serde_json::Map<String, Value> = DETECTION_METHODS
            .iter()
            .zip(self.available)
            .zip(self.last)
            .map(|(((name, method), available), last)| {
                let m = self.stats.method(*method);
                (
                    (*name).to_owned(),
                    serde_json::json!({
                        "available": available,
                        "runs": m.runs,
                        "found": m.found,
                        "used": m.used,
                        "mean_us": m.mean_us(),
                        "unavailable": m.unavailable,
                        "last": last.map(|run| serde_json::json!({
                            "calls_ago": run.calls_ago,
                            "result": run.best.map(|c| serde_json::json!({
                                "u": c.u,
                                "v": c.v,
                                "r": c.r,
                                "confidence": c.confidence,
                            })),
                        })),
                    }),
                )
            })
            .collect();
        let calls = self.stats.calls;
        serde_json::json!({
            "detector": self.settings,
            "calls": calls,
            "fused": self.stats.fused,
            "mean_us": if calls == 0 { 0.0 } else { self.stats.busy_us as f64 / calls as f64 },
            "methods": methods,
        })
    }
}

impl Default for PipelineCounters {
    fn default() -> Self {
        Self {
            session_capture: AtomicBool::new(false),
            lossless: AtomicBool::new(false),
            reopen: AtomicBool::new(false),
            format: std::sync::OnceLock::new(),
            history: (0..512).map(|_| arc_swap::ArcSwapOption::empty()).collect(),
            released_end: AtomicU64::new(0),
            held: arc_swap::ArcSwapOption::empty(),
            tracker_scale: arc_swap::ArcSwapOption::empty(),
            latest_frame: arc_swap::ArcSwapOption::empty(),
            started_at: Instant::now(),
            elapsed_us: AtomicU64::new(0),
            captured: AtomicU64::new(0),
            processed: AtomicU64::new(0),
            detected: AtomicU64::new(0),
            driver_gaps: AtomicU64::new(0),
            driver_sequence_anomalies: AtomicU64::new(0),
            pipeline_drops: AtomicU64::new(0),
            pipeline_drops_before: AtomicU64::new(0),
            run: 0,
            decode_errors: AtomicU64::new(0),
            damage: arc_swap::ArcSwapOption::empty(),
            preview_superseded: AtomicU64::new(0),
            preview_sent: AtomicU64::new(0),
            preview_skipped: AtomicU64::new(0),
            preview_errors: AtomicU64::new(0),
            backpressure_drops: AtomicU64::new(0),
            processing_us: AtomicU64::new(0),
            decode_helpers: AtomicU64::new(0),
            last_processed_sequence: AtomicU64::new(0),
            last_driver_timestamp_us: AtomicI64::new(0),
            timestamp_fallbacks: AtomicU64::new(0),
            exposure_unknown: AtomicU64::new(0),
            arrival_latency: ArrivalHistogram::default(),
            tracker: arc_swap::ArcSwapOption::empty(),
            detection: arc_swap::ArcSwapOption::empty(),
            flicker: arc_swap::ArcSwapOption::empty(),
            image_quality: arc_swap::ArcSwapOption::empty(),
            period_us: AtomicI64::new(0),
            delivered_fps_bits: AtomicU64::new(f64::NAN.to_bits()),
            error: arc_swap::ArcSwapOption::empty(),
            forward_overruns: AtomicU64::new(0),
            first_frame_us: AtomicU64::new(0),
            last_read_us: AtomicU64::new(0),
            max_read_gap_us: AtomicU64::new(0),
            max_queue_wait_us: AtomicU64::new(0),
            vision_priority_raised: std::sync::atomic::AtomicBool::new(false),
            debug: debug::DebugCounters::default(),
            radius: radius_tail::RadiusTail::default(),
        }
    }
}

/// The longest time without a sample while the camera still gives frames
/// (docs/08 §7).
const LATE_SAMPLES: std::time::Duration = std::time::Duration::from_secs(1);

struct TimedDetection {
    at: Instant,
    /// The end of the tracker call that released the sample (the aim
    /// latency stages, `shot-work-flat` design D1).
    vision_end: Instant,
    /// The tracker's released sample (docs/08 §8.1); only VALID samples
    /// carry a usable centre.
    sample: oosst_core::vision::AimSample,
    /// The tracker joined this valid sample to the previous valid sample
    /// across a short gap (FR-DET-010, docs/08 §6.3).
    interpolated_join: bool,
    width: u32,
    height: u32,
}

impl PipelineCounters {
    /// The time from the start of the pipeline to `at`, ms.
    fn start_ms(&self, at: Instant) -> u32 {
        let ms = at.saturating_duration_since(self.started_at).as_millis();
        u32::try_from(ms).unwrap_or(u32::MAX)
    }

    /// Stores one tracker call's output for the input loop: the released
    /// samples in the history ring (A4: overwrite the oldest, never wait),
    /// then the held sample. `at` maps a sample time to its instant. The
    /// held sample is stored last, so a reader that loads it first also
    /// finds every sample released before it (FR-DET-009).
    fn record_released(
        &self,
        released: &oosst_core::vision::Released,
        at: impl Fn(i64) -> Instant,
        (width, height): (u32, u32),
    ) {
        let vision_end = Instant::now();
        for item in released.iter() {
            let sample = item.sample;
            if sample.is_valid() {
                self.detected.fetch_add(1, Ordering::Relaxed);
                self.radius
                    .push(self.start_ms(at(sample.t_us)), sample.r_px);
            }
            self.keep_released(TimedDetection {
                at: at(sample.t_us),
                vision_end,
                sample,
                interpolated_join: item.interpolated_join,
                width,
                height,
            });
        }
        self.held.store(released.held.map(|sample| {
            Arc::new(TimedDetection {
                at: at(sample.t_us),
                vision_end,
                sample,
                interpolated_join: released.held_interpolated_join,
                width,
                height,
            })
        }));
    }

    /// Notes that the capture thread read a frame at `at`.
    fn note_read(&self, at: Instant) {
        let us = at.saturating_duration_since(self.started_at).as_micros();
        let us = u64::try_from(us).unwrap_or(u64::MAX).max(1);
        self.last_read_us.store(us, Ordering::Release);
    }

    /// When the capture thread read the newest frame.
    fn last_read_at(&self) -> Option<Instant> {
        let us = self.last_read_us.load(Ordering::Acquire);
        (us > 0).then(|| self.started_at + std::time::Duration::from_micros(us))
    }

    /// Puts a released sample in the history ring.
    fn keep_released(&self, detection: TimedDetection) {
        let seq = detection.sample.seq;
        self.slot(seq).store(Some(Arc::new(detection)));
        self.last_processed_sequence.store(seq, Ordering::Relaxed);
        self.released_end.store(seq + 1, Ordering::Release);
    }

    fn slot(&self, seq: u64) -> &arc_swap::ArcSwapOption<TimedDetection> {
        &self.history[seq as usize % self.history.len()]
    }

    /// The newest released sample.
    fn newest_released(&self) -> Option<Arc<TimedDetection>> {
        let newest = self.released_end.load(Ordering::Acquire).checked_sub(1)?;
        self.slot(newest).load_full()
    }

    /// The released samples after the number `after`, or all samples in the
    /// ring, in sequence order. It reads only the slots of these samples:
    /// the input loop calls it some hundred times each second.
    fn released_since(&self, after: Option<u64>) -> Released {
        let end = self.released_end.load(Ordering::Acquire);
        let oldest = end.saturating_sub(self.history.len() as u64);
        let first = after.map_or(0, |after| after + 1);
        let mut overwritten = after.map_or(0, |_| oldest.saturating_sub(first));
        let samples = (first.max(oldest)..end)
            .filter_map(|seq| {
                let sample = self.slot(seq).load_full()?;
                // A lower number: the frame `seq` gave no sample. A higher
                // number: the vision thread was faster than this loop.
                overwritten += u64::from(after.is_some() && sample.sample.seq > seq);
                (sample.sample.seq == seq).then_some(sample)
            })
            .collect();
        Released {
            samples,
            newest: end.checked_sub(1),
            overwritten,
        }
    }
}

/// The answer of [`PipelineCounters::released_since`].
struct Released {
    samples: Vec<Arc<TimedDetection>>,
    /// The number of the newest released sample of the capture run.
    newest: Option<u64>,
    /// Samples that the vision thread overwrote before the read (A10).
    overwritten: u64,
}

impl TimedDetection {
    /// Raw-image centre of a valid sample (docs/10 §2 coordinates).
    fn centre(&self) -> Option<(f64, f64)> {
        self.sample
            .is_valid()
            .then(|| (f64::from(self.sample.u_px), f64::from(self.sample.v_px)))
    }
}

/// Aim position at an audio trigger (docs/09 §7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriggerAim {
    pub aim: oosst_core::AimPosition,
    /// The zero in `aim`.
    pub zero: oosst_core::AimPosition,
    /// Nearest-sample position instead of bracketing interpolation
    /// (`pos_approx`).
    pub pos_approx: bool,
    /// Bracketing frame seqs and weight (docs/09 §7 step 5).
    pub interp: Option<crate::session_actor::view::ShotInterp>,
}

/// Camera context of one shot decision (docs/09 §5, §7).
#[derive(Clone, Debug, PartialEq)]
pub struct ShotContext {
    /// Shot position, or why there is none (`unscored`).
    pub aim: Result<TriggerAim, String>,
    /// G4 aiming context.
    pub aiming: Result<(), String>,
    /// G7 evidence, when requested.
    pub motion: Option<oosst_core::audio::MotionEvidence>,
}

/// A valid tracker sample for tests that inject camera history.
#[cfg(test)]
pub(crate) fn valid_test_sample(seq: u64, u: f64, v: f64, r: f64) -> oosst_core::vision::AimSample {
    oosst_core::vision::AimSample {
        t_us: 0,
        seq,
        x_mm: f32::NAN,
        y_mm: f32::NAN,
        u_px: u as f32,
        v_px: v as f32,
        r_px: r as f32,
        conf: 230,
        methods: oosst_core::vision::Method::D1.bit(),
        flags: oosst_core::vision::flags::VALID,
    }
}

impl PipelineCounters {
    /// Counts a frame time that is not the mid-exposure driver time
    /// (FR-CAP-003, A10).
    /// Counts the timestamp fallbacks, and records the arrival latency of a
    /// frame with a driver time. `arrival_us` is the arrival time on the
    /// session clock.
    fn count_frame_time(&self, time: &frame_time::FrameTime, arrival_us: i64) {
        if time.source != frame_time::FrameTimeSource::Arrival {
            self.arrival_latency.record(arrival_us - time.t_us);
        }
        if !time.fallback() {
            return;
        }
        let counter = match time.source {
            frame_time::FrameTimeSource::Arrival => &self.timestamp_fallbacks,
            _ => &self.exposure_unknown,
        };
        counter.fetch_add(1, Ordering::Relaxed);
    }

    /// The rate of the camera mode; NaN before the pipeline has started.
    fn requested_fps(&self) -> f64 {
        match self.period_us.load(Ordering::Relaxed) {
            0 => f64::NAN,
            period_us => 1e6 / period_us as f64,
        }
    }

    /// The largest age of the newest frame while the station keeps up with
    /// the camera: 100 ms, and at least two periods of the delivered rate.
    /// In weak light, automatic exposure can lower the rate to 5 fps. The
    /// limit is at most 1 s: an older frame can show a former aim.
    fn fresh_limit(&self) -> std::time::Duration {
        let delivered = f64::from_bits(self.delivered_fps_bits.load(Ordering::Relaxed));
        let two_periods = std::time::Duration::try_from_secs_f64(2.0 / delivered);
        two_periods.unwrap_or_default().clamp(
            std::time::Duration::from_millis(100),
            std::time::Duration::from_secs(1),
        )
    }

    /// The decision about the delivered rate (FR-CAP-012); `None` before
    /// the measurement.
    fn rate_check(&self, warn_pct: f64) -> Option<oosst_core::devices::rate::RateCheck> {
        let delivered = f64::from_bits(self.delivered_fps_bits.load(Ordering::Relaxed));
        oosst_core::devices::rate::check_rate(self.requested_fps(), delivered, warn_pct)
    }

    /// The requested and delivered rates (FR-CAP-012). `low` is true when
    /// the delivered rate is below `warn_pct` % of the requested rate, and
    /// `high` when it is above `200 - warn_pct` %.
    fn rate(&self, warn_pct: f64) -> Value {
        let requested = self.requested_fps();
        match self.rate_check(warn_pct) {
            Some(check) => serde_json::json!({
                "requested_fps": check.requested_fps,
                "delivered_fps": check.delivered_fps,
                "delivered_pct": check.delivered_pct,
                "warn_pct": warn_pct,
                "low": check.low,
                "high": check.high,
            }),
            None => serde_json::json!({
                "requested_fps": requested.is_finite().then_some(requested),
                "delivered_fps": null,
                "delivered_pct": null,
                "warn_pct": warn_pct,
                "low": false,
                "high": false,
            }),
        }
    }

    /// The pipeline drops of all starts of the pipeline of this camera
    /// since the station started (A10, `drop-count-restart`).
    fn pipeline_drops_since_station_start(&self) -> u64 {
        self.pipeline_drops_before.load(Ordering::Relaxed)
            + self.pipeline_drops.load(Ordering::Relaxed)
    }

    fn snapshot(&self, warn_pct: f64) -> Value {
        let ended_us = self.elapsed_us.load(Ordering::Acquire);
        let seconds = if ended_us == 0 {
            self.started_at.elapsed().as_secs_f64()
        } else {
            ended_us as f64 / 1_000_000.0
        }
        .max(0.000001);
        let captured = self.captured.load(Ordering::Relaxed);
        let processed = self.processed.load(Ordering::Relaxed);
        serde_json::json!({
            // The number of this capture: a new value means a new start.
            "run": self.run,
            "running": ended_us == 0, "elapsed_s": seconds,
            "captured": captured, "processed": processed,
            "capture_fps": captured as f64 / seconds,
            "processing_fps": processed as f64 / seconds,
            "preview_fps": self.preview_sent.load(Ordering::Relaxed) as f64 / seconds,
            "preview_sent": self.preview_sent.load(Ordering::Relaxed),
            "preview_skipped": self.preview_skipped.load(Ordering::Relaxed),
            "processing_mean_us": self.processing_us.load(Ordering::Relaxed) / processed.max(1),
            "decode_helpers": self.decode_helpers.load(Ordering::Relaxed),
            "detections": self.detected.load(Ordering::Relaxed),
            "tracker": self.tracker.load_full().map(|counters| *counters),
            "tracker_scale": self.tracker_scale.load_full().map(|scale| *scale),
            "detection": self.detection.load_full().map(|snapshot| snapshot.to_json()),
            "driver_gaps": self.driver_gaps.load(Ordering::Relaxed),
            "driver_sequence_anomalies": self.driver_sequence_anomalies.load(Ordering::Relaxed),
            "pipeline_drops": self.pipeline_drops.load(Ordering::Relaxed),
            "pipeline_drops_since_station_start": self.pipeline_drops_since_station_start(),
            "decode_errors": self.decode_errors.load(Ordering::Relaxed),
            // The damaged frames of the last 5 s (FR-CAP-013); null before the first result.
            "damage": self.damage.load_full().map(|report| serde_json::json!(*report)),
            "preview_superseded": self.preview_superseded.load(Ordering::Relaxed),
            "preview_errors": self.preview_errors.load(Ordering::Relaxed),
            "backpressure_drops": self.backpressure_drops.load(Ordering::Relaxed),
            "last_processed_sequence": self.last_processed_sequence.load(Ordering::Relaxed),
            "last_driver_timestamp_us": self.last_driver_timestamp_us.load(Ordering::Relaxed),
            "timestamp_fallbacks": self.timestamp_fallbacks.load(Ordering::Relaxed),
            "arrival_latency_bin_us": ARRIVAL_BIN_US,
            "arrival_latency_bins": self.arrival_latency.counts(),
            "exposure_unknown": self.exposure_unknown.load(Ordering::Relaxed),
            "forward_overruns": self.forward_overruns.load(Ordering::Relaxed),
            "first_frame_us": self.first_frame_us.load(Ordering::Relaxed),
            "max_read_gap_us": self.max_read_gap_us.load(Ordering::Relaxed),
            "max_queue_wait_us": self.max_queue_wait_us.load(Ordering::Relaxed),
            "vision_priority_raised": self.vision_priority_raised.load(Ordering::Relaxed),
            "debug": self.debug.to_json(),
            "rate": self.rate(warn_pct),
            // Light modulation of the last 2 s (FR-PAR-011); null before 1 s of frames.
            "flicker": self.flicker.load_full().map(|report| serde_json::json!(*report)),
            // Sharpness, contrast and blur of the tracked circle (FR-CAL-003).
            // A capture that ended has no current value.
            "image_quality": self.image_quality.load_full().filter(|_| ended_us == 0)
                .map(|quality| serde_json::json!(*quality)),
            "error": self.error.load_full().map(|error| (*error).clone()),
        })
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct CameraSettings {
    pub trace: oosst_core::trace::TraceSettings,
    pub schema_version: u32,
    pub selected_device_id: Option<String>,
    pub controls: BTreeMap<String, BTreeMap<String, Value>>,
    pub modes: BTreeMap<String, CameraModeSetting>,
    pub calibrations: BTreeMap<String, CameraCalibration>,
    /// USB identity of each selected camera by its id (FR-CAP-001). The
    /// station finds the camera again by this identity when its id is not
    /// found, for example after `/dev/video*` renumbering.
    pub identities: BTreeMap<String, oosst_core::devices::identity::DeviceIdentity>,
    /// The current equipment profile (FR-PRO-002). The New session dialog
    /// will choose it per session (FR-SES-001).
    pub selected_equipment_id: Option<String>,
}

/// The camera part of an equipment profile (`equipment_profile.camera_json`,
/// docs/16 §4.1, §4.7; FR-PRO-002, FR-CAP-007): the identity and id of the
/// last camera used, the mode and the control values by control id. The
/// control values apply to the selected camera.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct EquipmentCamera {
    pub device_id: Option<String>,
    pub identity: Option<oosst_core::devices::identity::DeviceIdentity>,
    pub mode: Option<CameraModeSetting>,
    pub controls: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct CameraModeSetting {
    pub fourcc: String,
    pub width: u32,
    pub height: u32,
    pub interval_numerator: u32,
    pub interval_denominator: u32,
}

pub(crate) fn unix_ms_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CameraCalibration {
    pub target_id: String,
    pub px_per_nominal_mm: f64,
    pub image_width: u32,
    pub image_height: u32,
    pub zero_x_mm: f64,
    pub zero_y_mm: f64,
    #[serde(default)]
    pub quality_warning: Option<String>,
    /// Black-disk radius observed at scale lock, px (R_ref · s); drives the
    /// tracker's expected radius and radius gate. `None` for calibrations
    /// saved before it was recorded: tracking then runs with the radius
    /// unlocked.
    #[serde(default)]
    pub radius_px: Option<f64>,
    /// When the calibration was last saved (scale lock or zero change),
    /// Unix ms; drives the calibration-age warning (docs/13 §3, FR-UI-004).
    /// `None` for calibrations saved before it was recorded.
    #[serde(default)]
    pub saved_unix_ms: Option<u64>,
}

pub struct CameraCircleObservation {
    pub image_width: u32,
    pub image_height: u32,
    pub center_x_px: f64,
    pub center_y_px: f64,
    pub radius_px: f64,
    pub confidence: f64,
}

impl CameraSettings {
    /// Removes a stored warning about a disc of more than 250 px: the setup
    /// range has no upper limit any more (NFR-ACC-003).
    fn drop_former_size_warnings(&mut self) {
        for calibration in self.calibrations.values_mut() {
            let former = calibration
                .quality_warning
                .as_deref()
                .is_some_and(|text| text.ends_with("60-250 px is recommended"));
            let large = calibration
                .radius_px
                .is_some_and(|r| oosst_core::vision::quality::in_setup_range(2.0 * r));
            if former && large {
                calibration.quality_warning = None;
            }
        }
    }
}

impl Default for CameraSettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            trace: oosst_core::trace::TraceSettings::default(),
            selected_device_id: None,
            controls: BTreeMap::new(),
            modes: BTreeMap::new(),
            calibrations: BTreeMap::new(),
            identities: BTreeMap::new(),
            selected_equipment_id: None,
        }
    }
}

/// Lock-free inputs the vision worker re-reads every frame (A4).
#[derive(Default)]
pub struct TrackingInputs {
    /// Detector, gate, tracking and trace settings (`/api/v1/settings/app`).
    pub app: arc_swap::ArcSwap<oosst_core::settings::Settings>,
    /// Target of the running camera session; selects the calibration whose
    /// radius locks the tracker. `None` outside camera sessions.
    pub target_id: arc_swap::ArcSwapOption<String>,
    /// Debug modes of the preview clients (FR-DET-012).
    pub debug: debug::DebugDemand,
    /// True while the scale-lock step of the calibration wizard runs: the
    /// tracker measures the radius and does not hold it at the expected
    /// radius (FR-CAL-004, docs/10 §6.3). The session actor sets it.
    pub measure_radius: Arc<std::sync::atomic::AtomicBool>,
    /// The vision thread signals each processed frame, so the input loop
    /// forwards its samples at once (NFR-LAT-001).
    pub samples_ready: tokio::sync::Notify,
}

/// One tracker sample of one camera frame for the session actor
/// (FR-TRK-001, FR-DET-010). Valid and rejected samples both go to the
/// actor, so its aiming state machine sees every frame (docs/08 §7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraSample {
    /// The frame time as an instant.
    pub at: Instant,
    /// The end of the tracker call that released the sample, for the aim
    /// latency stages (`shot-work-flat` design D1). `None` in tests.
    pub vision_end: Option<Instant>,
    /// The released tracker sample: frame seq, raw pixels, confidence,
    /// methods and flags. The `REJ_*` flag bits give the reject reason.
    pub sample: oosst_core::vision::AimSample,
    /// Calibrated aim point. `None` for a sample that is not valid, or
    /// that does not match the calibration.
    pub aim: Option<oosst_core::AimPosition>,
    /// The tracker joined this sample to the previous valid sample across
    /// a short gap (FR-DET-010, docs/08 §6.3).
    pub interpolated_join: bool,
    /// The tracker holds this valid sample for its look-ahead frame
    /// (FR-DET-009, docs/08 §6.2). The classified sample follows.
    pub provisional: bool,
    /// The raw frame of the transform that gave `aim` (FR-DATA-007).
    pub raw_frame: Option<crate::history::RawFrame>,
    /// The raw frame size of a valid sample when the camera has no
    /// calibration for the target. Only the calibration wizard uses such a
    /// sample: it has no aim point (FR-CAL-007).
    pub unscaled: Option<(u32, u32)>,
}

/// The newest sample that a reader got: the capture run and the frame
/// number in this run. Each start of a capture is a new run, and each run
/// has its own frame numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LivePosition {
    pub run: u64,
    pub seq: u64,
}

/// Result of [`CameraSettingsStore::live_aims_since`].
#[derive(Default)]
pub struct LiveAims {
    /// Every sample newer than the requested position, in sequence order.
    pub samples: Vec<CameraSample>,
    /// The sample that the tracker holds for look-ahead, when it is newer
    /// than every classified sample (FR-DET-009).
    pub provisional: Option<CameraSample>,
    /// Newest processed sample (valid or not).
    pub latest: Option<LivePosition>,
    /// Frame time of the newest sample, valid or not.
    pub last_sample_at: Option<Instant>,
    /// When the tracker released the newest sample.
    pub last_release_at: Option<Instant>,
    /// When the capture thread read the newest frame from the camera.
    pub last_read_at: Option<Instant>,
    /// Time without samples after which the input loop reports a stall.
    pub gap_break: std::time::Duration,
    /// The calibration version of the aim points; `None` without a
    /// version (FR-CAL-015).
    pub calib_version_id: Option<String>,
}

pub struct CameraSettingsStore {
    pub tracking: TrackingInputs,
    /// Connection state of the selected camera (FR-CAP-008).
    pub link: crate::device_link::DeviceLink,
    /// One lock for each camera: only one capture of a camera starts at a
    /// time, and a slow open does not hold another camera.
    capture_starts: Mutex<std::collections::BTreeMap<String, Arc<Mutex<()>>>>,
    path: PathBuf,
    /// False in simulator mode: the settings stay in memory, so a
    /// simulator run never changes the saved camera selection.
    persist: bool,
    /// The scenario devices of `--simulate` (FR-CAP-011).
    simulator: Option<Arc<crate::sim::SimDevices>>,
    settings: RwLock<CameraSettings>,
    /// One change of `settings` at a time. The disk write holds only this
    /// lock, so a reader never waits for the disk (A4).
    save: Mutex<()>,
    /// The file is damaged and still at its path (NFR-REL-009).
    damaged: crate::stored_file::Damaged,
    /// The modes that opened in place of a saved mode, by camera id
    /// (FR-CAP-002). They are not saved.
    fallback_modes: RwLock<BTreeMap<String, CameraModeSetting>>,
    /// The errors of the last re-apply of the stored control values, by
    /// camera id and control id (FR-CAP-007). They are not saved.
    reapply_errors: RwLock<BTreeMap<String, BTreeMap<String, String>>>,
    /// The open modes that need more than the USB link gives, by camera id
    /// (FR-CAP-012). They are not saved.
    usb_limits: RwLock<BTreeMap<String, bandwidth::UsbLimit>>,
    /// The current equipment profile id and its camera part. When it is
    /// set, it holds the control values and the mode (FR-CAP-007).
    equipment: RwLock<Option<(String, EquipmentCamera)>>,
    load_error: Option<String>,
    performance: RwLock<BTreeMap<String, Arc<PipelineCounters>>>,
    /// The current calibration versions of the current equipment profile
    /// (FR-CAL-015). Swapped in whole, read without waiting (A4).
    versions: arc_swap::ArcSwap<CalibrationVersions>,
    /// The `record-raw` tap of the vision worker (FR-DATA-009), or none.
    pub recorder: arc_swap::ArcSwapOption<crate::recording::RecorderTap>,
    /// The recording of camera images for a problem report (FR-DATA-011).
    pub images: Arc<crate::recording::images::ImageRecording>,
    /// The test hook `OOSST_REPLAY_VISION_DELAY_US` of `replay` and of
    /// `record-raw --simulate`, µs; 0 is off (FR-DATA-009, docs/19 §3.2).
    /// Only a lossless source reads it.
    replay_vision_delay_us: AtomicU64,
    /// The previews that can still start (NFR-REL-016).
    pub preview_slots: preview::Slots,
    /// The source that the next capture of a unit test opens.
    #[cfg(test)]
    test_source: Mutex<Option<Box<dyn FrameSource>>>,
}

impl CameraSettingsStore {
    #[cfg(test)]
    pub fn with_audio_test_history(at: Instant) -> Self {
        let started = at - std::time::Duration::from_millis(505);
        let frames: Vec<_> = (0..81)
            .map(|index| {
                (
                    started + std::time::Duration::from_millis(index as u64 * 10),
                    47.5 + index as f64 - 50.0,
                    47.5,
                    true,
                )
            })
            .collect();
        Self::with_test_frames(&frames)
    }

    /// The next capture opens `source` and not a device.
    #[cfg(test)]
    pub fn set_test_source(&self, source: Box<dyn FrameSource>) {
        *self
            .test_source
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(source);
    }

    /// Marks the capture that [`Self::with_test_frames`] simulates as ended.
    #[cfg(test)]
    pub fn finish_test_capture(&self, id: &str) {
        if let Some(counters) = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
        {
            counters.elapsed_us.store(1, Ordering::Release);
        }
    }

    #[cfg(test)]
    fn take_test_source(&self) -> Option<Box<dyn FrameSource>> {
        self.test_source
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }

    /// A store with a calibrated synthetic camera (`synthetic-audio-camera`,
    /// 96×96 px, 1 px/mm, target `issf_10m_air_pistol`) and the frames
    /// `(arrival, u, v, valid)`. NaN coordinates mean no detection.
    /// Nothing is saved to disk.
    #[cfg(test)]
    pub fn with_test_frames(frames: &[(Instant, f64, f64, bool)]) -> Self {
        let id = "synthetic-audio-camera";
        let target_id = "issf_10m_air_pistol";
        let mut settings = CameraSettings {
            selected_device_id: Some(id.to_owned()),
            ..Default::default()
        };
        settings.calibrations.insert(
            format!("{id}|{target_id}"),
            CameraCalibration {
                target_id: target_id.to_owned(),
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
        let store = Self {
            link: crate::device_link::DeviceLink::default(),
            tracking: TrackingInputs::default(),
            capture_starts: Mutex::default(),
            preview_slots: preview::Slots::default(),
            path: PathBuf::new(),
            persist: false,
            simulator: None,
            settings: RwLock::new(settings),
            fallback_modes: RwLock::default(),
            reapply_errors: RwLock::default(),
            usb_limits: RwLock::default(),
            equipment: RwLock::new(None),
            versions: arc_swap::ArcSwap::default(),
            recorder: arc_swap::ArcSwapOption::empty(),
            images: Arc::default(),
            replay_vision_delay_us: AtomicU64::new(0),
            #[cfg(test)]
            test_source: Mutex::new(None),
            load_error: None,
            save: Mutex::default(),
            damaged: crate::stored_file::Damaged::default(),
            performance: RwLock::new(BTreeMap::new()),
        };
        let counters = store.start_performance(id);
        for (index, &(at, u, v, valid)) in frames.iter().enumerate() {
            let mut sample = valid_test_sample(index as u64, u, v, 20.0);
            if !valid {
                sample.flags = oosst_core::vision::flags::REJECTED;
            }
            counters.keep_released(TimedDetection {
                at,
                vision_end: at,
                interpolated_join: false,
                width: 96,
                height: 96,
                sample,
            });
        }
        store
    }

    /// Notes a frame read of the test camera `id` at `at`.
    #[cfg(test)]
    pub fn note_test_read(&self, id: &str, at: Instant) {
        self.performance.read().expect("performance")[id].note_read(at);
    }

    /// Stores one tracker call's output of the test camera `id` as the
    /// vision thread does. Sample times count from `started`.
    #[cfg(test)]
    pub fn record_test_output(
        &self,
        id: &str,
        released: &oosst_core::vision::Released,
        started: Instant,
        size: (u32, u32),
    ) {
        let counters = self.performance.read().expect("performance")[id].clone();
        let at = |t_us: i64| started + std::time::Duration::from_micros(t_us.max(0) as u64);
        counters.record_released(released, at, size);
    }

    pub fn load() -> Self {
        Self::load_from(settings_path())
    }

    /// Loads `path`. A damaged file gives the defaults and a `load_error`.
    /// The first save keeps it as `station-settings.v1.damaged.json`
    /// (NFR-REL-009).
    fn load_from(path: PathBuf) -> Self {
        let (mut settings, load_error) = match std::fs::read(&path) {
            Ok(contents) => match serde_json::from_slice(&contents) {
                Ok(settings) => (settings, None),
                Err(error) => (CameraSettings::default(), Some(error.to_string())),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                (CameraSettings::default(), None)
            }
            Err(error) => (CameraSettings::default(), Some(error.to_string())),
        };
        settings.drop_former_size_warnings();
        Self {
            tracking: TrackingInputs::default(),
            link: crate::device_link::DeviceLink::default(),
            capture_starts: Mutex::default(),
            preview_slots: preview::Slots::default(),
            path,
            persist: true,
            simulator: None,
            settings: RwLock::new(settings),
            fallback_modes: RwLock::default(),
            reapply_errors: RwLock::default(),
            usb_limits: RwLock::default(),
            equipment: RwLock::new(None),
            versions: arc_swap::ArcSwap::default(),
            recorder: arc_swap::ArcSwapOption::empty(),
            images: Arc::default(),
            replay_vision_delay_us: AtomicU64::new(0),
            #[cfg(test)]
            test_source: Mutex::new(None),
            damaged: crate::stored_file::Damaged::new(load_error.is_some()),
            load_error,
            save: Mutex::default(),
            performance: RwLock::new(BTreeMap::new()),
        }
    }

    /// The camera settings of simulator mode (FR-CAP-011): the simulated
    /// camera is selected, its one mode is set and, when the scenario
    /// asks for it, its exact calibration for the scenario target is
    /// installed. Nothing is saved to disk.
    pub fn simulated(simulator: Arc<crate::sim::SimDevices>) -> Self {
        let id = crate::sim::CAMERA_ID;
        let mut settings = CameraSettings {
            selected_device_id: Some(id.to_owned()),
            ..CameraSettings::default()
        };
        settings.modes.insert(id.to_owned(), simulator.mode());
        if let Some(calibration) = simulator.calibration() {
            settings
                .calibrations
                .insert(calibration_key(id, &calibration.target_id), calibration);
        }
        Self {
            tracking: TrackingInputs::default(),
            link: crate::device_link::DeviceLink::default(),
            capture_starts: Mutex::default(),
            preview_slots: preview::Slots::default(),
            path: PathBuf::new(),
            persist: false,
            simulator: Some(simulator),
            settings: RwLock::new(settings),
            fallback_modes: RwLock::default(),
            reapply_errors: RwLock::default(),
            usb_limits: RwLock::default(),
            equipment: RwLock::new(None),
            versions: arc_swap::ArcSwap::default(),
            recorder: arc_swap::ArcSwapOption::empty(),
            images: Arc::default(),
            replay_vision_delay_us: AtomicU64::new(0),
            #[cfg(test)]
            test_source: Mutex::new(None),
            load_error: None,
            save: Mutex::default(),
            damaged: crate::stored_file::Damaged::default(),
            performance: RwLock::new(BTreeMap::new()),
        }
    }

    /// The simulator devices, in simulator mode.
    pub fn simulator(&self) -> Option<&Arc<crate::sim::SimDevices>> {
        self.simulator.as_ref()
    }

    /// Why the saved camera settings could not be read, if they could not.
    pub fn load_error(&self) -> Option<&str> {
        self.load_error.as_deref()
    }

    /// Sets the vision delay of the `replay` test hook (FR-DATA-009).
    pub fn set_replay_vision_delay_us(&self, delay_us: u64) {
        self.replay_vision_delay_us
            .store(delay_us, Ordering::Relaxed);
    }

    /// The vision delay of the `replay` test hook, µs; 0 is off.
    pub fn replay_vision_delay_us(&self) -> u64 {
        self.replay_vision_delay_us.load(Ordering::Relaxed)
    }

    pub fn performance_for(&self, device_id: &str) -> Option<Value> {
        let mut performance = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(device_id)
            .map(|counters| {
                counters.snapshot(f64::from(self.tracking.app.load().ui.footer.fps_warn_pct))
            })?;
        performance["rate"]["usb_limit"] = serde_json::json!(self
            .usb_limits
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(device_id));
        Some(performance)
    }

    /// Notes the USB limit of the mode that opens, or that it has none
    /// (FR-CAP-012).
    #[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
    fn note_usb_limit(&self, device_id: &str, limit: Option<bandwidth::UsbLimit>) {
        let mut limits = self
            .usb_limits
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match limit {
            Some(limit) => limits.insert(device_id.to_owned(), limit),
            None => limits.remove(device_id),
        };
    }

    /// The delivered rate and the flicker of a camera for the device check
    /// of the calibration wizard (FR-CAL-007). The controls are not read.
    pub fn device_input(&self, device_id: &str) -> oosst_core::wizard::DeviceInput {
        let warn_pct = f64::from(self.tracking.app.load().ui.footer.fps_warn_pct);
        let format = self.mode_for(device_id).map(|mode| mode.fourcc);
        let performance = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let counters = performance.get(device_id);
        oosst_core::wizard::DeviceInput {
            format,
            rate: counters.and_then(|counters| counters.rate_check(warn_pct)),
            flicker: counters
                .and_then(|counters| counters.flicker.load_full())
                .map(|report| *report),
            ..Default::default()
        }
    }

    /// True when the last measurement of the image quality has no failed
    /// check (FR-CAL-003, FR-CAL-017).
    pub fn image_quality_ok(&self, device_id: &str) -> bool {
        self.performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(device_id)
            .and_then(|counters| counters.image_quality.load_full())
            .is_some_and(|quality| quality.no_check_failed())
    }

    /// The radius of the disc in the last 10 s (FR-DET-014); `None` before
    /// the pipeline of the camera has started.
    pub fn radius_for(&self, device_id: &str) -> Option<Value> {
        self.performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(device_id)
            .map(|counters| counters.radius.to_json(counters.start_ms(Instant::now())))
    }

    pub fn stop_session_capture(&self) {
        for counters in self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
        {
            counters.session_capture.store(false, Ordering::Release);
        }
    }

    pub fn stop_other_session_captures(&self, selected_id: &str) {
        for (id, counters) in self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
        {
            if id != selected_id {
                counters.session_capture.store(false, Ordering::Release);
            }
        }
    }

    /// Every tracker sample newer than `after`, valid or rejected, in
    /// sequence order (A6, FR-TRK-001). The history ring is the bounded
    /// queue between the vision thread and the input loop: the vision
    /// thread overwrites the oldest entry and never waits (A4). Samples
    /// overwritten before this call are counted in `forward_overruns`
    /// (A10). `forwarded_held` is the held sample that the caller already
    /// has: the call does not return it again.
    pub fn live_aims_since(
        &self,
        id: &str,
        target_id: &str,
        after: Option<LivePosition>,
        forwarded_held: Option<u64>,
    ) -> LiveAims {
        let mut result = LiveAims {
            gap_break: self.gap_break(id),
            ..LiveAims::default()
        };
        let Some(counters) = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()
        else {
            return result;
        };
        // A new capture run has its own frame numbers; start over then.
        let same_run = after.filter(|after| after.run == counters.run);
        let after_seq = same_run.map(|after| after.seq);
        // Load the held sample before the history: the vision thread
        // stores it after the samples released with it.
        let held = counters.held.load_full();
        let released = counters.released_since(after_seq);
        counters
            .forward_overruns
            .fetch_add(released.overwritten, Ordering::Relaxed);
        let newest = counters.newest_released();
        result.last_sample_at = newest.as_ref().map(|sample| sample.at);
        result.last_release_at = newest.map(|sample| sample.vision_end);
        result.last_read_at = counters.last_read_at();
        result.latest = released
            .newest
            .map(|seq| LivePosition {
                run: counters.run,
                seq,
            })
            .or(after);
        let lossless = counters.lossless.load(Ordering::Acquire);
        let fresh = |sample: &TimedDetection| match after_seq {
            Some(after) => sample.sample.seq > after,
            // First poll: only samples from the last gap-break interval. A
            // replay on a loaded computer runs late, and its result must not
            // depend on the clock (A15), so it uses each sample.
            // The age counts from the release: a large frame needs time for
            // its decode, and this delay does not make the sample old.
            None => lossless || sample.vision_end.elapsed() <= result.gap_break,
        };
        let held = held.filter(|held| {
            same_run.is_none_or(|_| forwarded_held != Some(held.sample.seq))
                && released
                    .newest
                    .is_none_or(|newest| held.sample.seq > newest)
                && fresh(held)
        });
        // Most calls find nothing new, and the transform costs more than
        // the rest of the call.
        if released.samples.is_empty() && held.is_none() {
            return result;
        }
        // Without a calibration, the samples have no aim point. The
        // calibration wizard measures the scale from them (FR-CAL-007).
        let calibration = self.aim_calibration(id, target_id).ok();
        result.calib_version_id = calibration
            .as_ref()
            .and_then(|calibration| calibration.version_id.clone());
        let forward = |sample: &TimedDetection, provisional: bool| {
            let calibration = calibration.as_ref();
            let camera = calibration
                .map(|calibration| &calibration.camera)
                .filter(|camera| {
                    (camera.image_width, camera.image_height) == (sample.width, sample.height)
                });
            let aim = sample
                .centre()
                .filter(|_| camera.is_some())
                .zip(calibration)
                .and_then(|((u, v), calibration)| calibration.transform.raw_to_aim(u, v).ok());
            CameraSample {
                at: sample.at,
                vision_end: Some(sample.vision_end),
                sample: sample.sample,
                raw_frame: aim.and(camera).map(|camera| crate::history::RawFrame {
                    width_px: camera.image_width,
                    height_px: camera.image_height,
                    auto_px_per_mm: camera.px_per_nominal_mm,
                }),
                // A scale of another image size is no scale for this frame.
                unscaled: sample
                    .centre()
                    .filter(|_| camera.is_none())
                    .map(|_| (sample.width, sample.height)),
                aim,
                interpolated_join: sample.interpolated_join,
                provisional,
            }
        };
        result.samples = released
            .samples
            .iter()
            .filter(|sample| fresh(sample))
            .map(|sample| forward(sample, false))
            .collect();
        result.provisional = held.map(|held| forward(&held, true));
        result
    }

    /// The raw frame size of the newest camera frame of a running capture.
    pub(crate) fn frame_size(&self, id: &str) -> Option<(u32, u32)> {
        let counters = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()?;
        counters
            .newest_released()
            .map(|sample| (sample.width, sample.height))
    }

    /// `trace.gap_break_ms` resolved for the device's camera mode.
    fn gap_break(&self, id: &str) -> std::time::Duration {
        let settings = self.tracking.app.load();
        let gap_us = oosst_core::geometry::InterpolationLimits::resolve(
            &settings.trace,
            self.frame_period_us(id),
        )
        .map(|limits| limits.gap_break_us)
        .unwrap_or(40_000);
        std::time::Duration::from_micros(gap_us.max(0) as u64)
    }

    /// Nominal frame period of the device's camera mode, µs (1/30 s when
    /// unknown).
    fn frame_period_us(&self, id: &str) -> i64 {
        self.mode_for(id)
            .map(|mode| {
                (1_000_000.0 * f64::from(mode.interval_numerator)
                    / f64::from(mode.interval_denominator.max(1)))
                .round() as i64
            })
            .filter(|period| *period >= 1)
            .unwrap_or(33_333)
    }

    /// Aim position at an audio trigger (docs/09 §6–7, FR-SHOT-008).
    ///
    /// The bracketing frame after the trigger must exist (docs/09 §5.2
    /// (a)). G4 must pass. See [`Self::shot_context`].
    #[cfg(test)]
    pub fn aim_at(&self, id: &str, target_id: &str, at: Instant) -> Result<TriggerAim, String> {
        if self.latest_sample_at(id).is_none_or(|latest| latest < at) {
            return Err("Waiting for camera samples around trigger".to_owned());
        }
        let context =
            self.shot_context(id, target_id, at, None, oosst_core::audio::FireKind::Dry)?;
        context.aiming?;
        context.aim
    }

    /// Arrival time of the newest processed frame (valid or not). The
    /// tests use it in place of the forwarded samples of the input loop.
    #[cfg(test)]
    pub fn latest_sample_at(&self, id: &str) -> Option<Instant> {
        let counters = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()?;
        counters.newest_released().map(|sample| sample.at)
    }

    /// The newest frame time of the device: the newest released sample or
    /// the held sample, valid or not.
    pub fn newest_frame_at(&self, id: &str) -> Option<Instant> {
        let counters = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()?;
        let held = counters.held.load_full().map(|sample| sample.at);
        counters.newest_released().map(|sample| sample.at).max(held)
    }

    /// True when the camera gives no more samples (a stall, docs/08 §7).
    ///
    /// A delay of the samples is no stall. A large frame can need more time
    /// for its decode than the gap break, and the decode threads release
    /// their samples in groups. So the check uses the time of the newest
    /// release and of the newest read, not the time of the frame. Without a
    /// sample for [`LATE_SAMPLES`], the pipeline does not work, also when
    /// the camera still gives frames. In a replay, the check uses the frame
    /// times on the data clock (FR-DATA-009).
    pub fn stalled(&self, aims: &LiveAims, newest_frame: Option<Instant>, now: Instant) -> bool {
        let older = |at: Option<Instant>, now: Instant, limit: std::time::Duration| {
            at.is_none_or(|at| now.saturating_duration_since(at) > limit)
        };
        if self
            .simulator
            .as_ref()
            .is_some_and(|simulator| simulator.playback.is_some())
        {
            let clock = self.decision_clock(newest_frame, now);
            return older(aims.last_sample_at, clock, aims.gap_break);
        }
        older(aims.last_release_at, now, aims.gap_break)
            && (older(aims.last_read_at, now, aims.gap_break)
                || older(aims.last_release_at, now, LATE_SAMPLES))
    }

    /// The clock of the shot decision timeouts and of the stall check: in a
    /// replay, the data clock with `newest_frame`, the newest sample that
    /// the input loop forwarded; else `now` (FR-DATA-009).
    pub fn decision_clock(&self, newest_frame: Option<Instant>, now: Instant) -> Instant {
        match &self.simulator {
            Some(simulator) if simulator.playback.is_some() => {
                simulator.replay_clock(newest_frame, now)
            }
            _ => now,
        }
    }

    /// True when the simulated devices lose no data and wait for the
    /// pipeline: `replay` and record mode (FR-DATA-009).
    pub fn lossless(&self) -> bool {
        self.simulator
            .as_ref()
            .is_some_and(|simulator| simulator.lossless())
    }

    /// `trace.interp_max_ms` resolved for the device's camera mode, µs.
    pub fn interp_max_us(&self, id: &str) -> i64 {
        let settings = self.tracking.app.load();
        oosst_core::geometry::InterpolationLimits::resolve(
            &settings.trace,
            self.frame_period_us(id),
        )
        .map(|limits| limits.interp_max_us)
        .unwrap_or(83_333)
    }

    /// Camera context of a shot at `at` (docs/09 §5, §7). The station
    /// collects the history. The core does the rules (A2):
    /// - `aim`: core `shot_position` over the valid raw detections
    ///   (interpolated, or the nearest within `trace.interp_max_ms` as
    ///   `pos_approx`), then transformed (docs/10 §4.7).
    /// - `aiming`: G4. Valid samples must cover
    ///   `shot.min_tracking_before_ms` before the shot without a gap longer
    ///   than `trace.gap_break_ms`. Single rejected frames are gaps like
    ///   dropped frames, not failures.
    /// - `motion`: G7 evidence in the confirmation window, when `motion`
    ///   gives `(window_us, speed_mm_s)`.
    ///
    /// The recoil correction is for a shot of the kind [`oosst_core::audio::FireKind::Live`]
    /// only (FR-SHOT-016).
    ///
    /// An error means that no camera context exists (`device_lost`).
    pub fn shot_context(
        &self,
        id: &str,
        target_id: &str,
        at: Instant,
        motion: Option<(i64, f64)>,
        kind: oosst_core::audio::FireKind,
    ) -> Result<ShotContext, String> {
        let calibration = self.aim_calibration(id, target_id)?;
        let counters = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()
            .ok_or("Camera capture is not active")?;
        let mut history: Vec<_> = counters
            .history
            .iter()
            .filter_map(|slot| slot.load_full())
            .collect();
        history.sort_by_key(|sample| sample.at);
        let relative_us = |sample: &TimedDetection| -> i64 {
            if sample.at >= at {
                sample.at.duration_since(at).as_micros() as i64
            } else {
                -(at.duration_since(sample.at).as_micros() as i64)
            }
        };
        let same_mode = |sample: &TimedDetection| {
            sample.width == calibration.camera.image_width
                && sample.height == calibration.camera.image_height
        };
        let mut mode_changed = false;
        let valid: Vec<_> = history
            .iter()
            .filter_map(|sample| {
                let (u, v) = sample.centre()?;
                if !same_mode(sample) {
                    mode_changed = true;
                    return None;
                }
                Some(oosst_core::geometry::TimedSample {
                    seq: sample.sample.seq,
                    t_us: relative_us(sample),
                    x: u,
                    y: v,
                })
            })
            .collect();
        if valid.is_empty() && mode_changed {
            return Err("Camera mode changed; lock scale again".to_owned());
        }
        let settings = self.tracking.app.load();
        let frame_period_us = self.frame_period_us(id);
        let limits =
            oosst_core::geometry::InterpolationLimits::resolve(&settings.trace, frame_period_us)
                .map_err(|error| format!("Invalid interpolation limits: {error:?}"))?;
        let required_us = i64::from(settings.shot.min_tracking_before_ms) * 1000;
        let aiming =
            oosst_core::audio::context::aiming_context(&valid, 0, required_us, limits.gap_break_us)
                .map_err(|failure| match failure {
                    oosst_core::audio::context::AimingFailure::NotVisibleBefore => {
                        "Target not visible before trigger".to_owned()
                    }
                    oosst_core::audio::context::AimingFailure::ShortTracking => format!(
                        "Need {} ms of continuous tracking before trigger",
                        settings.shot.min_tracking_before_ms
                    ),
                });
        let recoil_scale = (settings.trace.recoil_correction
            && kind == oosst_core::audio::FireKind::Live)
            .then_some(calibration.transform.px_per_mm);
        let aim = oosst_core::geometry::shot_position(&valid, 0, limits, recoil_scale)
            .map_err(|error| format!("Interpolation failed: {error:?}"))
            .and_then(|position| {
                let interp = crate::session_actor::view::ShotInterp::of(&position);
                match position {
                    oosst_core::geometry::ShotPosition::Interpolated { x, y, .. } => {
                        Ok((x, y, false, interp))
                    }
                    oosst_core::geometry::ShotPosition::Approx { x, y, .. } => {
                        Ok((x, y, true, interp))
                    }
                    oosst_core::geometry::ShotPosition::Unscored => {
                        Err("Target not visible at trigger".to_owned())
                    }
                }
            })
            .and_then(|(u, v, approx, interp)| {
                calibration
                    .transform
                    .raw_to_aim(u, v)
                    .map(|aim| TriggerAim {
                        aim,
                        zero: calibration.transform.zero,
                        pos_approx: approx,
                        interp,
                    })
                    .map_err(|error| format!("Invalid aim: {error:?}"))
            });
        // G7 uses the raw (pre-gate) detections of all frames, in
        // scale-only millimetres.
        let motion = motion.map(|(window_us, speed_mm_s)| {
            let scale = calibration.transform.px_per_mm;
            let samples: Vec<_> = history
                .iter()
                .filter(|sample| same_mode(sample))
                .map(|sample| {
                    let (u, v) = (sample.sample.u_px, sample.sample.v_px);
                    oosst_core::audio::MotionSample {
                        t_us: relative_us(sample),
                        raw_mm: (u.is_finite() && v.is_finite() && scale > 0.0)
                            .then(|| [f64::from(u) / scale, f64::from(v) / scale]),
                        valid: sample.sample.is_valid(),
                    }
                })
                .collect();
            oosst_core::audio::context::motion_evidence(
                &samples,
                0,
                oosst_core::audio::MotionParams {
                    window_us,
                    speed_mm_s,
                    frame_period_us,
                    gap_break_us: limits.gap_break_us,
                },
            )
        });
        Ok(ShotContext {
            aim,
            aiming,
            motion,
        })
    }

    /// The newest frame of a running camera, without a wait (FR-CAL-013).
    pub(crate) fn newest_frame(&self, device_id: &str) -> Option<NewestFrame> {
        self.active_frame_for(device_id)
            .ok()
            .flatten()
            .map(NewestFrame)
    }

    fn active_frame_for(&self, device_id: &str) -> Result<Option<Arc<LatestLumaFrame>>, String> {
        let counters = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(device_id)
            .cloned();
        let Some(counters) = counters else {
            return Ok(None);
        };
        if counters.elapsed_us.load(Ordering::Acquire) != 0 {
            return Ok(None);
        }
        let Some(frame) = counters.latest_frame.load_full() else {
            return Err(
                "Camera pipeline has no frame yet; wait for live preview and retry".to_owned(),
            );
        };
        let age = frame.arrived_at.elapsed();
        if age > counters.fresh_limit() {
            return Err(format!(
                "Camera processing is falling behind (newest processed frame is {} ms old); \
                 lower the frame rate or resolution, or run a release build",
                age.as_millis()
            ));
        }
        Ok(Some(frame))
    }

    /// New counters for a start of the pipeline of `device_id`. They keep
    /// the pipeline drops of the earlier starts (A10, `drop-count-restart`).
    fn start_performance(&self, device_id: &str) -> Arc<PipelineCounters> {
        static RUNS: AtomicU64 = AtomicU64::new(1);
        let counters = Arc::new(PipelineCounters {
            run: RUNS.fetch_add(1, Ordering::Relaxed),
            ..PipelineCounters::default()
        });
        let mut performance = self
            .performance
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(earlier) = performance.get(device_id) {
            counters.pipeline_drops_before.store(
                earlier.pipeline_drops_since_station_start(),
                Ordering::Relaxed,
            );
        }
        performance.insert(device_id.to_owned(), Arc::clone(&counters));
        counters
    }

    /// The width of the saved camera mode, px: the mode of the current
    /// equipment profile, else the saved mode of the selected camera
    /// (FR-DET-008 conversion). `None` without a saved mode.
    pub fn saved_mode_width(&self) -> Option<u32> {
        let mode = match self.snapshot().selected_device_id {
            Some(device) => self.saved_mode(&device),
            None => self.equipment().and_then(|(_, camera)| camera.mode),
        };
        mode.map(|mode| mode.width)
    }

    pub fn snapshot(&self) -> CameraSettings {
        self.settings
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// The selected camera, without a copy of the other settings.
    pub fn selected_camera(&self) -> Option<String> {
        self.settings
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .selected_device_id
            .clone()
    }

    /// True while the capture of the camera runs. [`Self::performance_for`]
    /// makes the complete diagnostics document.
    pub fn is_capturing(&self, device_id: &str) -> bool {
        self.performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(device_id)
            .is_some_and(|counters| counters.elapsed_us.load(Ordering::Acquire) == 0)
    }

    /// True when the selected camera has a calibration, that is a scale,
    /// for the target at the image size that it uses (FR-MOD-008, docs/12
    /// §3.4). A calibration of another image size gives no aim, so it is no
    /// scale (docs/10 §4.2).
    pub fn has_scale(&self, target_id: &str) -> bool {
        let settings = self.snapshot();
        settings.selected_device_id.as_deref().is_some_and(|id| {
            settings
                .calibrations
                .get(&calibration_key(id, target_id))
                .is_some_and(|camera| {
                    self.used_frame_size(id)
                        .is_none_or(|used| used == (camera.image_width, camera.image_height))
                })
        })
    }

    /// The raw frame size that the camera uses: the newest frame of a
    /// running capture, else its mode. `None` when no mode is known.
    fn used_frame_size(&self, id: &str) -> Option<(u32, u32)> {
        let running = self.is_capturing(id).then(|| self.frame_size(id)).flatten();
        running.or_else(|| self.mode_for(id).map(|mode| (mode.width, mode.height)))
    }

    pub fn save_trace_settings(
        &self,
        trace: oosst_core::trace::TraceSettings,
    ) -> Result<(), String> {
        trace.validate()?;
        self.update(|settings| settings.trace = trace)
    }

    /// Changes the settings and saves them. Nothing changes when the save
    /// fails. Equal settings are not written again.
    fn update(&self, update: impl FnOnce(&mut CameraSettings)) -> Result<(), String> {
        self.update_then(update, || ())
    }

    /// As [`Self::update`], then calls `saved` before another change of the
    /// settings can start. A failed save does not call it.
    fn update_then(
        &self,
        update: impl FnOnce(&mut CameraSettings),
        saved: impl FnOnce(),
    ) -> Result<(), String> {
        let _writer = self
            .save
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let former = self.snapshot();
        let mut settings = former.clone();
        update(&mut settings);
        if self.persist {
            let serialize = |settings: &CameraSettings| {
                serde_json::to_vec_pretty(settings).map_err(|error| error.to_string())
            };
            let serialized = serialize(&settings)?;
            let equal = serialized == serialize(&former)?;
            if equal && self.path.exists() && !self.damaged.is_marked() {
                saved();
                return Ok(());
            }
            self.damaged
                .set_aside(&self.path)
                .and_then(|()| {
                    use crate::stored_file::{replace, Access};
                    replace(&self.path, &serialized, Access::Default)
                })
                .map_err(|error| format!("Could not persist camera settings: {error}"))?;
        }
        *self
            .settings
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = settings;
        saved();
        Ok(())
    }

    fn save_device(
        &self,
        device_id: &str,
        identity: Option<oosst_core::devices::identity::DeviceIdentity>,
    ) -> Result<(), String> {
        // The current equipment profile uses the selected camera. The mode
        // and the control values of another camera do not apply to it: the
        // profile gets the last values of the selected camera (FR-PRO-002).
        // A profile without a camera keeps its values when the station has
        // none for this camera.
        let known = self.snapshot();
        let mode = known.modes.get(device_id).cloned();
        let controls = known.controls.get(device_id).cloned();
        let stored = identity.clone();
        let select = |settings: &mut CameraSettings| {
            settings.selected_device_id = Some(device_id.to_owned());
            if let Some(identity) = stored {
                settings.identities.insert(device_id.to_owned(), identity);
            }
        };
        self.update_then(select, || {
            self.update_equipment(|camera| {
                let other_camera = camera
                    .device_id
                    .as_deref()
                    .is_some_and(|id| id != device_id);
                let no_camera = camera.device_id.is_none();
                if other_camera || (no_camera && mode.is_some()) {
                    camera.mode = mode;
                }
                if other_camera || (no_camera && controls.is_some()) {
                    camera.controls = controls.unwrap_or_default();
                }
                camera.device_id = Some(device_id.to_owned());
                camera.identity = identity;
            });
        })?;
        // The link belongs to the selected camera (FR-CAP-008). A preview
        // of this camera can run already.
        if known.selected_device_id.as_deref() != Some(device_id) {
            self.link.idle();
            // The selection needs a connected camera. Without this, the
            // absence of the former camera stays until the next check.
            self.link.set_present(Some(device_id), true);
            if self.capture_delivers(device_id) {
                self.link.connected(device_id);
            }
        }
        Ok(())
    }

    /// True when the capture of the camera runs and gave a frame.
    fn capture_delivers(&self, device_id: &str) -> bool {
        self.performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(device_id)
            .is_some_and(|counters| {
                counters.elapsed_us.load(Ordering::Acquire) == 0
                    && counters.first_frame_us.load(Ordering::Relaxed) != 0
            })
    }

    /// True for the camera that is selected now.
    fn is_selected(&self, device_id: &str) -> bool {
        self.settings
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .selected_device_id
            .as_deref()
            == Some(device_id)
    }

    /// Stores the identity of an opened camera when it changed (for example
    /// a new USB port), so the next reconnect finds the camera. A camera
    /// without a stored identity gets one only when it is the selected
    /// camera (for example settings from an older station version).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    fn refresh_identity(
        &self,
        device_id: &str,
        identity: &oosst_core::devices::identity::DeviceIdentity,
    ) -> Result<(), String> {
        let (current, selected) = {
            let settings = self
                .settings
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                settings.identities.get(device_id).cloned(),
                settings.selected_device_id.as_deref() == Some(device_id),
            )
        };
        if current.as_ref() == Some(identity) || (current.is_none() && !selected) {
            return Ok(());
        }
        self.update(|settings| {
            settings
                .identities
                .insert(device_id.to_owned(), identity.clone());
        })
    }

    /// The stored camera identities by id.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    fn identities(&self) -> BTreeMap<String, oosst_core::devices::identity::DeviceIdentity> {
        self.settings
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .identities
            .clone()
    }

    /// The current equipment profile id and its camera part.
    pub fn equipment(&self) -> Option<(String, EquipmentCamera)> {
        self.equipment
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Selects a camera that is not connected, without a check. Adds its
    /// calibration of `target_id` when the store has none.
    #[cfg(test)]
    pub fn select_test_camera(&self, device_id: &str, target_id: &str, px_per_nominal_mm: f64) {
        self.save_device(device_id, None).expect("selection");
        self.update(|settings| {
            settings
                .calibrations
                .entry(calibration_key(device_id, target_id))
                .or_insert_with(|| CameraCalibration {
                    target_id: target_id.to_owned(),
                    px_per_nominal_mm,
                    image_width: 96,
                    image_height: 96,
                    zero_x_mm: 0.0,
                    zero_y_mm: 0.0,
                    quality_warning: None,
                    radius_px: None,
                    saved_unix_ms: None,
                });
        })
        .expect("calibration");
    }

    /// Makes `id` the current equipment profile without a camera part and
    /// without a save.
    #[cfg(test)]
    pub fn set_test_equipment(&self, id: &str) {
        *self
            .equipment
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some((id.to_owned(), EquipmentCamera::default()));
    }

    /// Makes `id` the current equipment profile with its camera part
    /// (FR-PRO-002). Its control values and mode apply at the next
    /// (re)open of the camera. The selection is saved in the settings file.
    pub fn set_equipment(&self, id: &str, camera: EquipmentCamera) -> Result<(), String> {
        *self
            .equipment
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((id.to_owned(), camera));
        if self.snapshot().selected_equipment_id.as_deref() == Some(id) {
            return Ok(());
        }
        // The fallback was for the saved mode of the former profile.
        self.fallback_modes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        self.update(|settings| settings.selected_equipment_id = Some(id.to_owned()))
    }

    /// The per-device values of the selected camera, as an equipment camera
    /// part. Before FR-CAP-007 the station stored the control values per
    /// camera; they become the content of the default profile.
    pub fn legacy_camera(&self) -> EquipmentCamera {
        let settings = self.snapshot();
        let device = settings.selected_device_id.clone();
        let get = |device: &String| {
            (
                settings.identities.get(device).cloned(),
                settings.modes.get(device).cloned(),
                settings.controls.get(device).cloned().unwrap_or_default(),
            )
        };
        let (identity, mode, controls) = device.as_ref().map(get).unwrap_or_default();
        EquipmentCamera {
            device_id: device,
            identity,
            mode,
            controls,
        }
    }

    /// Changes the camera part of the current profile. Returns false when
    /// no profile is current.
    fn update_equipment(&self, change: impl FnOnce(&mut EquipmentCamera)) -> bool {
        let mut equipment = self
            .equipment
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        equipment
            .as_mut()
            .map(|(_, camera)| change(camera))
            .is_some()
    }

    /// Changes the camera part of the current profile when it applies to
    /// the camera `device_id` (see [`Self::equipment_for`]). A change on
    /// another camera does not touch the profile (FR-PRO-002).
    fn update_equipment_for(&self, device_id: &str, change: impl FnOnce(&mut EquipmentCamera)) {
        self.update_equipment(|camera| {
            if camera.device_id.as_deref().is_none_or(|id| id == device_id) {
                change(camera);
            }
        });
    }

    /// The camera part of the current profile when it applies to the
    /// camera `device_id` (the profile camera, or a profile without one).
    fn equipment_for(&self, device_id: &str) -> Option<Option<EquipmentCamera>> {
        self.equipment().map(|(_, camera)| {
            camera
                .device_id
                .as_deref()
                .is_none_or(|id| id == device_id)
                .then_some(camera)
        })
    }

    /// Stores a control value in the current equipment profile
    /// (FR-CAP-007). The settings file keeps the last value per camera,
    /// which applies when no profile is current.
    fn save_control(&self, device_id: &str, control_id: &str, value: Value) -> Result<(), String> {
        let last = value.clone();
        let store = |settings: &mut CameraSettings| {
            let controls = settings.controls.entry(device_id.to_owned()).or_default();
            controls.insert(control_id.to_owned(), last);
        };
        self.update_then(store, || {
            self.update_equipment_for(device_id, |camera| {
                camera.controls.insert(control_id.to_owned(), value);
            });
            // The camera has the new value, so the former error is old.
            if let Some(errors) = self
                .reapply_errors
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get_mut(device_id)
            {
                errors.remove(control_id);
            }
        })
    }

    /// Saves the mode that the user selected. It replaces a fallback mode.
    fn save_mode(&self, device_id: &str, mode: CameraModeSetting) -> Result<(), String> {
        let last = mode.clone();
        let store = |settings: &mut CameraSettings| {
            settings.modes.insert(device_id.to_owned(), last);
        };
        self.update_then(store, || {
            self.set_fallback_mode(device_id, None);
            self.update_equipment_for(device_id, |camera| camera.mode = Some(mode));
        })
    }

    /// The saved modes for the camera, best first: the mode of the current
    /// profile, then the last mode of this camera.
    fn saved_modes(&self, device_id: &str) -> Vec<CameraModeSetting> {
        let mut modes: Vec<CameraModeSetting> = self.saved_mode(device_id).into_iter().collect();
        if let Some(last) = self.snapshot().modes.get(device_id) {
            if !modes.contains(last) {
                modes.push(last.clone());
            }
        }
        modes
    }

    /// The saved mode of the camera: the mode of the current profile, else
    /// the last mode of this camera.
    fn saved_mode(&self, device_id: &str) -> Option<CameraModeSetting> {
        self.equipment_for(device_id)
            .flatten()
            .and_then(|camera| camera.mode)
            .or_else(|| self.snapshot().modes.get(device_id).cloned())
    }

    /// The mode that the camera uses: the fallback mode, else the saved
    /// mode.
    pub(crate) fn mode_for(&self, device_id: &str) -> Option<CameraModeSetting> {
        self.fallback_mode(device_id)
            .or_else(|| self.saved_mode(device_id))
    }

    /// The mode that opened in place of the saved mode, if any.
    pub fn fallback_mode(&self, device_id: &str) -> Option<CameraModeSetting> {
        self.fallback_modes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(device_id)
            .cloned()
    }

    /// The lock that the start of a capture of this camera holds.
    fn capture_start(&self, device_id: &str) -> Arc<Mutex<()>> {
        let mut starts = self
            .capture_starts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(starts.entry(device_id.to_owned()).or_default())
    }

    /// The camera is not connected. The next open finds its modes again.
    pub fn forget_fallback_mode(&self, device_id: &str) {
        self.set_fallback_mode(device_id, None);
    }

    /// The errors of the last re-apply of the stored values of a camera.
    fn reapply_errors(&self, device_id: &str) -> BTreeMap<String, String> {
        self.reapply_errors
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(device_id)
            .cloned()
            .unwrap_or_default()
    }

    /// Keeps the errors of a re-apply, for the reads of the control list
    /// that do not write to the camera.
    fn set_reapply_errors(&self, device_id: &str, errors: BTreeMap<String, String>) {
        self.reapply_errors
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(device_id.to_owned(), errors);
    }

    fn set_fallback_mode(&self, device_id: &str, mode: Option<CameraModeSetting>) {
        let mut modes = self
            .fallback_modes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match mode {
            Some(mode) => modes.insert(device_id.to_owned(), mode),
            None => modes.remove(device_id),
        };
    }

    /// Notes the mode that the camera opened with (FR-CAP-002). A camera
    /// can lose its saved mode for a time, for example at a slower USB
    /// port. Then the saved mode stays, and the camera uses `mode` as a
    /// fallback. A camera without a saved mode of its own saves `mode`.
    #[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
    fn note_open_mode(&self, device_id: &str, mode: &CameraModeSetting) -> Result<(), String> {
        let is_mode = |saved: &CameraModeSetting| bandwidth::same_mode(saved, mode);
        if self.saved_mode(device_id).as_ref().is_some_and(is_mode) {
            self.set_fallback_mode(device_id, None);
            return Ok(());
        }
        // The mode of a profile without a camera can be from another camera.
        // It is a mode of this camera when the station knows this camera.
        let of_profile = self
            .equipment()
            .is_some_and(|(_, camera)| camera.device_id.as_deref() == Some(device_id));
        let known = self.snapshot().modes.contains_key(device_id);
        if known || (of_profile && self.saved_mode(device_id).is_some()) {
            self.set_fallback_mode(device_id, Some(mode.clone()));
            return Ok(());
        }
        self.save_mode(device_id, mode.clone())
    }

    /// The saved mode and the mode in use, while the camera uses a fallback
    /// mode (A10).
    pub fn mode_fallback(&self, device_id: &str) -> Option<(CameraModeSetting, CameraModeSetting)> {
        Some((self.saved_mode(device_id)?, self.fallback_mode(device_id)?))
    }

    fn save_calibration(
        &self,
        device_id: &str,
        calibration: CameraCalibration,
    ) -> Result<(), String> {
        self.update(|settings| {
            settings.calibrations.insert(
                calibration_key(device_id, &calibration.target_id),
                calibration,
            );
        })
    }

    fn save_zero(
        &self,
        device_id: &str,
        target_id: &str,
        zero_x_mm: f64,
        zero_y_mm: f64,
    ) -> Result<CameraCalibration, String> {
        if !zero_x_mm.is_finite() || !zero_y_mm.is_finite() {
            return Err("Calibration zero must be finite".to_owned());
        }
        if zero_x_mm.abs() > 500.0 || zero_y_mm.abs() > 500.0 {
            return Err("Calibration zero must be within 500 mm in either direction".to_owned());
        }
        let key = calibration_key(device_id, target_id);
        let mut updated = None;
        self.update(|settings| {
            if let Some(calibration) = settings.calibrations.get_mut(&key) {
                calibration.zero_x_mm = zero_x_mm;
                calibration.zero_y_mm = zero_y_mm;
                calibration.saved_unix_ms = Some(unix_ms_now());
                updated = Some(calibration.clone());
            }
        })?;
        updated.ok_or_else(|| "Lock the camera scale for this target first".to_owned())
    }

    pub(crate) fn calibration_for(
        &self,
        device_id: &str,
        target_id: &str,
    ) -> Option<CameraCalibration> {
        self.snapshot()
            .calibrations
            .get(&calibration_key(device_id, target_id))
            .cloned()
    }

    fn saved_controls(&self, device_id: &str) -> BTreeMap<String, Value> {
        if let Some(camera) = self.equipment_for(device_id) {
            return camera.map(|camera| camera.controls).unwrap_or_default();
        }
        self.snapshot()
            .controls
            .get(device_id)
            .cloned()
            .unwrap_or_default()
    }
}

fn calibration_key(device_id: &str, target_id: &str) -> String {
    format!("{device_id}|{target_id}")
}

fn settings_path() -> PathBuf {
    settings_path_in(&crate::locations::current().config_dir)
}

/// The camera settings file of the settings folder `config_dir`, or the
/// `OOSST_SETTINGS_PATH` override.
fn settings_path_in(config_dir: &std::path::Path) -> PathBuf {
    if let Some(path) = std::env::var_os("OOSST_SETTINGS_PATH") {
        return PathBuf::from(path);
    }
    config_dir.join("station-settings.v1.json")
}

/// The width of the saved mode of the selected camera in the camera
/// settings file of `config_dir`, px. The app settings load before the
/// camera settings; the conversion of the former px detection settings
/// needs this width (FR-DET-008). `None` without a file, a selected
/// camera or a saved mode.
pub fn saved_mode_width_in(config_dir: &std::path::Path) -> Option<u32> {
    let text = std::fs::read(settings_path_in(config_dir)).ok()?;
    let settings: CameraSettings = serde_json::from_slice(&text).ok()?;
    let device = settings.selected_device_id?;
    settings.modes.get(&device).map(|mode| mode.width)
}

#[derive(Serialize)]
pub struct CameraDevice {
    pub id: String,
    pub name: String,
    pub path: String,
    pub bus: Option<String>,
    pub driver: Option<String>,
    pub available: bool,
    pub diagnostic: Option<String>,
    /// Name, USB vendor:product, serial number and port (FR-CAP-001).
    pub identity: Option<oosst_core::devices::identity::DeviceIdentity>,
    /// USB link speed, Mbit/s (480 = USB 2.0), when known.
    pub usb_speed_mbps: Option<u32>,
}

#[derive(Serialize)]
pub struct CameraControl {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub minimum: i64,
    pub maximum: i64,
    pub step: u64,
    pub default: i64,
    pub current: Value,
    pub read_only: bool,
    pub inactive: bool,
    pub grabbed: bool,
    /// Why the control cannot be changed now (docs/13 §7.1), for example
    /// "Inactive while Auto Exposure is on".
    pub disabled_reason: Option<String>,
    pub menu: Option<Vec<String>>,
    pub saved_value: Option<Value>,
    pub reapply_error: Option<String>,
}

mod adapter;
mod find_target;
mod jpeg;
mod pipeline;
mod platform;
mod preview_loop;
mod read_loop;
mod vision_loop;

/// The platform camera adapter: V4L2 on Linux (docs/14 §8.1).
#[cfg(target_os = "linux")]
#[path = "camera/v4l2.rs"]
mod native;

/// Opens a V4L2 mode: the format, then the frame interval (FR-CAP-002).
#[cfg(target_os = "linux")]
#[path = "camera/v4l2_mode.rs"]
mod v4l2_mode;

/// The platform camera adapter: Media Foundation on Windows (ADR-019).
#[cfg(windows)]
#[path = "camera/media_foundation/mod.rs"]
mod native;

/// The platform camera adapter of other platforms (docs/21 Q-PLAT-2).
#[cfg(not(any(target_os = "linux", windows)))]
#[path = "camera/native_other.rs"]
mod native;

/// Whether the camera is connected now, and its identity (connected, or
/// stored). Reads only sysfs and `/dev`; it does not open the device
/// (FR-CAP-008).
pub fn presence(
    settings: &CameraSettingsStore,
    device_id: &str,
) -> (bool, Option<oosst_core::devices::identity::DeviceIdentity>) {
    if let Some(simulator) = settings.simulator() {
        let device = simulator.camera_device();
        return (
            device_id == crate::sim::CAMERA_ID && device.available,
            device.identity,
        );
    }
    match platform::presence(device_id, settings) {
        Some(identity) => (true, Some(identity)),
        None => (
            false,
            settings.snapshot().identities.get(device_id).cloned(),
        ),
    }
}

/// Selects the camera and stores its identity (FR-CAP-001), so the
/// station finds it again after a restart or a renumbering.
pub fn select_device(settings: &CameraSettingsStore, device_id: &str) -> Result<(), String> {
    let device = enumerate(settings)?
        .into_iter()
        .find(|device| device.id == device_id && device.available)
        .ok_or_else(|| format!("Camera {device_id} is not connected"))?;
    settings.save_device(device_id, device.identity)
}

pub use find_target::{capture_aim, detect_target, detection_quality, lock_scale, set_zero};
pub use platform::{ensure_session_capture, stream_preview};

#[cfg(test)]
mod capture_tests;
