//! The loop of the vision thread: decode, tracking, and the reports that
//! come from each frame (docs/08 §1, docs/14 §3).

use super::aim::CalibrationVersions;
use super::damage_log::DamageLog;
use super::debug::DebugItem;
use super::decode_ahead::{Decoded, Decoder, Format};
use super::frame_time::{frame_time, FrameTime};
use super::pipeline::{push_latest, session_instant, session_us, FaultOnPanic, Pipeline};
use super::{CameraSettingsStore, DetectionSnapshot, LatestLumaFrame, RawFrame};
use crate::thread_priority::{raise, raise_and_tell, raise_started, Class};
use crossbeam_utils::thread::Scope;
use oosst_core::{
    settings::Settings,
    vision::{
        flicker::{subsampled_mean, FlickerDetector},
        fusion::FusedDetector,
        quality::{QualityMeter, QualityUpdate},
        search::FrameSearch,
        LumaFrame, Released, ScaleHints, Tracker,
    },
};
use std::{
    sync::{atomic::Ordering, Arc},
    thread::Thread,
    time::{Duration, Instant},
};

/// The longest wait of the vision thread for a frame. A frame and the end of
/// the capture wake the thread at once.
const VISION_PARK: Duration = Duration::from_millis(20);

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
pub(super) fn same_detection(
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

/// Decodes and tracks each captured frame until the capture ends and no
/// frame waits.
pub(super) fn run<'env>(pipeline: &'env Pipeline<'env>, scope: &Scope<'env>) {
    let counters = Arc::clone(&pipeline.counters);
    let raised = move || {
        counters
            .vision_priority_raised
            .store(true, Ordering::Relaxed)
    };
    if raise_and_tell(Class::High, raised.clone()) {
        raised();
    }
    let mut vision = Vision::new(pipeline);
    let format = Format {
        width: pipeline.format.width,
        height: pipeline.format.height,
        stride: pipeline.format.stride,
        fourcc: &pipeline.format.fourcc,
        period_us: pipeline.format.period_us,
    };
    let processors = std::thread::available_parallelism().map_or(1, usize::from);
    let mut decoder = Decoder::new(&pipeline.decode, format, processors, |number| {
        start_helper(pipeline, scope, format, number)
    });
    pipeline.vision_ready.store(true, Ordering::Release);
    while pipeline.running.load(Ordering::Acquire)
        || !pipeline.captured.is_empty()
        || decoder.has_frames()
    {
        // A helper thread that stopped gives no frame back.
        if pipeline.fault.load(Ordering::Acquire) {
            break;
        }
        // The capture thread wakes this thread with each frame.
        let Some(decoded) = decoder.next(&pipeline.captured, vision.app.camera.y16_bits) else {
            std::thread::park_timeout(VISION_PARK);
            continue;
        };
        vision.frame(decoded, &mut decoder);
    }
    vision.finish();
}

/// Starts a decode thread. `None` when the system refuses it.
fn start_helper<'env>(
    pipeline: &'env Pipeline<'env>,
    scope: &Scope<'env>,
    format: Format<'env>,
    number: usize,
) -> Option<Thread> {
    let helper = scope
        .builder()
        .name(format!("cam-decode-{number}"))
        .spawn(move |_| {
            let _fault = FaultOnPanic(&pipeline.fault);
            raise(Class::High);
            pipeline.decode.help(format);
        })
        .inspect_err(|error| tracing::warn!(%error, "Could not start a decode thread"))
        .ok()?;
    raise_started(&helper, Class::High);
    Some(helper.thread().clone())
}

/// The state of the vision thread.
struct Vision<'p> {
    pipeline: &'p Pipeline<'p>,
    app: Arc<Settings>,
    target: Option<Arc<String>>,
    measuring: bool,
    /// A new calibration version rebuilds the configuration (FR-CAL-015).
    /// Only the `Arc` is compared (A4).
    versions: Arc<CalibrationVersions>,
    tracker: Tracker,
    /// The scale hints are visible in diagnostics (docs/10 §4.2).
    scale: ScaleHints,
    detector: FusedDetector,
    search: FrameSearch,
    /// Frame means for the flicker check (FR-PAR-011).
    flicker: FlickerDetector,
    flicker_frames: u32,
    quality_meter: QualityMeter,
    damage: DamageLog<'p>,
}

impl<'p> Vision<'p> {
    fn new(pipeline: &'p Pipeline<'p>) -> Self {
        let settings = pipeline.settings;
        let app = settings.tracking.app.load_full();
        let target = settings.tracking.target_id.load_full();
        let measuring = settings.tracking.measure_radius.load(Ordering::Acquire);
        let versions = settings.calibration_versions();
        let tracker = Tracker::new(tracker_config(
            settings,
            pipeline.id,
            &app,
            target.as_deref(),
            pipeline.format.period_us,
            (pipeline.format.width, pipeline.format.height),
            measuring,
        ));
        let scale = tracker.config().scale;
        pipeline.counters.tracker_scale.store(Some(Arc::new(scale)));
        Self {
            detector: build_detector(&app),
            search: FrameSearch::from_settings(&app),
            flicker: FlickerDetector::default(),
            flicker_frames: 0,
            quality_meter: QualityMeter::default(),
            damage: DamageLog::new(pipeline.id),
            pipeline,
            app,
            target,
            measuring,
            versions,
            tracker,
            scale,
        }
    }

