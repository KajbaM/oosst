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

mod devices;
mod source;

use devices::simulator_for;
pub use devices::{controls, enumerate, modes, set_control, set_mode};
pub use source::{FrameSource, RawFrame, SourceFormat};

struct LatestLumaFrame {
    luma: Vec<u8>,
    width: u32,
    height: u32,
    arrived_at: Instant,
}

struct PipelineCounters {
    session_capture: AtomicBool,
    history: Vec<arc_swap::ArcSwapOption<TimedDetection>>,
    latest_frame: arc_swap::ArcSwapOption<LatestLumaFrame>,
    started_at: Instant,
    elapsed_us: AtomicU64,
    captured: AtomicU64,
    processed: AtomicU64,
    detected: AtomicU64,
    driver_gaps: AtomicU64,
    pipeline_drops: AtomicU64,
    decode_errors: AtomicU64,
    preview_superseded: AtomicU64,
    preview_sent: AtomicU64,
    preview_errors: AtomicU64,
    backpressure_drops: AtomicU64,
    processing_us: AtomicU64,
    last_processed_sequence: AtomicU64,
    last_driver_timestamp_us: AtomicI64,
    /// Latest tracker counters (gating, spikes, drops), for diagnostics.
    tracker: arc_swap::ArcSwapOption<oosst_core::vision::TrackerCounters>,
    /// Latest per-method detector work counters (FR-SET-004), copied from
    /// the vision worker's detector after each frame.
    detection: arc_swap::ArcSwapOption<DetectionSnapshot>,
}

/// The vision worker's detector settings and work counters since those
/// settings last changed (docs/08 §5, docs/17 performance endpoint).
struct DetectionSnapshot {
    settings: oosst_core::settings::DetectorSettings,
    stats: oosst_core::vision::fusion::FusionStats,
    /// Methods the station built a detector for (D1–D4).
    available: [bool; 4],
}

const DETECTION_METHODS: [(&str, oosst_core::vision::Method); 4] = [
    ("D1", oosst_core::vision::Method::D1),
    ("D2", oosst_core::vision::Method::D2),
    ("D3", oosst_core::vision::Method::D3),
    ("D4", oosst_core::vision::Method::D4),
];

impl DetectionSnapshot {
    fn of(detector: &oosst_core::vision::fusion::FusedDetector) -> Self {
        Self {
            settings: detector.settings().clone(),
            stats: detector.stats(),
            available: DETECTION_METHODS.map(|(_, method)| detector.has(method)),
        }
    }

    fn to_json(&self) -> Value {
        let methods: serde_json::Map<String, Value> = DETECTION_METHODS
            .iter()
            .zip(self.available)
            .map(|((name, method), available)| {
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
            history: (0..512).map(|_| arc_swap::ArcSwapOption::empty()).collect(),
            latest_frame: arc_swap::ArcSwapOption::empty(),
            started_at: Instant::now(),
            elapsed_us: AtomicU64::new(0),
            captured: AtomicU64::new(0),
            processed: AtomicU64::new(0),
            detected: AtomicU64::new(0),
            driver_gaps: AtomicU64::new(0),
            pipeline_drops: AtomicU64::new(0),
            decode_errors: AtomicU64::new(0),
            preview_superseded: AtomicU64::new(0),
            preview_sent: AtomicU64::new(0),
            preview_errors: AtomicU64::new(0),
            backpressure_drops: AtomicU64::new(0),
            processing_us: AtomicU64::new(0),
            last_processed_sequence: AtomicU64::new(0),
            last_driver_timestamp_us: AtomicI64::new(0),
            tracker: arc_swap::ArcSwapOption::empty(),
            detection: arc_swap::ArcSwapOption::empty(),
        }
    }
}

struct TimedDetection {
    at: Instant,
    /// The tracker's released sample (docs/08 §8.1); only VALID samples
    /// carry a usable centre.
    sample: oosst_core::vision::AimSample,
    width: u32,
    height: u32,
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
    /// Nearest-sample position instead of bracketing interpolation
    /// (`pos_approx`).
    pub pos_approx: bool,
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
fn valid_test_sample(seq: u64, u: f64, v: f64, r: f64) -> oosst_core::vision::AimSample {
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
    fn snapshot(&self) -> Value {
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
            "running": ended_us == 0, "elapsed_s": seconds,
            "captured": captured, "processed": processed,
            "capture_fps": captured as f64 / seconds,
            "processing_fps": processed as f64 / seconds,
            "preview_fps": self.preview_sent.load(Ordering::Relaxed) as f64 / seconds,
            "preview_sent": self.preview_sent.load(Ordering::Relaxed),
            "processing_mean_us": self.processing_us.load(Ordering::Relaxed) / processed.max(1),
            "detections": self.detected.load(Ordering::Relaxed),
            "tracker": self.tracker.load_full().map(|counters| *counters),
            "detection": self.detection.load_full().map(|snapshot| snapshot.to_json()),
            "driver_gaps": self.driver_gaps.load(Ordering::Relaxed),
            "pipeline_drops": self.pipeline_drops.load(Ordering::Relaxed),
            "decode_errors": self.decode_errors.load(Ordering::Relaxed),
            "preview_superseded": self.preview_superseded.load(Ordering::Relaxed),
            "preview_errors": self.preview_errors.load(Ordering::Relaxed),
            "backpressure_drops": self.backpressure_drops.load(Ordering::Relaxed),
            "last_processed_sequence": self.last_processed_sequence.load(Ordering::Relaxed),
            "last_driver_timestamp_us": self.last_driver_timestamp_us.load(Ordering::Relaxed),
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
}

#[derive(Clone, Deserialize, Serialize, PartialEq)]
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

#[derive(Clone, Deserialize, Serialize)]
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

impl Default for CameraSettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            trace: oosst_core::trace::TraceSettings::default(),
            selected_device_id: None,
            controls: BTreeMap::new(),
            modes: BTreeMap::new(),
            calibrations: BTreeMap::new(),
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
}

/// Result of [`CameraSettingsStore::live_aims_since`].
#[derive(Default)]
pub struct LiveAims {
    /// Valid calibrated samples newer than the requested sequence.
    pub samples: Vec<(u64, Instant, oosst_core::AimPosition)>,
    /// Newest processed sequence (valid or not).
    pub latest_seq: Option<u64>,
    /// Arrival time of the newest valid sample.
    pub last_valid_at: Option<Instant>,
    /// Gap without valid samples after which tracking is lost.
    pub gap_break: std::time::Duration,
}

pub struct CameraSettingsStore {
    pub tracking: TrackingInputs,
    capture_start: Mutex<()>,
    path: PathBuf,
    /// False in simulator mode: the settings stay in memory, so a
    /// simulator run never changes the saved camera selection.
    persist: bool,
    /// The scenario devices of `--simulate` (FR-CAP-011).
    simulator: Option<Arc<crate::sim::SimDevices>>,
    settings: RwLock<CameraSettings>,
    load_error: Option<String>,
    performance: RwLock<BTreeMap<String, Arc<PipelineCounters>>>,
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

    /// A store with a calibrated synthetic camera (`synthetic-audio-camera`,
    /// 96×96 px, 1 px/mm, target `issf_10m_air_pistol`) and the frames
    /// `(arrival, u, v, valid)`. NaN coordinates mean no detection.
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
            tracking: TrackingInputs::default(),
            capture_start: Mutex::new(()),
            path: PathBuf::new(),
            persist: true,
            simulator: None,
            settings: RwLock::new(settings),
            load_error: None,
            performance: RwLock::new(BTreeMap::new()),
        };
        let counters = store.start_performance(id);
        for (index, &(at, u, v, valid)) in frames.iter().enumerate() {
            let mut sample = valid_test_sample(index as u64, u, v, 20.0);
            if !valid {
                sample.flags = oosst_core::vision::flags::REJECTED;
            }
            counters.history[index % counters.history.len()].store(Some(Arc::new(
                TimedDetection {
                    at,
                    width: 96,
                    height: 96,
                    sample,
                },
            )));
        }
        counters
            .last_processed_sequence
            .store(frames.len().saturating_sub(1) as u64, Ordering::Relaxed);
        store
    }

