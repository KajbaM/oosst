//! The counters and the newest results of one capture (FR-CAP-003, A10).
//! The vision thread writes them without a lock (A4).

use super::{damage_log, debug, frame_time, radius_tail, LatestLumaFrame, SourceFormat};
use oosst_core::devices::damage::DamageCheck;
use serde_json::Value;
use std::{
    sync::{
        atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering},
        Arc,
    },
    time::Instant,
};

/// The bin width of the arrival latency histogram, µs.
pub(crate) const ARRIVAL_BIN_US: u64 = 500;

/// Bins of 0.5 ms; the last bin holds 31.5 ms and more.
pub(crate) const ARRIVAL_BINS: usize = 64;

/// A lock-free histogram of the frame arrival latency (FR-CAP-003). The
/// vision thread records into it without a lock or an allocation (A4).
pub(super) struct ArrivalHistogram {
    pub(super) bins: [AtomicU64; ARRIVAL_BINS],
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
    pub(super) fn record(&self, latency_us: i64) {
        let bin = usize::try_from(latency_us.max(0) as u64 / ARRIVAL_BIN_US).unwrap_or(usize::MAX);
        self.bins[bin.min(ARRIVAL_BINS - 1)].fetch_add(1, Ordering::Relaxed);
    }

    pub(super) fn counts(&self) -> Vec<u64> {
        self.bins
            .iter()
            .map(|bin| bin.load(Ordering::Relaxed))
            .collect()
    }
}