    /// Tracks one frame and publishes its results.
    fn frame<S: FnMut(usize) -> Option<Thread>>(
        &mut self,
        decoded: Decoded,
        decoder: &mut Decoder<'_, S>,
    ) {
        let Decoded {
            number: sequence,
            frame,
            luma,
            problem,
            decode_us,
            waited_us,
        } = decoded;
        let pipeline = self.pipeline;
        let counters = &*pipeline.counters;
        let (width, height) = (pipeline.format.width, pipeline.format.height);
        counters
            .max_queue_wait_us
            .fetch_max(waited_us, Ordering::Relaxed);
        // Test hook of `replay` and `record-raw --simulate`: a slow
        // vision thread (FR-DATA-009, docs/19 §3.2). Only a
        // lossless source reads it.
        if pipeline.lossless {
            let delay_us = pipeline.settings.replay_vision_delay_us();
            if delay_us > 0 {
                std::thread::sleep(Duration::from_micros(delay_us));
            }
            // The input loop can wait for a slow disk. The vision thread
            // then waits too, so it overwrites no sample that the input
            // loop did not read (FR-DATA-009). A live source never waits
            // (A4).
            while counters.reader_is_late()
                && pipeline.running.load(Ordering::Acquire)
                && !pipeline.fault.load(Ordering::Acquire)
            {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        let processing_started_at = Instant::now();
        self.follow_settings();
        let arrival_us = session_us(pipeline.started_at, frame.arrived_at);
        self.damage
            .push(counters, arrival_us, &frame, problem.as_deref());
        let good = problem
            .is_none()
            .then(|| LumaFrame::packed(width, height, &luma))
            .flatten();
        let Some(luma_frame) = good else {
            counters.decode_errors.fetch_add(1, Ordering::Relaxed);
            decoder.give_back(luma);
            return;
        };
        // Mid-exposure driver time, else the arrival time with the
        // fallback counted (FR-CAP-003).
        let time = frame_time(
            frame.stamp,
            frame.exposure_us,
            pipeline.driver_origin_us,
            arrival_us,
        );
        counters.count_frame_time(&time, arrival_us);
        self.record_raw(&frame, &time, sequence);
        self.check_flicker(&luma, &time);
        // One atomic read; no debug work without a client mode
        // (FR-DET-012, A4).
        let debug_request = pipeline.settings.tracking.debug.request();
        if let Some(request) = debug_request {
            self.detector.request_debug(request);
        }
        // A full-frame search of a large frame uses a reduced
        // image first (FR-DET-015). The debug view needs the detector run
        // of each frame.
        let search = if debug_request.is_some() {
            self.search.with(&self.detector)
        } else {
            self.search.in_stream(&self.detector)
        };
        let released = self.tracker.process(
            &luma_frame,
            time.t_us,
            sequence,
            &self.detector,
            Some(&search),
        );
        self.measure_quality(&luma_frame, &released, &frame, &time, sequence);
        if debug_request.is_some() {
            self.send_debug(sequence, time.t_us);
        }
        let used_us = decode_us + processing_started_at.elapsed().as_micros() as u64;
        counters.processing_us.fetch_add(used_us, Ordering::Relaxed);
        counters
            .processing_max_us
            .fetch_max(used_us, Ordering::Relaxed);
        decoder.record(used_us, pipeline.captured.len());
        counters
            .decode_helpers
            .store(decoder.helpers() as u64, Ordering::Relaxed);
        counters.processed.fetch_add(1, Ordering::Relaxed);
        self.publish_samples(&released);
        counters
            .tracker
            .store(Some(Arc::new(*self.tracker.counters())));
        counters
            .detection
            .store(Some(Arc::new(DetectionSnapshot::of(&self.detector))));
        counters
            .last_driver_timestamp_us
            .store(frame.stamp.map_or(0, |stamp| stamp.t_us), Ordering::Relaxed);
        let latest = Arc::new(LatestLumaFrame {
            luma,
            mjpeg: (pipeline.format.fourcc == "MJPG").then_some(frame.bytes),
            width,
            height,
            arrived_at: frame.arrived_at,
            at: session_instant(pipeline.started_at, time.t_us),
            disc: disc_of(&released, sequence),
        });
        if push_latest(&pipeline.preview, Arc::clone(&latest)) {
            counters.preview_superseded.fetch_add(1, Ordering::Relaxed);
        }
        // Push the preview first: it releases the preview's
        // reference to the earlier frame, so its buffer is free
        // for the next frame more often. The luma buffer of a frame is the
        // buffer of an earlier frame when no reader holds that frame (A4).
        if let Some(previous) = counters.latest_frame.swap(Some(latest)) {
            if let Ok(previous) = Arc::try_unwrap(previous) {
                decoder.give_back(previous.luma);
            }
        }
    }

    /// Uses the settings, the target and the calibration of this moment.
    fn follow_settings(&mut self) {
        let pipeline = self.pipeline;
        let settings = pipeline.settings;
        let app = settings.tracking.app.load_full();
        let target = settings.tracking.target_id.load_full();
        let measuring = settings.tracking.measure_radius.load(Ordering::Acquire);
        let versions = settings.calibration_versions();
        let same_app = Arc::ptr_eq(&app, &self.app);
        if same_app
            && target == self.target
            && measuring == self.measuring
            && Arc::ptr_eq(&versions, &self.versions)
        {
            return;
        }
        if !same_app {
            let kept = same_detection(&app, &self.app).then(|| self.detector.stats());
            self.detector = build_detector(&app);
            self.search = FrameSearch::from_settings(&app);
            // Counters restart when the detection settings
            // change, so they show the new choice's cost.
            if let Some(stats) = kept {
                self.detector.restore_stats(stats);
            }
        }
        (self.app, self.target, self.measuring, self.versions) = (app, target, measuring, versions);
        self.tracker.set_config(tracker_config(
            settings,
            pipeline.id,
            &self.app,
            self.target.as_deref(),
            pipeline.format.period_us,
            (pipeline.format.width, pipeline.format.height),
            measuring,
        ));
        if self.tracker.config().scale != self.scale {
            self.scale = self.tracker.config().scale;
            pipeline
                .counters
                .tracker_scale
                .store(Some(Arc::new(self.scale)));
        }
    }

    /// `record-raw` (FR-DATA-009): a copy of the frame as captured goes to
    /// the bounded recorder queue. It never waits (A4), except in a lossless
    /// recording of the simulated camera.
    fn record_raw(&self, frame: &RawFrame, time: &FrameTime, sequence: u64) {
        let pipeline = self.pipeline;
        let recorder = pipeline.settings.recorder.load();
        let Some(tap) = recorder.as_ref() else {
            return;
        };
        let format = &pipeline.format;
        let Some(pixel) = oosst_core::dataset::FrameFormat::from_fourcc(&format.fourcc) else {
            return;
        };
        tap.push_frame(
            pipeline.started_at,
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

    /// The flicker check. The report is made every 25 frames; the mean uses
    /// every 8th pixel (A4).
    fn check_flicker(&mut self, luma: &[u8], time: &FrameTime) {
        let format = &self.pipeline.format;
        let Some(mean) = subsampled_mean(luma, format.width as usize, format.height as usize, 8)
        else {
            return;
        };
        self.flicker.push(time.t_us, mean);
        self.flicker_frames = self.flicker_frames.wrapping_add(1);
        if self.flicker_frames.is_multiple_of(25) {
            let report = self.flicker.report(self.app.ui.footer.flicker_warn_pct);
            self.pipeline.counters.flicker.store(report.map(Arc::new));
        }
    }

    /// Image quality of the circle in this frame (FR-CAL-003).
    fn measure_quality(
        &mut self,
        luma: &LumaFrame<'_>,
        released: &Released,
        frame: &RawFrame,
        time: &FrameTime,
        sequence: u64,
    ) {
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
        let quality = &self.pipeline.counters.image_quality;
        let exposure_us = frame.exposure_us.map(f64::from);
        match self
            .quality_meter
            .update(luma, time.t_us, circle, exposure_us)
        {
            QualityUpdate::Keep => {}
            QualityUpdate::Lost => quality.store(None),
            QualityUpdate::New(new) => quality.store(Some(Arc::new(new))),
        }
    }

    /// Gives the debug data of the frame to the preview thread (FR-DET-012).
    fn send_debug(&self, seq: u64, t_us: i64) {
        let Some(frame) = self.detector.take_debug() else {
            return;
        };
        let counters = &self.pipeline.counters.debug;
        counters.frames.fetch_add(1, Ordering::Relaxed);
        let item = DebugItem {
            seq,
            t_us,
            width: self.pipeline.format.width,
            height: self.pipeline.format.height,
            frame,
        };
        if push_latest(&self.pipeline.debug, item) {
            counters.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Gives the released samples to the session. They lag one frame (spike
    /// look-ahead). The sample time is the frame time of its own frame.
    fn publish_samples(&self, released: &Released) {
        let pipeline = self.pipeline;
        pipeline.counters.record_released(
            released,
            |t_us| session_instant(pipeline.started_at, t_us),
            (pipeline.format.width, pipeline.format.height),
        );
        pipeline.settings.tracking.samples_ready.notify_one();
    }

    /// No frame comes after the last one, so its sample does not wait for
    /// the look-ahead (docs/08 §6.2).
    fn finish(mut self) {
        let last = self.tracker.flush();
        if last.iter().next().is_some() {
            self.publish_samples(&last);
        }
    }
}