    pub fn load() -> Self {
        let path = settings_path();
        let (settings, load_error) = match std::fs::read(&path) {
            Ok(contents) => match serde_json::from_slice(&contents) {
                Ok(settings) => (settings, None),
                Err(error) => (CameraSettings::default(), Some(error.to_string())),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                (CameraSettings::default(), None)
            }
            Err(error) => (CameraSettings::default(), Some(error.to_string())),
        };
        Self {
            tracking: TrackingInputs::default(),
            capture_start: Mutex::new(()),
            path,
            persist: true,
            simulator: None,
            settings: RwLock::new(settings),
            load_error,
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
            capture_start: Mutex::new(()),
            path: PathBuf::new(),
            persist: false,
            simulator: Some(simulator),
            settings: RwLock::new(settings),
            load_error: None,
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

    pub fn performance_for(&self, device_id: &str) -> Option<Value> {
        self.performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(device_id)
            .map(|counters| counters.snapshot())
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

    /// Every valid tracker sample newer than `after_seq`, in sequence order
    /// (A6: nothing between polls is skipped), plus the time of the newest
    /// valid sample and the gap after which tracking counts as lost.
    pub fn live_aims_since(&self, id: &str, target_id: &str, after_seq: Option<u64>) -> LiveAims {
        let mut result = LiveAims {
            gap_break: self.gap_break(id),
            ..LiveAims::default()
        };
        let Some(calibration) = self.calibration_for(id, target_id) else {
            return result;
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
        let mut history: Vec<_> = counters
            .history
            .iter()
            .filter_map(|slot| slot.load_full())
            .collect();
        history.sort_by_key(|sample| sample.sample.seq);
        let newest = history.last().map(|sample| sample.sample.seq);
        // A restarted pipeline starts its sequence again; start over then.
        let after_seq = after_seq.filter(|after| newest.is_some_and(|newest| newest >= *after));
        result.latest_seq = newest.or(after_seq);
        result.last_valid_at = history
            .iter()
            .filter(|sample| sample.sample.is_valid())
            .map(|sample| sample.at)
            .max();
        let fresh = |sample: &TimedDetection| match after_seq {
            Some(after) => sample.sample.seq > after,
            // First poll: only samples from the last gap-break interval.
            None => sample.at.elapsed() <= result.gap_break,
        };
        for sample in history.iter().filter(|sample| fresh(sample)) {
            let Some((u, v)) = sample.centre() else {
                continue;
            };
            if sample.width != calibration.image_width || sample.height != calibration.image_height
            {
                continue;
            }
            if let Ok(aim) = oosst_core::camera_to_aim(
                u,
                v,
                sample.width,
                sample.height,
                calibration.px_per_nominal_mm,
                calibration.zero_x_mm,
                calibration.zero_y_mm,
            ) {
                result.samples.push((sample.sample.seq, sample.at, aim));
            }
        }
        result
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
        let context = self.shot_context(id, target_id, at, None)?;
        context.aiming?;
        context.aim
    }

    /// Arrival time of the newest processed frame (valid or not). The
    /// decision timing rule uses it (docs/09 §5.2).
    pub fn latest_sample_at(&self, id: &str) -> Option<Instant> {
        let counters = self
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()?;
        counters
            .history
            .iter()
            .filter_map(|slot| slot.load_full())
            .map(|sample| sample.at)
            .max()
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
    /// An error means that no camera context exists (`device_lost`).
    pub fn shot_context(
        &self,
        id: &str,
        target_id: &str,
        at: Instant,
        motion: Option<(i64, f64)>,
    ) -> Result<ShotContext, String> {
        let calibration = self
            .calibration_for(id, target_id)
            .ok_or("Lock camera scale first")?;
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
            sample.width == calibration.image_width && sample.height == calibration.image_height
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
        let aim = oosst_core::geometry::shot_position(&valid, 0, limits)
            .map_err(|error| format!("Interpolation failed: {error:?}"))
            .and_then(|position| match position {
                oosst_core::geometry::ShotPosition::Interpolated { x, y, .. } => Ok((x, y, false)),
                oosst_core::geometry::ShotPosition::Approx { x, y, .. } => Ok((x, y, true)),
                oosst_core::geometry::ShotPosition::Unscored => {
                    Err("Target not visible at trigger".to_owned())
                }
            })
            .and_then(|(u, v, approx)| {
                oosst_core::camera_to_aim(
                    u,
                    v,
                    calibration.image_width,
                    calibration.image_height,
                    calibration.px_per_nominal_mm,
                    calibration.zero_x_mm,
                    calibration.zero_y_mm,
                )
                .map(|aim| TriggerAim {
                    aim,
                    pos_approx: approx,
                })
                .map_err(|error| format!("Invalid aim: {error:?}"))
            });
        // G7 uses the raw (pre-gate) detections of all frames, in
        // scale-only millimetres.
        let motion = motion.map(|(window_us, speed_mm_s)| {
            let scale = calibration.px_per_nominal_mm;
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
        if age > std::time::Duration::from_millis(100) {
            return Err(format!(
                "Camera processing is falling behind (newest processed frame is {} ms old); \
                 lower the frame rate or resolution, or run a release build",
                age.as_millis()
            ));
        }
        Ok(Some(frame))
    }

    fn start_performance(&self, device_id: &str) -> Arc<PipelineCounters> {
        let counters = Arc::new(PipelineCounters::default());
        self.performance
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(device_id.to_owned(), Arc::clone(&counters));
        counters
    }

    pub fn snapshot(&self) -> CameraSettings {
        self.settings
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn save_trace_settings(
        &self,
        trace: oosst_core::trace::TraceSettings,
    ) -> Result<(), String> {
        trace.validate()?;
        self.update(|settings| settings.trace = trace)
    }

    fn update(&self, update: impl FnOnce(&mut CameraSettings)) -> Result<(), String> {
        if let Some(error) = &self.load_error {
            return Err(format!("Camera settings could not be loaded: {error}"));
        }
        let mut settings = self
            .settings
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let previous = settings.clone();
        update(&mut settings);
        if !self.persist {
            return Ok(());
        }
        let serialized =
            serde_json::to_vec_pretty(&*settings).map_err(|error| error.to_string())?;
        let parent = self
            .path
            .parent()
            .ok_or_else(|| "Camera settings path has no parent directory".to_owned())?;
        if let Err(error) = std::fs::create_dir_all(parent)
            .and_then(|()| std::fs::write(self.path.with_extension("json.tmp"), &serialized))
            .and_then(|()| std::fs::rename(self.path.with_extension("json.tmp"), &self.path))
        {
            *settings = previous;
            return Err(format!("Could not persist camera settings: {error}"));
        }
        Ok(())
    }

    fn save_device(&self, device_id: &str) -> Result<(), String> {
        self.update(|settings| settings.selected_device_id = Some(device_id.to_owned()))
    }

    fn save_control(&self, device_id: &str, control_id: &str, value: Value) -> Result<(), String> {
        self.update(|settings| {
            settings
                .controls
                .entry(device_id.to_owned())
                .or_default()
                .insert(control_id.to_owned(), value);
        })
    }

    fn save_mode(&self, device_id: &str, mode: CameraModeSetting) -> Result<(), String> {
        self.update(|settings| {
            settings.modes.insert(device_id.to_owned(), mode);
        })
    }

    fn mode_for(&self, device_id: &str) -> Option<CameraModeSetting> {
        self.snapshot().modes.get(device_id).cloned()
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

    fn calibration_for(&self, device_id: &str, target_id: &str) -> Option<CameraCalibration> {
        self.snapshot()
            .calibrations
            .get(&calibration_key(device_id, target_id))
            .cloned()
    }

    fn saved_controls(&self, device_id: &str) -> BTreeMap<String, Value> {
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
    if let Some(path) = std::env::var_os("OOSST_SETTINGS_PATH") {
        return PathBuf::from(path);
    }
    let config_dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(std::env::temp_dir);
    config_dir.join("oosst").join("station-settings.v1.json")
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
    pub menu: Option<Vec<String>>,
    pub saved_value: Option<Value>,
    pub reapply_error: Option<String>,
}

#[cfg(target_os = "linux")]
mod platform {
    use super::{
        CameraCalibration, CameraCircleObservation, CameraControl, CameraDevice, CameraModeSetting,
        CameraSettingsStore, DetectionSnapshot, FrameSource, LatestLumaFrame, RawFrame,
        SourceFormat,
    };
    use serde_json::{json, Value};
    use std::{
        collections::BTreeMap,
        fs,
        path::{Path, PathBuf},
        sync::atomic::{AtomicBool, Ordering},
        time::Duration,
    };
    use v4l::{
        buffer::Type as BufferType,
        context,
        control::{Control, Value as ControlValue},
        frameinterval::FrameIntervalEnum,
        framesize::FrameSizeEnum,
        io::traits::CaptureStream,
        prelude::*,
        v4l2, v4l_sys,
        video::Capture,
        Format, FourCC, Fraction,
    };

    const NEXT_CTRL: u32 = 0x8000_0000;
    const NEXT_COMPOUND: u32 = 0x4000_0000;
    const FLAG_GRABBED: u32 = 0x0000_0002;
    const FLAG_READ_ONLY: u32 = 0x0000_0004;
    const FLAG_INACTIVE: u32 = 0x0000_0010;

    struct RawControl {
        id: u32,
        kind: u32,
        name: String,
        minimum: i64,
        maximum: i64,
        step: u64,
        default: i64,
        flags: u32,
        menu: Option<Vec<String>>,
    }

    fn node_path(id: &str) -> Result<PathBuf, String> {
        if id.is_empty()
            || !id.chars().all(|character| {
                character.is_ascii_alphanumeric()
                    || character == '-'
                    || character == '_'
                    || character == '.'
            })
        {
            return Err("Invalid camera identifier".to_owned());
        }
        context::enum_devices()
            .into_iter()
            .find(|node| stable_id(node.path()) == id)
            .map(|node| node.path().to_path_buf())
            .ok_or_else(|| format!("Camera {id} is no longer connected"))
    }

    fn stable_id(path: &Path) -> String {
        if let Ok(aliases) = fs::read_dir("/dev/v4l/by-id") {
            for entry in aliases.flatten() {
                let alias_path = entry.path();
                if fs::canonicalize(&alias_path).ok() == fs::canonicalize(path).ok() {
                    if let Some(name) = entry.file_name().to_str() {
                        return name.to_owned();
                    }
                }
            }
        }
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("unknown-camera")
            .to_owned()
    }

    fn open_error(path: &Path, error: std::io::Error) -> String {
        if error.kind() == std::io::ErrorKind::PermissionDenied {
            format!(
                "Cannot open {}: permission denied. Add this user to the video group, then sign out and back in.",
                path.display()
            )
        } else {
            format!("Cannot open {}: {error}", path.display())
        }
    }

    pub fn enumerate() -> Vec<CameraDevice> {
        let mut devices: Vec<_> = context::enum_devices()
            .into_iter()
            .map(|node| {
                let path = node.path().to_path_buf();
                let id = stable_id(&path);
                let name = node.name().unwrap_or_else(|| id.clone());
                match Device::with_path(&path) {
                    Ok(device) => match device.query_caps() {
                        Ok(caps) => {
                            let single_planar_capture = caps
                                .capabilities
                                .contains(v4l::capability::Flags::VIDEO_CAPTURE);
                            let has_capture_formats = device
                                .enum_formats()
                                .is_ok_and(|formats| !formats.is_empty());
                            let available = single_planar_capture && has_capture_formats;
                            CameraDevice {
                                id,
                                name,
                                path: path.display().to_string(),
                                bus: Some(caps.bus),
                                driver: Some(caps.driver),
                                available,
                                diagnostic: (!available).then(|| {
                                    "This V4L2 node does not expose a supported video-capture stream"
                                        .to_owned()
                                }),
                            }
                        }
                        Err(error) => CameraDevice {
                            id,
                            name,
                            path: path.display().to_string(),
                            bus: None,
                            driver: None,
                            available: false,
                            diagnostic: Some(error.to_string()),
                        },
                    },
                    Err(error) => CameraDevice {
                        id,
                        name,
                        path: path.display().to_string(),
                        bus: None,
                        driver: None,
                        available: false,
                        diagnostic: Some(open_error(&path, error)),
                    },
                }
            })
            .collect();
        devices.sort_by(|left, right| left.id.cmp(&right.id));
        devices
    }

    pub fn modes(id: &str) -> Result<Value, String> {
        let path = node_path(id)?;
        let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
        let formats = device.enum_formats().map_err(|error| error.to_string())?;
        let formats = formats
            .into_iter()
            .map(|format| {
                let sizes = device
                    .enum_framesizes(format.fourcc)
                    .unwrap_or_default()
                    .into_iter()
                    .flat_map(|size| match size.size {
                        FrameSizeEnum::Discrete(discrete) => {
                            vec![(discrete.width, discrete.height)]
                        }
                        FrameSizeEnum::Stepwise(stepwise) => vec![
                            (stepwise.min_width, stepwise.min_height),
                            (stepwise.max_width, stepwise.max_height),
                        ],
                    })
                    .map(|(width, height)| {
                        let frame_rates = device
                            .enum_frameintervals(format.fourcc, width, height)
                            .unwrap_or_default()
                            .into_iter()
                            .map(|interval| match interval.interval {
                                FrameIntervalEnum::Discrete(fraction) => json!({
                                    "interval_numerator": fraction.numerator,
                                    "interval_denominator": fraction.denominator,
                                    "fps": fraction.denominator as f64 / fraction.numerator.max(1) as f64,
                                }),
                                FrameIntervalEnum::Stepwise(stepwise) => json!({
                                    "interval_numerator": stepwise.min.numerator,
                                    "interval_denominator": stepwise.min.denominator,
                                    "fps": stepwise.min.denominator as f64 / stepwise.min.numerator.max(1) as f64,
                                    "range": format!("{} to {} fps", stepwise.max.denominator as f64 / stepwise.max.numerator.max(1) as f64, stepwise.min.denominator as f64 / stepwise.min.numerator.max(1) as f64),
                                }),
                            })
                            .collect::<Vec<_>>();
                        json!({
                            "width": width,
                            "height": height,
                            "frame_rates": frame_rates,
                        })
                    })
                    .collect::<Vec<_>>();
                json!({
                    "fourcc": format.fourcc.str().unwrap_or("????"),
                    "description": format.description,
                    "sizes": sizes,
                })
            })
            .collect::<Vec<_>>();
        Ok(json!({"id": id, "formats": formats}))
    }

    pub fn set_mode(
        id: &str,
        requested: &CameraModeSetting,
        settings: &CameraSettingsStore,
    ) -> Result<CameraModeSetting, String> {
        if requested.width == 0
            || requested.height == 0
            || requested.interval_numerator == 0
            || requested.interval_denominator == 0
        {
            return Err("Resolution and frame interval must be positive".to_owned());
        }
        let fourcc_bytes: [u8; 4] = requested
            .fourcc
            .as_bytes()
            .try_into()
            .map_err(|_| "Pixel format must be a four-character code".to_owned())?;
        let fourcc = FourCC::new(&fourcc_bytes);
        let path = node_path(id)?;
        let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
        let supported_sizes = device
            .enum_framesizes(fourcc)
            .map_err(|error| error.to_string())?;
        if !supported_sizes.iter().any(|size| match &size.size {
            FrameSizeEnum::Discrete(discrete) => {
                discrete.width == requested.width && discrete.height == requested.height
            }
            FrameSizeEnum::Stepwise(stepwise) => {
                requested.width >= stepwise.min_width
                    && requested.width <= stepwise.max_width
                    && requested.height >= stepwise.min_height
                    && requested.height <= stepwise.max_height
                    && (requested.width - stepwise.min_width)
                        .is_multiple_of(stepwise.step_width.max(1))
                    && (requested.height - stepwise.min_height)
                        .is_multiple_of(stepwise.step_height.max(1))
            }
        }) {
            return Err("Resolution is not supported for this pixel format".to_owned());
        }
        let supported_intervals = device
            .enum_frameintervals(fourcc, requested.width, requested.height)
            .map_err(|error| error.to_string())?;
        if !supported_intervals
            .iter()
            .any(|interval| match &interval.interval {
                FrameIntervalEnum::Discrete(fraction) => {
                    fraction.numerator == requested.interval_numerator
                        && fraction.denominator == requested.interval_denominator
                }
                FrameIntervalEnum::Stepwise(stepwise) => {
                    let numerator = requested.interval_numerator as u64;
                    let denominator = requested.interval_denominator as u64;
                    let value = numerator as f64 / denominator as f64;
                    let minimum =
                        stepwise.min.numerator as f64 / stepwise.min.denominator.max(1) as f64;
                    let maximum =
                        stepwise.max.numerator as f64 / stepwise.max.denominator.max(1) as f64;
                    value >= minimum && value <= maximum
                }
            })
        {
            return Err(
                "Frame rate is not supported for this pixel format and resolution".to_owned(),
            );
        }

        let _ = controls(id, settings)?;
        let format = device
            .set_format(&Format::new(requested.width, requested.height, fourcc))
            .map_err(|error| error.to_string())?;
        if format.width != requested.width
            || format.height != requested.height
            || format.fourcc != fourcc
        {
            return Err(format!("Driver selected a different camera mode: {format}"));
        }
        let parameters = device
            .set_params(&v4l::video::capture::Parameters::new(Fraction::new(
                requested.interval_numerator,
                requested.interval_denominator,
            )))
            .map_err(|error| error.to_string())?;
        let actual = CameraModeSetting {
            fourcc: format.fourcc.str().unwrap_or("????").to_owned(),
            width: format.width,
            height: format.height,
            interval_numerator: parameters.interval.numerator,
            interval_denominator: parameters.interval.denominator,
        };
        if settings.mode_for(id).as_ref() != Some(&actual) {
            settings.save_mode(id, actual.clone())?;
        }
        Ok(actual)
    }

    pub fn preview_frame(id: &str, settings: &CameraSettingsStore) -> Result<Vec<u8>, String> {
        if let Some(simulator) = super::simulator_for(settings, id)? {
            return crate::sim::camera::preview_jpeg(simulator);
        }
        let selected_mode = settings.mode_for(id).unwrap_or(CameraModeSetting {
            fourcc: "MJPG".to_owned(),
            width: 640,
            height: 480,
            interval_numerator: 1,
            interval_denominator: 30,
        });
        let selected_mode = set_mode(id, &selected_mode, settings)?;
        let path = node_path(id)?;
        let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
        let fourcc_bytes: [u8; 4] = selected_mode
            .fourcc
            .as_bytes()
            .try_into()
            .map_err(|_| "Saved pixel format is invalid".to_owned())?;
        let requested = Format::new(
            selected_mode.width,
            selected_mode.height,
            FourCC::new(&fourcc_bytes),
        );
        let format = device
            .set_format(&requested)
            .map_err(|error| format!("Could not select the saved camera mode: {error}"))?;
        if format.fourcc.str().unwrap_or("") != selected_mode.fourcc {
            return Err(format!(
                "Driver selected {} instead of the saved {} mode",
                format.fourcc.str().unwrap_or("unknown format"),
                selected_mode.fourcc
            ));
        }
        let mut stream = MmapStream::with_buffers(&device, BufferType::VideoCapture, 2)
            .map_err(|error| format!("Could not start camera stream: {error}"))?;
        stream.set_timeout(Duration::from_secs(2));
        for attempt in 1..=8 {
            let (buffer, metadata) = stream
                .next()
                .map_err(|error| format!("Could not capture a camera frame: {error}"))?;
            let bytes_used = (metadata.bytesused as usize).min(buffer.len());
            if bytes_used == 0 {
                tracing::warn!(camera = id, attempt, "Retrying empty camera frame");
                continue;
            }
            match encode_preview_jpeg(
                &buffer[..bytes_used],
                format.width,
                format.height,
                format.stride,
                &selected_mode.fourcc,
            ) {
                Ok(frame) => return Ok(frame),
                Err(error) if error.starts_with("Camera returned an incomplete") => {
                    tracing::warn!(camera = id, attempt, %error, "Retrying incomplete camera frame");
                    continue;
                }
                Err(error) => return Err(error),
            }
        }
        Err("Camera did not return a complete frame after eight captures".to_owned())
    }

    fn advance_preview_deadline(deadline: Duration, captured_at: Duration) -> Duration {
        let interval = Duration::from_millis(40);
        let next = deadline + interval;
        if next <= captured_at {
            captured_at + interval
        } else {
            next
        }
    }

    fn push_latest<T>(queue: &crossbeam_queue::ArrayQueue<T>, item: T) -> bool {
        queue.force_push(item).is_some()
    }

    /// The V4L2 capture stream of one device (memory-mapped buffers).
    struct V4l2Source {
        _device: Device,
        stream: MmapStream<'static>,
        format: SourceFormat,
    }

    impl FrameSource for V4l2Source {
        fn format(&self) -> &SourceFormat {
            &self.format
        }

        fn next_frame(&mut self) -> Result<RawFrame, String> {
            let (buffer, metadata) = self
                .stream
                .next()
                .map_err(|error| format!("Camera capture stopped: {error}"))?;
            let arrived_at = std::time::Instant::now();
            let bytes_used = (metadata.bytesused as usize).min(buffer.len());
            Ok(RawFrame {
                bytes: buffer[..bytes_used].to_vec(),
                sequence: metadata.sequence,
                driver_timestamp_us: metadata.timestamp.sec * 1_000_000 + metadata.timestamp.usec,
                arrived_at,
            })
        }
    }

    /// Opens the device in its saved mode: the simulator camera in
    /// simulator mode, else the V4L2 node.
    fn open_source(
        id: &str,
        settings: &CameraSettingsStore,
    ) -> Result<Box<dyn FrameSource>, String> {
        if let Some(simulator) = super::simulator_for(settings, id)? {
            return crate::sim::camera::open(simulator);
        }
        let selected_mode = settings.mode_for(id).unwrap_or(CameraModeSetting {
            fourcc: "MJPG".to_owned(),
            width: 640,
            height: 480,
            interval_numerator: 1,
            interval_denominator: 30,
        });
        let selected_mode = set_mode(id, &selected_mode, settings)?;
        let path = node_path(id)?;
        let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
        let fourcc_bytes: [u8; 4] = selected_mode
            .fourcc
            .as_bytes()
            .try_into()
            .map_err(|_| "Saved pixel format is invalid".to_owned())?;
        let format = device
            .set_format(&Format::new(
                selected_mode.width,
                selected_mode.height,
                FourCC::new(&fourcc_bytes),
            ))
            .map_err(|error| format!("Could not open the saved camera mode: {error}"))?;
        let mut stream = MmapStream::with_buffers(&device, BufferType::VideoCapture, 3)
            .map_err(|error| format!("Could not start camera stream: {error}"))?;
        stream.set_timeout(Duration::from_secs(2));
        Ok(Box::new(V4l2Source {
            _device: device,
            stream,
            format: SourceFormat {
                width: format.width,
                height: format.height,
                stride: format.stride,
                fourcc: selected_mode.fourcc.clone(),
                period_us: nominal_period_us(&selected_mode),
            },
        }))
    }

    enum PreviewFrame {
        Jpeg(Vec<u8>),
        Luma(std::sync::Arc<LatestLumaFrame>),
    }

    pub fn stream_preview(
        id: &str,
        settings: &CameraSettingsStore,
        frames: tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    ) -> Result<(), String> {
        stream_pipeline(id, settings, frames, false, None)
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
        let (ready, result) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let (sender, receiver) = tokio::sync::mpsc::channel(2);
            drop(receiver);
            if let Err(error) = stream_pipeline(&id, &settings, sender, true, Some(&ready)) {
                let _ = ready.try_send(Err(error.clone()));
                tracing::warn!(camera=id, %error, "Session camera capture failed");
            }
        });
        result
            .recv_timeout(Duration::from_secs(5))
            .map_err(|error| error.to_string())?
    }

    /// The configured detector fusion (docs/08 §5; default cascade: D1
    /// detects, D2 refines, D3 when D1 finds nothing). Each method is timed
    /// with the monotonic clock for the performance endpoint (FR-SET-004).
    fn build_detector(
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

    /// Nominal frame period of a camera mode, µs (1/30 s when the driver
    /// reports a degenerate interval).
    fn nominal_period_us(mode: &CameraModeSetting) -> i64 {
        let period = 1_000_000.0 * f64::from(mode.interval_numerator)
            / f64::from(mode.interval_denominator.max(1));
        if period.is_finite() && period >= 1.0 {
            period.round() as i64
        } else {
            33_333
        }
    }

    /// Tracker configuration from the app settings and, during a camera
    /// session, the session target's calibration (radius lock, scale).
    fn tracker_config(
        settings: &CameraSettingsStore,
        device_id: &str,
        app: &oosst_core::settings::Settings,
        target_id: Option<&String>,
        period_us: i64,
        (width, height): (u32, u32),
    ) -> oosst_core::vision::TrackerConfig {
        let scale = target_id
            .and_then(|target| settings.calibration_for(device_id, target))
            .filter(|c| c.image_width == width && c.image_height == height)
            .map(|c| oosst_core::vision::ScaleHints {
                r_expected: c.radius_px,
                radius_locked: c.radius_px.is_some(),
                px_per_mm: Some(c.px_per_nominal_mm),
            })
            .unwrap_or_default();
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

    fn stream_pipeline(
        id: &str,
        settings: &CameraSettingsStore,
        frames: tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
        session_capture: bool,
        ready: Option<&std::sync::mpsc::SyncSender<Result<(), String>>>,
    ) -> Result<(), String> {
        let starting = settings
            .capture_start
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let existing = settings
            .performance
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned();
        if let Some(counters) =
            existing.filter(|counters| counters.elapsed_us.load(Ordering::Acquire) == 0)
        {
            if session_capture {
                counters.session_capture.store(true, Ordering::Release);
                if let Some(ready) = ready {
                    let _ = ready.send(Ok(()));
                }
                return Ok(());
            }
            drop(starting);
            while !frames.is_closed() && counters.elapsed_us.load(Ordering::Acquire) == 0 {
                if let Some(frame) = counters.latest_frame.load_full() {
                    if frame.arrived_at.elapsed() <= Duration::from_millis(100) {
                        let jpeg = encode_luma_jpeg(&frame.luma, frame.width, frame.height)?;
                        let _ = frames.try_send(Ok(jpeg));
                    }
                }
                std::thread::park_timeout(Duration::from_millis(40));
            }
            return Ok(());
        }
        let mut source = open_source(id, settings)?;
        let format = source.format().clone();
        let started_at = std::time::Instant::now();
        let running = AtomicBool::new(true);
        let counters = settings.start_performance(id);
        counters
            .session_capture
            .store(session_capture, Ordering::Release);
        drop(starting);
        if let Some(ready) = ready {
            let _ = ready.send(Ok(()));
        }
        let captured = crossbeam_queue::ArrayQueue::<RawFrame>::new(3);
        let preview = crossbeam_queue::ArrayQueue::<PreviewFrame>::new(1);
        let result = std::thread::scope(|scope| {
            let running = &running;
            let counters = counters.as_ref();
            let captured = &captured;
            let preview = &preview;
            let fourcc = &format.fourcc;
            let period_us = format.period_us;
            scope.spawn(move || {
                let mut app = settings.tracking.app.load_full();
                let mut target = settings.tracking.target_id.load_full();
                let mut tracker = oosst_core::vision::Tracker::new(tracker_config(
                    settings,
                    id,
                    &app,
                    target.as_deref(),
                    period_us,
                    (format.width, format.height),
                ));
                let mut detector = build_detector(&app);
                // Released samples lag one frame (spike look-ahead); map
                // their sequence back to the frame's arrival time.
                let mut arrivals = std::collections::VecDeque::with_capacity(8);
                while running.load(Ordering::Acquire) || !captured.is_empty() {
                    let Some(frame) = captured.pop() else {
                        std::thread::park_timeout(Duration::from_millis(1));
                        continue;
                    };
                    let processing_started_at = std::time::Instant::now();
                    let luma = match decode_luma(
                        &frame.bytes,
                        format.width,
                        format.height,
                        format.stride,
                        fourcc,
                    ) {
                        Ok(luma) => luma,
                        Err(_) => {
                            counters.decode_errors.fetch_add(1, Ordering::Relaxed);
                            continue;
                        }
                    };
                    let (now_app, now_target) = (
                        settings.tracking.app.load_full(),
                        settings.tracking.target_id.load_full(),
                    );
                    if !std::sync::Arc::ptr_eq(&now_app, &app) || now_target != target {
                        if !std::sync::Arc::ptr_eq(&now_app, &app) {
                            let kept = same_detection(&now_app, &app).then(|| detector.stats());
                            detector = build_detector(&now_app);
                            // Counters restart when the detection settings
                            // change, so they show the new choice's cost.
                            if let Some(stats) = kept {
                                detector.restore_stats(stats);
                            }
                        }
                        (app, target) = (now_app, now_target);
                        tracker.set_config(tracker_config(
                            settings,
                            id,
                            &app,
                            target.as_deref(),
                            period_us,
                            (format.width, format.height),
                        ));
                    }
                    let Some(luma_frame) =
                        oosst_core::vision::LumaFrame::packed(format.width, format.height, &luma)
                    else {
                        counters.decode_errors.fetch_add(1, Ordering::Relaxed);
                        continue;
                    };
                    let sequence = u64::from(frame.sequence);
                    let t_us = i64::try_from(
                        frame
                            .arrived_at
                            .saturating_duration_since(started_at)
                            .as_micros(),
                    )
                    .unwrap_or(i64::MAX);
                    arrivals.push_back((sequence, frame.arrived_at));
                    while arrivals.len() > 8 {
                        arrivals.pop_front();
                    }
                    let released = tracker.process(&luma_frame, t_us, sequence, &detector, None);
                    counters.processing_us.fetch_add(
                        processing_started_at.elapsed().as_micros() as u64,
                        Ordering::Relaxed,
                    );
                    counters.processed.fetch_add(1, Ordering::Relaxed);
                    for item in released.iter() {
                        let sample = item.sample;
                        let at = arrivals
                            .iter()
                            .find(|(seq, _)| *seq == sample.seq)
                            .map_or(frame.arrived_at, |(_, at)| *at);
                        if sample.is_valid() {
                            counters.detected.fetch_add(1, Ordering::Relaxed);
                        }
                        counters.history[sample.seq as usize % counters.history.len()].store(Some(
                            std::sync::Arc::new(super::TimedDetection {
                                at,
                                sample,
                                width: format.width,
                                height: format.height,
                            }),
                        ));
                        counters
                            .last_processed_sequence
                            .store(sample.seq, Ordering::Relaxed);
                    }
                    counters
                        .tracker
                        .store(Some(std::sync::Arc::new(*tracker.counters())));
                    counters
                        .detection
                        .store(Some(std::sync::Arc::new(DetectionSnapshot::of(&detector))));
                    counters
                        .last_driver_timestamp_us
                        .store(frame.driver_timestamp_us, Ordering::Relaxed);
                    let latest = std::sync::Arc::new(LatestLumaFrame {
                        luma,
                        width: format.width,
                        height: format.height,
                        arrived_at: frame.arrived_at,
                    });
                    counters
                        .latest_frame
                        .store(Some(std::sync::Arc::clone(&latest)));
                    let preview_frame = if fourcc == "MJPG" {
                        PreviewFrame::Jpeg(frame.bytes)
                    } else {
                        PreviewFrame::Luma(latest)
                    };
                    if push_latest(preview, preview_frame) {
                        counters.preview_superseded.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
            let preview_sender = frames.clone();
            scope.spawn(move || {
                let mut next_preview_at = Duration::ZERO;
                while running.load(Ordering::Acquire) && !preview_sender.is_closed() {
                    let now = started_at.elapsed();
                    if now < next_preview_at || preview.is_empty() {
                        std::thread::park_timeout(Duration::from_millis(1));
                        continue;
                    }
                    let Some(frame) = preview.pop() else { continue };
                    let jpeg = match frame {
                        PreviewFrame::Jpeg(bytes) => Ok(bytes),
                        PreviewFrame::Luma(frame) => {
                            encode_luma_jpeg(&frame.luma, frame.width, frame.height)
                        }
                    };
                    match jpeg {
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
                    next_preview_at = advance_preview_deadline(next_preview_at, now);
                }
            });
            let mut previous_sequence: Option<u32> = None;
            let capture_result = loop {
                if frames.is_closed() && !counters.session_capture.load(Ordering::Acquire) {
                    break Ok(());
                }
                let frame = match source.next_frame() {
                    Ok(frame) => frame,
                    Err(error) => break Err(error),
                };
                if let Some(previous) = previous_sequence {
                    let distance = frame.sequence.wrapping_sub(previous);
                    if distance > 1 && distance < u32::MAX / 2 {
                        counters
                            .driver_gaps
                            .fetch_add(u64::from(distance - 1), Ordering::Relaxed);
                    }
                }
                previous_sequence = Some(frame.sequence);
                counters.captured.fetch_add(1, Ordering::Relaxed);
                if push_latest(captured, frame) {
                    counters.pipeline_drops.fetch_add(1, Ordering::Relaxed);
                }
            };
            running.store(false, Ordering::Release);
            capture_result
        });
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
            "Camera pipeline stopped"
        );
        result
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
                    arrived_at: std::time::Instant::now(),
                })
            }
        };
        let luma = oosst_core::vision::LumaFrame::packed(frame.width, frame.height, &frame.luma)
            .ok_or("Camera frame has an unexpected size")?;
        let app = settings.tracking.app.load_full();
        let found = oosst_core::vision::Detector::detect(
            &build_detector(&app),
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
        let px_per_nominal_mm =
            oosst_core::scale_from_black_diameter(observation.radius_px, black_diameter_mm)
                .map_err(|error| format!("Scale lock failed: {error:?}"))?;
        let calibration = CameraCalibration {
            target_id: target_id.to_owned(),
            px_per_nominal_mm,
            image_width: observation.image_width,
            image_height: observation.image_height,
            zero_x_mm: 0.0,
            zero_y_mm: 0.0,
            quality_warning: scale_quality_warning(&observation),
            radius_px: Some(observation.radius_px),
            saved_unix_ms: Some(super::unix_ms_now()),
        };
        settings.save_calibration(id, calibration.clone())?;
        Ok(calibration)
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
        let calibration = settings
            .calibration_for(id, target_id)
            .ok_or_else(|| "Lock the camera scale for this target first".to_owned())?;
        let observation = detect_target(id, settings)?
            .ok_or_else(|| "No dark target circle detected".to_owned())?;
        let min_confidence = settings.tracking.app.load().gate.min_confidence;
        if observation.image_width != calibration.image_width
            || observation.image_height != calibration.image_height
        {
            return Err("Camera mode changed; lock the scale again".to_owned());
        }
        if observation.confidence < min_confidence {
            return Err(format!(
                "Target confidence {:.2} is below the {min_confidence:.2} tracking gate",
                observation.confidence
            ));
        }
        oosst_core::camera_to_aim(
            observation.center_x_px,
            observation.center_y_px,
            observation.image_width,
            observation.image_height,
            calibration.px_per_nominal_mm,
            calibration.zero_x_mm,
            calibration.zero_y_mm,
        )
        .map_err(|error| format!("Camera calibration failed: {error:?}"))
    }

    fn scale_quality_warning(observation: &CameraCircleObservation) -> Option<String> {
        let diameter_px = observation.radius_px * 2.0;
        if observation.confidence < 0.5 {
            Some(format!(
                "Detection confidence {:.2} is below the 0.50 tracking gate",
                observation.confidence
            ))
        } else if !(60.0..=250.0).contains(&diameter_px) {
            Some(format!(
                "Detected black disk is {:.0} px; 60-250 px is recommended",
                diameter_px
            ))
        } else {
            None
        }
    }

    fn encode_preview_jpeg(
        frame: &[u8],
        width: u32,
        height: u32,
        stride: u32,
        fourcc: &str,
    ) -> Result<Vec<u8>, String> {
        if fourcc == "MJPG" {
            return Ok(frame.to_vec());
        }
        let luma = decode_luma(frame, width, height, stride, fourcc)?;
        encode_luma_jpeg(&luma, width, height)
    }

    fn decode_luma(
        frame: &[u8],
        width: u32,
        height: u32,
        stride: u32,
        fourcc: &str,
    ) -> Result<Vec<u8>, String> {
        if fourcc == "MJPG" {
            let luma = image::load_from_memory(frame)
                .map_err(|error| format!("Could not decode camera frame: {error}"))?
                .into_luma8();
            if luma.width() != width || luma.height() != height {
                return Err("Camera JPEG dimensions do not match selected mode".to_owned());
            }
            return Ok(luma.into_raw());
        }
        let width_usize = width as usize;
        let height_usize = height as usize;
        let stride = stride as usize;
        let mut luma = Vec::with_capacity(width_usize * height_usize);
        match fourcc {
            "GREY" | "Y800" | "NV12" | "YU12" | "I420" => {
                for row in 0..height_usize {
                    let start = row * stride;
                    let end = start + width_usize;
                    luma.extend_from_slice(
                        frame
                            .get(start..end)
                            .ok_or_else(|| "Camera returned an incomplete luma plane".to_owned())?,
                    );
                }
            }
            "YUYV" | "UYVY" => {
                let y_offset = usize::from(fourcc == "UYVY");
                for row in 0..height_usize {
                    let start = row * stride;
                    let bytes = frame
                        .get(start..start + width_usize * 2)
                        .ok_or_else(|| "Camera returned an incomplete packed frame".to_owned())?;
                    luma.extend(bytes.chunks_exact(2).map(|pair| pair[y_offset]));
                }
            }
            "Y16 " => {
                for row in 0..height_usize {
                    let start = row * stride;
                    let bytes = frame
                        .get(start..start + width_usize * 2)
                        .ok_or_else(|| "Camera returned an incomplete Y16 frame".to_owned())?;
                    luma.extend(
                        bytes
                            .chunks_exact(2)
                            .map(|word| (u16::from_le_bytes([word[0], word[1]]) >> 2) as u8),
                    );
                }
            }
            _ => return Err(format!("Preview does not support {fourcc} frames yet")),
        }
        Ok(luma)
    }

    fn encode_luma_jpeg(luma: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
        let width = u16::try_from(width).map_err(|_| "Preview width exceeds JPEG limits")?;
        let height = u16::try_from(height).map_err(|_| "Preview height exceeds JPEG limits")?;
        let mut output = Vec::new();
        jpeg_encoder::Encoder::new(&mut output, 70)
            .encode(luma, width, height, jpeg_encoder::ColorType::Luma)
            .map_err(|error| format!("Could not encode camera preview: {error}"))?;
        Ok(output)
    }

    pub fn controls(
        id: &str,
        settings: &CameraSettingsStore,
    ) -> Result<Vec<CameraControl>, String> {
        let path = node_path(id)?;
        let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
        let saved_controls = settings.saved_controls(id);
        let mut saved_entries: Vec<_> = saved_controls.iter().collect();
        saved_entries.sort_by_key(|(control_id, _)| {
            let is_auto = raw_controls(&device)
                .ok()
                .and_then(|controls| {
                    controls
                        .into_iter()
                        .find(|control| control.id.to_string() == **control_id)
                })
                .is_some_and(|control| control.name.to_ascii_lowercase().contains("auto"));
            !is_auto
        });
        let mut reapply_errors = BTreeMap::new();
        for (control_id, saved_value) in saved_entries {
            let result = raw_controls(&device)
                .and_then(|controls| {
                    controls
                        .into_iter()
                        .find(|control| control.id.to_string() == **control_id)
                        .ok_or_else(|| "Saved camera control no longer exists".to_owned())
                })
                .and_then(|control| apply_control(&device, &control, saved_value));
            if let Err(error) = result {
                reapply_errors.insert(control_id.clone(), error);
            }
        }
        raw_controls(&device)?
            .into_iter()
            .map(|description| {
                let current = if matches!(description.kind, 1 | 2 | 3 | 5 | 9) {
                    device
                        .control(description.id)
                        .map(|control| control.value)
                        .map(control_value_json)
                        .unwrap_or(Value::Null)
                } else {
                    Value::Null
                };
                Ok(CameraControl {
                    id: description.id.to_string(),
                    name: description.name,
                    kind: control_type_name(description.kind).to_owned(),
                    minimum: description.minimum,
                    maximum: description.maximum,
                    step: description.step,
                    default: description.default,
                    current,
                    read_only: description.flags & FLAG_READ_ONLY != 0,
                    inactive: description.flags & FLAG_INACTIVE != 0,
                    grabbed: description.flags & FLAG_GRABBED != 0,
                    menu: description.menu,
                    saved_value: saved_controls.get(&description.id.to_string()).cloned(),
                    reapply_error: reapply_errors.remove(&description.id.to_string()),
                })
            })
            .collect()
    }

    pub fn set_control(
        id: &str,
        control_id: &str,
        value: &Value,
        settings: &CameraSettingsStore,
    ) -> Result<Value, String> {
        let control_id_key = control_id.to_owned();
        let control_id = control_id
            .parse::<u32>()
            .map_err(|_| "Invalid control identifier".to_owned())?;
        let path = node_path(id)?;
        let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
        let description = raw_controls(&device)?
            .into_iter()
            .find(|description| description.id == control_id)
            .ok_or_else(|| "Control is not supported by this camera".to_owned())?;
        let read_back = apply_control(&device, &description, value)?;
        settings.save_control(id, &control_id_key, read_back.clone())?;
        Ok(read_back)
    }

    fn apply_control(
        device: &Device,
        description: &RawControl,
        value: &Value,
    ) -> Result<Value, String> {
        if description.flags & (FLAG_READ_ONLY | FLAG_INACTIVE) != 0 {
            return Err(format!("{} is read-only or inactive", description.name));
        }
        let requested_value = match description.kind {
            2 => ControlValue::Boolean(
                value
                    .as_bool()
                    .ok_or_else(|| "Boolean control requires true or false".to_owned())?,
            ),
            1 | 3 | 5 => {
                let number = value
                    .as_i64()
                    .ok_or_else(|| "Numeric control requires an integer value".to_owned())?;
                if number < description.minimum || number > description.maximum {
                    return Err(format!(
                        "Value must be between {} and {}",
                        description.minimum, description.maximum
                    ));
                }
                let step = i64::try_from(description.step).unwrap_or(1).max(1);
                if (number - description.minimum).rem_euclid(step) != 0 {
                    return Err(format!("Value must use step size {step}"));
                }
                ControlValue::Integer(number)
            }
            _ => {
                return Err(format!(
                    "{} has an unsupported control type",
                    description.name
                ))
            }
        };
        device
            .set_control(Control {
                id: description.id,
                value: requested_value,
            })
            .map_err(|error| error.to_string())?;
        device
            .control(description.id)
            .map(|control| control_value_json(control.value))
            .map_err(|error| error.to_string())
    }

    fn raw_controls(device: &Device) -> Result<Vec<RawControl>, String> {
        // The ioctl fills this ABI struct; its result is checked before reading its fields.
        let mut query: v4l_sys::v4l2_query_ext_ctrl = unsafe { std::mem::zeroed() };
        let mut controls = Vec::new();
        loop {
            query.id |= NEXT_CTRL | NEXT_COMPOUND;
            let result = unsafe {
                v4l2::ioctl(
                    device.handle().fd(),
                    v4l2::vidioc::VIDIOC_QUERY_EXT_CTRL,
                    &mut query as *mut _ as *mut std::ffi::c_void,
                )
            };
            match result {
                Ok(()) => {
                    let name = query
                        .name
                        .iter()
                        .take_while(|byte| **byte != 0)
                        .map(|byte| *byte as u8)
                        .collect::<Vec<_>>();
                    let menu = if query.type_ == 3 || query.type_ == 9 {
                        Some(menu_items(
                            device,
                            query.id,
                            query.minimum,
                            query.maximum,
                            query.type_,
                        ))
                    } else {
                        None
                    };
                    controls.push(RawControl {
                        id: query.id,
                        kind: query.type_,
                        name: String::from_utf8_lossy(&name).into_owned(),
                        minimum: query.minimum,
                        maximum: query.maximum,
                        step: query.step,
                        default: query.default_value,
                        flags: query.flags,
                        menu,
                    });
                }
                Err(error) if error.raw_os_error() == Some(libc::EINVAL) => break,
                Err(error) => return Err(error.to_string()),
            }
        }
        Ok(controls)
    }

    fn menu_items(
        device: &Device,
        control_id: u32,
        minimum: i64,
        maximum: i64,
        kind: u32,
    ) -> Vec<String> {
        (minimum..=maximum)
            .filter_map(|index| {
                let mut item: v4l_sys::v4l2_querymenu = unsafe { std::mem::zeroed() };
                item.id = control_id;
                item.index = u32::try_from(index).ok()?;
                // The ioctl fills this ABI struct; its result is checked before reading its fields.
                let result = unsafe {
                    v4l2::ioctl(
                        device.handle().fd(),
                        v4l2::vidioc::VIDIOC_QUERYMENU,
                        &mut item as *mut _ as *mut std::ffi::c_void,
                    )
                };
                if result.is_err() {
                    return None;
                }
                if kind == 9 {
                    // Integer-menu controls return the menu value in this union field.
                    let value = unsafe { item.__bindgen_anon_1.value };
                    Some(format!("{index}: {value}"))
                } else {
                    // Menu controls return the label in this union field.
                    let name = unsafe { item.__bindgen_anon_1.name };
                    let label = name
                        .iter()
                        .take_while(|byte| **byte != 0)
                        .copied()
                        .collect::<Vec<_>>();
                    Some(format!("{index}: {}", String::from_utf8_lossy(&label)))
                }
            })
            .collect()
    }

    fn control_type_name(kind: u32) -> &'static str {
        match kind {
            1 | 5 => "int",
            2 => "bool",
            3 => "menu",
            4 => "button",
            9 => "int_menu",
            _ => "unsupported",
        }
    }

    fn control_value_json(value: ControlValue) -> Value {
        match value {
            ControlValue::Boolean(value) => json!(value),
            ControlValue::Integer(value) => json!(value),
            ControlValue::String(value) => json!(value),
            ControlValue::None => Value::Null,
            ControlValue::CompoundU8(value) => json!(value),
            ControlValue::CompoundU16(value) => json!(value),
            ControlValue::CompoundU32(value) => json!(value),
            ControlValue::CompoundPtr(value) => json!(value),
        }
    }

    #[cfg(test)]
    mod tests {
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
                counters.history[index].store(Some(std::sync::Arc::new(
                    super::super::TimedDetection {
                        at: started + std::time::Duration::from_millis(index as u64 * 10),
                        sample: super::super::valid_test_sample(
                            index as u64,
                            47.5 + index as f64 - 30.0,
                            47.5,
                            20.0,
                        ),
                        width: 96,
                        height: 96,
                    },
                )));
            }
            let at = |ms: u64| started + std::time::Duration::from_millis(ms);
            let trigger = |ms: u64| settings.aim_at("not-a-connected-camera", "test", at(ms));
            let aim = trigger(305).expect("interpolated");
            assert!((aim.aim.x_mm + 0.5).abs() < 0.001);
            assert!(!aim.pos_approx);
            let rejected = |index: usize| {
                let mut sample = super::super::valid_test_sample(index as u64, 0.0, 0.0, 20.0);
                sample.flags = 0;
                counters.history[index].store(Some(std::sync::Arc::new(
                    super::super::TimedDetection {
                        at: at(index as u64 * 10),
                        sample,
                        width: 96,
                        height: 96,
                    },
                )));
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
                for index in 0..41 {
                    if index <= last {
                        counters.history[index].store(Some(std::sync::Arc::new(
                            super::super::TimedDetection {
                                at: at(index as u64 * 10),
                                sample: super::super::valid_test_sample(
                                    index as u64,
                                    47.5,
                                    47.5,
                                    20.0,
                                ),
                                width: 96,
                                height: 96,
                            },
                        )));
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
        }
        fn settings_with_frame(arrived_at: std::time::Instant) -> super::CameraSettingsStore {
            let settings = super::CameraSettingsStore {
                tracking: super::super::TrackingInputs::default(),
                capture_start: std::sync::Mutex::new(()),
                path: std::path::PathBuf::new(),
                persist: true,
                simulator: None,
                settings: std::sync::RwLock::new(super::super::CameraSettings::default()),
                load_error: None,
                performance: std::sync::RwLock::new(std::collections::BTreeMap::new()),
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
                    width: 96,
                    height: 96,
                    arrived_at,
                })));
            settings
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
        fn fr_set_004_detection_snapshot_reports_the_chosen_methods_and_their_cost() {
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
            assert_eq!(methods["D4"]["available"], false);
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
        fn fr_det_001_find_target_rejects_stale_live_frames_without_reopening() {
            let settings =
                settings_with_frame(std::time::Instant::now() - std::time::Duration::from_secs(1));
            let error = super::detect_target("not-a-connected-camera", &settings)
                .err()
                .expect("stale frame rejected");
            assert!(error.contains("falling behind"));
        }

        use super::{advance_preview_deadline, decode_luma, encode_luma_jpeg, push_latest};
        use std::time::Duration;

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

        #[test]
        fn fr_cap_004_extracts_packed_luma_without_jpeg_roundtrip() {
            let yuyv = [12, 128, 34, 128, 0, 0, 56, 128, 78, 128, 0, 0];
            let uyvy = [128, 12, 128, 34, 0, 0, 128, 56, 128, 78, 0, 0];
            for (bytes, fourcc) in [(&yuyv, "YUYV"), (&uyvy, "UYVY")] {
                assert_eq!(
                    decode_luma(bytes, 2, 2, 6, fourcc).expect("luma"),
                    [12, 34, 56, 78]
                );
                assert!(decode_luma(&bytes[..8], 2, 2, 6, fourcc).is_err());
            }
        }

        #[test]
        fn fr_cap_004_decodes_mjpeg_and_checks_frame_dimensions() {
            let jpeg = encode_luma_jpeg(&[64; 64], 8, 8).expect("JPEG");
            let luma = decode_luma(&jpeg, 8, 8, 0, "MJPG").expect("decoded luma");
            assert_eq!(luma.len(), 64);
            assert!(luma.iter().all(|value| value.abs_diff(64) <= 2));
            assert!(decode_luma(&jpeg, 16, 8, 0, "MJPG").is_err());
            assert!(decode_luma(&jpeg[..10], 8, 8, 0, "MJPG").is_err());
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
                        deadline = advance_preview_deadline(deadline, captured_at);
                    }
                }
                assert_eq!(previews, 250, "capture rate {capture_fps}");
            }
        }

        #[test]
        fn fr_cap_003_preview_cadence_resets_after_capture_stall() {
            let deadline = advance_preview_deadline(Duration::ZERO, Duration::from_secs(5));
            assert_eq!(deadline, Duration::from_millis(5040));
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod platform {
    use super::{
        CameraCalibration, CameraCircleObservation, CameraControl, CameraDevice, CameraModeSetting,
        CameraSettingsStore,
    };
    use serde_json::Value;

    pub fn enumerate() -> Vec<CameraDevice> {
        Vec::new()
    }

    pub fn ensure_session_capture(
        _id: String,
        _settings: std::sync::Arc<CameraSettingsStore>,
    ) -> Result<(), String> {
        Err("Native camera capture is not implemented for this platform".to_owned())
    }

    pub fn modes(_id: &str) -> Result<Value, String> {
        Err("Camera enumeration is not implemented for this platform yet".to_owned())
    }

    pub fn set_mode(
        _id: &str,
        _mode: &CameraModeSetting,
        _settings: &CameraSettingsStore,
    ) -> Result<CameraModeSetting, String> {
        Err("Camera mode selection is not implemented for this platform yet".to_owned())
    }

    pub fn preview_frame(_id: &str, _settings: &CameraSettingsStore) -> Result<Vec<u8>, String> {
        Err("Camera preview is not implemented for this platform yet".to_owned())
    }

    pub fn stream_preview(
        _id: &str,
        _settings: &CameraSettingsStore,
        _frames: tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    ) -> Result<(), String> {
        Err("Camera preview is not implemented for this platform yet".to_owned())
    }

    pub fn detect_target(
        _id: &str,
        _settings: &CameraSettingsStore,
    ) -> Result<Option<CameraCircleObservation>, String> {
        Err("Camera target detection is not implemented for this platform yet".to_owned())
    }

    pub fn lock_scale(
        _id: &str,
        _target_id: &str,
        _black_diameter_mm: f64,
        _settings: &CameraSettingsStore,
    ) -> Result<CameraCalibration, String> {
        Err("Camera calibration is not implemented for this platform yet".to_owned())
    }

    pub fn set_zero(
        _id: &str,
        _target_id: &str,
        _zero_x_mm: f64,
        _zero_y_mm: f64,
        _settings: &CameraSettingsStore,
    ) -> Result<CameraCalibration, String> {
        Err("Camera calibration is not implemented for this platform yet".to_owned())
    }

    pub fn capture_aim(
        _id: &str,
        _target_id: &str,
        _settings: &CameraSettingsStore,
    ) -> Result<oosst_core::AimPosition, String> {
        Err("Camera aim detection is not implemented for this platform yet".to_owned())
    }

    pub fn controls(
        _id: &str,
        _settings: &CameraSettingsStore,
    ) -> Result<Vec<CameraControl>, String> {
        Err("Camera controls are not implemented for this platform yet".to_owned())
    }

    pub fn set_control(
        _id: &str,
        _control_id: &str,
        _value: &Value,
        _settings: &CameraSettingsStore,
    ) -> Result<Value, String> {
        Err("Camera controls are not implemented for this platform yet".to_owned())
    }
}

pub fn select_device(settings: &CameraSettingsStore, device_id: &str) -> Result<(), String> {
    if !enumerate(settings)
        .iter()
        .any(|device| device.id == device_id && device.available)
    {
        return Err(format!("Camera {device_id} is not connected"));
    }
    settings.save_device(device_id)
}

pub use platform::{
    capture_aim, detect_target, ensure_session_capture, lock_scale, set_zero, stream_preview,
};