pub(super) struct PipelineCounters {
    pub(super) session_capture: AtomicBool,
    /// The source gives each frame without a drop: a replay or `record-raw`
    /// (FR-DATA-009). Its frames can be late on a loaded computer.
    pub(super) lossless: AtomicBool,
    /// The capture stops and starts again, for a new mode (FR-CAP-002).
    pub(super) reopen: AtomicBool,
    /// The format of the open camera.
    pub(super) format: std::sync::OnceLock<SourceFormat>,
    /// The last released samples; the sample `seq` is in the slot
    /// `seq % len`.
    pub(super) history: Vec<arc_swap::ArcSwapOption<TimedDetection>>,
    /// The number of the newest released sample + 1; 0 before the first
    /// one. The vision thread writes it after the slot of the sample.
    pub(super) released_end: AtomicU64,
    /// The valid sample that the tracker holds for look-ahead after the
    /// newest frame (FR-DET-009, docs/08 §6.2), if any.
    pub(super) held: arc_swap::ArcSwapOption<TimedDetection>,
    pub(super) latest_frame: arc_swap::ArcSwapOption<LatestLumaFrame>,
    pub(super) started_at: Instant,
    pub(super) elapsed_us: AtomicU64,
    pub(super) captured: AtomicU64,
    pub(super) processed: AtomicU64,
    pub(super) detected: AtomicU64,
    pub(super) driver_gaps: AtomicU64,
    /// Frames whose driver number did not increase (a repeat or a new start
    /// of the driver count). The station keeps these frames (A10).
    pub(super) driver_sequence_anomalies: AtomicU64,
    pub(super) pipeline_drops: AtomicU64,
    /// The pipeline drops of the earlier starts of the pipeline of this
    /// camera since the station started (A10, `drop-count-restart`). A new
    /// start sets the other counters to zero; this count keeps the drops.
    pub(super) pipeline_drops_before: AtomicU64,
    /// The number of this capture run. It is different for each start of a
    /// capture, also on another camera.
    pub(super) run: u64,
    pub(super) decode_errors: AtomicU64,
    /// The damaged frames of the last measurement, and why the station
    /// refused the last one (FR-CAP-013).
    pub(super) damage: arc_swap::ArcSwapOption<damage_log::DamageReport>,
    /// The part of the camera frames that the pipeline dropped in the last
    /// measurement (FR-CAP-016).
    pub(super) overload: arc_swap::ArcSwapOption<DamageCheck>,
    pub(super) preview_superseded: AtomicU64,
    pub(super) preview_sent: AtomicU64,
    /// Preview frames that a client of the running capture did not get,
    /// because it read too slowly (A10). The camera lost no frame, so `drops`
    /// of the `perf` message does not have this count.
    pub(super) preview_skipped: AtomicU64,
    pub(super) preview_errors: AtomicU64,
    pub(super) backpressure_drops: AtomicU64,
    pub(super) processing_us: AtomicU64,
    /// The longest processing time of a frame since the capture thread read
    /// this value, µs. It is for the log line of a lost frame (FR-CAP-016).
    pub(super) processing_max_us: AtomicU64,
    /// The helper threads that decode frames now (NFR-PERF-018).
    pub(super) decode_helpers: AtomicU64,
    pub(super) last_processed_sequence: AtomicU64,
    pub(super) last_driver_timestamp_us: AtomicI64,
    /// Frames timed by the arrival time: no usable driver timestamp
    /// (FR-CAP-003, A10).
    pub(super) timestamp_fallbacks: AtomicU64,
    /// Frames timed by the driver timestamp without the mid-exposure
    /// correction: the exposure time is not known (FR-CAP-003, A10).
    pub(super) exposure_unknown: AtomicU64,
    /// Arrival time minus frame time of the frames with a driver time
    /// (FR-CAP-003): cumulative counts per bin.
    pub(super) arrival_latency: ArrivalHistogram,
    /// Latest tracker counters (gating, spikes, drops), for diagnostics.
    pub(super) tracker: arc_swap::ArcSwapOption<oosst_core::vision::TrackerCounters>,
    /// The scale hints of the current tracker configuration: expected
    /// radius and radius gate (docs/10 §4.2), for diagnostics.
    pub(super) tracker_scale: arc_swap::ArcSwapOption<oosst_core::vision::ScaleHints>,
    /// Latest per-method detector work counters (FR-SET-004), copied from
    /// the vision worker's detector after each frame.
    pub(super) detection: arc_swap::ArcSwapOption<DetectionSnapshot>,
    /// Latest light modulation report of the vision worker (FR-PAR-011).
    pub(crate) flicker: arc_swap::ArcSwapOption<oosst_core::vision::flicker::FlickerReport>,
    /// Latest image-quality metrics of the tracked circle (FR-CAL-003).
    /// `None` before a detection and after a lost target.
    pub(crate) image_quality: arc_swap::ArcSwapOption<oosst_core::vision::quality::ImageQuality>,
    /// Nominal frame period of the opened mode, µs (0 before the open).
    pub(super) period_us: AtomicI64,
    /// Delivered frames per second over the last 2 s (FR-CAP-012), as
    /// `f64` bits; NaN until the window spans 1 s.
    pub(super) delivered_fps_bits: AtomicU64,
    /// Why the capture stopped, when it stopped with an error.
    pub(super) error: arc_swap::ArcSwapOption<String>,
    /// Samples that the vision thread overwrote in the history ring before
    /// the input loop forwarded them to the session actor (A10).
    pub(super) forward_overruns: AtomicU64,
    /// The end of the samples that the input loop has read.
    pub(super) forwarded_end: AtomicU64,
    /// Time from the device open to the first frame, µs (0 before it).
    pub(super) first_frame_us: AtomicU64,
    /// Time from the device open to the newest frame read, µs (0 before the
    /// first one). The stall check uses it (docs/08 §7).
    pub(super) last_read_us: AtomicU64,
    /// Longest time between two frame reads of the capture thread, µs. A
    /// long pause makes the driver drop frames (A10).
    pub(super) max_read_gap_us: AtomicU64,
    /// Longest wait of a frame in the queue before the vision thread, µs
    /// (A10). It shows a vision thread that did not get CPU time.
    pub(super) max_queue_wait_us: AtomicU64,
    /// The vision thread runs at the raised priority (NFR-PERF-011).
    pub(super) vision_priority_raised: std::sync::atomic::AtomicBool,
    /// Debug channel counters (FR-DET-012).
    pub(super) debug: debug::DebugCounters,
    /// The measured disc radius of the last 10 s (FR-DET-014).
    pub(super) radius: radius_tail::RadiusTail,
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
            overload: arc_swap::ArcSwapOption::empty(),
            preview_superseded: AtomicU64::new(0),
            preview_sent: AtomicU64::new(0),
            preview_skipped: AtomicU64::new(0),
            preview_errors: AtomicU64::new(0),
            backpressure_drops: AtomicU64::new(0),
            processing_us: AtomicU64::new(0),
            processing_max_us: AtomicU64::new(0),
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
            forwarded_end: AtomicU64::new(0),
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

impl PipelineCounters {
    /// The time from the start of the pipeline to `at`, ms.
    pub(super) fn start_ms(&self, at: Instant) -> u32 {
        let ms = at.saturating_duration_since(self.started_at).as_millis();
        u32::try_from(ms).unwrap_or(u32::MAX)
    }

    /// Stores one tracker call's output for the input loop: the released
    /// samples in the history ring (A4: overwrite the oldest, never wait),
    /// then the held sample. `at` maps a sample time to its instant. The
    /// held sample is stored last, so a reader that loads it first also
    /// finds every sample released before it (FR-DET-009).
    pub(super) fn record_released(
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
    pub(super) fn note_read(&self, at: Instant) {
        let us = at.saturating_duration_since(self.started_at).as_micros();
        let us = u64::try_from(us).unwrap_or(u64::MAX).max(1);
        self.last_read_us.store(us, Ordering::Release);
    }

    /// When the capture thread read the newest frame.
    pub(super) fn last_read_at(&self) -> Option<Instant> {
        let us = self.last_read_us.load(Ordering::Acquire);
        (us > 0).then(|| self.started_at + std::time::Duration::from_micros(us))
    }

    /// Puts a released sample in the history ring.
    pub(super) fn keep_released(&self, detection: TimedDetection) {
        let seq = detection.sample.seq;
        self.slot(seq).store(Some(Arc::new(detection)));
        self.last_processed_sequence.store(seq, Ordering::Relaxed);
        self.released_end.store(seq + 1, Ordering::Release);
    }

    pub(super) fn slot(&self, seq: u64) -> &arc_swap::ArcSwapOption<TimedDetection> {
        &self.history[seq as usize % self.history.len()]
    }

    /// The newest released sample.
    pub(super) fn newest_released(&self) -> Option<Arc<TimedDetection>> {
        let newest = self.released_end.load(Ordering::Acquire).checked_sub(1)?;
        self.slot(newest).load_full()
    }

    /// True when a session reads the samples and half of the history ring
    /// waits for the input loop. The vision thread of a lossless source then
    /// waits (FR-DATA-009): the other half holds the samples that the
    /// tracker releases as one group.
    pub(super) fn reader_is_late(&self) -> bool {
        let waiting = self
            .released_end
            .load(Ordering::Acquire)
            .saturating_sub(self.forwarded_end.load(Ordering::Acquire));
        waiting >= self.history.len() as u64 / 2 && self.session_capture.load(Ordering::Acquire)
    }

    /// The released samples after the number `after`, or all samples in the
    /// ring, in sequence order. It reads only the slots of these samples:
    /// the input loop calls it some hundred times each second.
    pub(super) fn released_since(&self, after: Option<u64>) -> Released {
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

impl PipelineCounters {
    /// Counts the timestamp fallbacks (FR-CAP-003, A10), and records the arrival latency of a
    /// frame with a driver time. `arrival_us` is the arrival time on the
    /// session clock.
    pub(super) fn count_frame_time(&self, time: &frame_time::FrameTime, arrival_us: i64) {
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
    pub(super) fn requested_fps(&self) -> f64 {
        match self.period_us.load(Ordering::Relaxed) {
            0 => f64::NAN,
            period_us => 1e6 / period_us as f64,
        }
    }

    /// The largest age of the newest frame while the station keeps up with
    /// the camera: 100 ms, and at least two periods of the delivered rate.
    /// In weak light, automatic exposure can lower the rate to 5 fps. The
    /// limit is at most 1 s: an older frame can show a former aim.
    pub(super) fn fresh_limit(&self) -> std::time::Duration {
        let delivered = f64::from_bits(self.delivered_fps_bits.load(Ordering::Relaxed));
        let two_periods = std::time::Duration::try_from_secs_f64(2.0 / delivered);
        two_periods.unwrap_or_default().clamp(
            std::time::Duration::from_millis(100),
            std::time::Duration::from_secs(1),
        )
    }

    /// The decision about the delivered rate (FR-CAP-012); `None` before
    /// the measurement.
    pub(super) fn rate_check(&self, warn_pct: f64) -> Option<oosst_core::devices::rate::RateCheck> {
        let delivered = f64::from_bits(self.delivered_fps_bits.load(Ordering::Relaxed));
        oosst_core::devices::rate::check_rate(self.requested_fps(), delivered, warn_pct)
    }

    /// The requested and delivered rates (FR-CAP-012). `low` is true when
    /// the delivered rate is below `warn_pct` % of the requested rate, and
    /// `high` when it is above `200 - warn_pct` %.
    pub(super) fn rate(&self, warn_pct: f64) -> Value {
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
    pub(super) fn pipeline_drops_since_station_start(&self) -> u64 {
        self.pipeline_drops_before.load(Ordering::Relaxed)
            + self.pipeline_drops.load(Ordering::Relaxed)
    }

    pub(super) fn snapshot(&self, warn_pct: f64) -> Value {
        let ended_us = self.elapsed_us.load(Ordering::Acquire);
        let seconds = if ended_us == 0 {
            self.started_at.elapsed().as_secs_f64()
        } else {
            ended_us as f64 / 1_000_000.0
        }
        .max(0.000001);
        let captured = self.captured.load(Ordering::Relaxed);
        let processed = self.processed.load(Ordering::Relaxed);
        let mut snapshot = serde_json::json!({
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
        });
        // Not in the macro above: it is at its recursion limit. A capture
        // that ended has no current value.
        let overload = self.overload.load_full().filter(|_| ended_us == 0);
        snapshot["overload"] = overload.map_or(Value::Null, |check| {
            serde_json::json!({
                "frames": check.frames,
                "dropped": check.damaged,
                "pct": check.pct,
                "warn": check.warn,
            })
        });
        snapshot
    }
}

/// The longest time without a sample while the camera still gives frames
/// (docs/08 §7).
pub(super) const LATE_SAMPLES: std::time::Duration = std::time::Duration::from_secs(1);

pub(super) struct TimedDetection {
    pub(super) at: Instant,
    /// The end of the tracker call that released the sample (the aim
    /// latency stages, `shot-work-flat` design D1).
    pub(super) vision_end: Instant,
    /// The tracker's released sample (docs/08 §8.1); only VALID samples
    /// carry a usable centre.
    pub(super) sample: oosst_core::vision::AimSample,
    /// The tracker joined this valid sample to the previous valid sample
    /// across a short gap (FR-DET-010, docs/08 §6.3).
    pub(super) interpolated_join: bool,
    pub(super) width: u32,
    pub(super) height: u32,
}

impl TimedDetection {
    /// Raw-image centre of a valid sample (docs/10 §2 coordinates).
    pub(super) fn centre(&self) -> Option<(f64, f64)> {
        self.sample
            .is_valid()
            .then(|| (f64::from(self.sample.u_px), f64::from(self.sample.v_px)))
    }
}

/// The answer of [`PipelineCounters::released_since`].
pub(super) struct Released {
    pub(super) samples: Vec<Arc<TimedDetection>>,
    /// The number of the newest released sample of the capture run.
    pub(super) newest: Option<u64>,
    /// Samples that the vision thread overwrote before the read (A10).
    pub(super) overwritten: u64,
}

/// The vision worker's detector settings and work counters since those
/// settings last changed (docs/08 §5, docs/17 performance endpoint).
pub(super) struct DetectionSnapshot {
    pub(super) settings: oosst_core::settings::DetectorSettings,
    pub(super) stats: oosst_core::vision::fusion::FusionStats,
    /// Methods the station built a detector for (D1–D3).
    pub(super) available: [bool; 3],
    /// The newest run of each method (FR-DET-014).
    pub(super) last: [Option<oosst_core::vision::fusion::LastRun>; 3],
}

pub(super) const DETECTION_METHODS: [(&str, oosst_core::vision::Method); 3] = [
    ("D1", oosst_core::vision::Method::D1),
    ("D2", oosst_core::vision::Method::D2),
    ("D3", oosst_core::vision::Method::D3),
];

impl DetectionSnapshot {
    pub(super) fn of(detector: &oosst_core::vision::fusion::FusedDetector) -> Self {
        Self {
            settings: detector.settings().clone(),
            stats: detector.stats(),
            available: DETECTION_METHODS.map(|(_, method)| detector.has(method)),
            last: DETECTION_METHODS.map(|(_, method)| detector.last_run(method)),
        }
    }

    pub(super) fn to_json(&self) -> Value {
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
