use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, RwLock,
    },
    time::Instant,
};

mod adapter;
mod aim;
pub(crate) mod bandwidth;
mod changes;
pub(crate) mod check_images;
pub(crate) mod controls;
mod counters;
mod damage_log;
pub(crate) mod debug;
mod decode_ahead;
mod devices;
mod drop_log;
mod find_target;
pub(crate) mod frame_time;
mod jpeg;
mod live_mode;
mod live_samples;
mod luma;
mod single_frame;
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
mod pipeline;
mod platform;
pub(crate) mod preview;
mod preview_loop;
mod radius_tail;
mod read_loop;
mod settings;
mod source;
#[cfg(target_os = "linux")]
pub(crate) mod sysfs;
#[cfg(test)]
mod test_support;
mod vision_loop;

pub use aim::{with_camera, CalibrationVersion, CalibrationVersions};
use counters::{DetectionSnapshot, PipelineCounters, TimedDetection};
pub(crate) use counters::{ARRIVAL_BINS, ARRIVAL_BIN_US};
#[cfg(test)]
pub use devices::set_mode;
use devices::simulator_for;
pub use devices::{controls, enumerate, modes, read_controls, reapply, set_control};
pub use live_mode::change_mode;
use live_samples::LatestLumaFrame;
pub use live_samples::{CameraSample, LiveAims, LivePosition, TriggerAim};
pub use settings::{
    CameraCalibration, CameraCircleObservation, CameraControl, CameraDevice, CameraModeSetting,
    CameraSettings, EquipmentCamera,
};
pub use source::{FrameSource, RawFrame, SourceFormat};
#[cfg(test)]
pub(crate) use test_support::valid_test_sample;

pub(crate) fn unix_ms_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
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
    /// The open modes, by camera id, for the advice of the warnings
    /// (FR-CAP-012, FR-CAP-016). They are not saved.
    open_modes: RwLock<BTreeMap<String, bandwidth::OpenMode>>,
    /// The current equipment profile id and its camera part. When it is
    /// set, it holds the control values and the mode (FR-CAP-007).
    equipment: RwLock<Option<(String, EquipmentCamera)>>,
    load_error: Option<String>,
    performance: RwLock<BTreeMap<String, Arc<PipelineCounters>>>,
    /// The current calibration versions of the current equipment profile
    /// (FR-CAL-015). Swapped in whole, read without waiting (A4).
    versions: arc_swap::ArcSwap<CalibrationVersions>,
    /// The turn of one change of the versions (`calibration_sync::turn`).
    pub version_turn: tokio::sync::Mutex<()>,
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
    /// A store that keeps `settings` only in the memory.
    fn with_settings(settings: CameraSettings) -> Self {
        Self {
            tracking: TrackingInputs::default(),
            link: crate::device_link::DeviceLink::default(),
            capture_starts: Mutex::default(),
            preview_slots: preview::Slots::default(),
            path: PathBuf::new(),
            persist: false,
            simulator: None,
            settings: RwLock::new(settings),
            fallback_modes: RwLock::default(),
            reapply_errors: RwLock::default(),
            open_modes: RwLock::default(),
            equipment: RwLock::new(None),
            versions: arc_swap::ArcSwap::default(),
            version_turn: tokio::sync::Mutex::default(),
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

    pub fn load() -> Self {
        Self::load_from(settings_path())
    }

    /// Loads `path`. A damaged file gives the defaults and a `load_error`.
    /// The first save keeps it as `station-settings.v1.damaged.json`
    /// (NFR-REL-009).
    pub(crate) fn load_from(path: PathBuf) -> Self {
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
        let mut store = Self::with_settings(settings);
        store.path = path;
        store.persist = true;
        store.damaged = crate::stored_file::Damaged::new(load_error.is_some());
        store.load_error = load_error;
        store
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
        let mut store = Self::with_settings(settings);
        store.simulator = Some(simulator);
        store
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
        let open_modes = self
            .open_modes
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let open = open_modes.get(device_id);
        performance["rate"]["usb_limit"] =
            serde_json::json!(open.and_then(|open| open.usb_limit.as_ref()));
        if performance["overload"]["warn"] == true {
            let delivered_fps = performance["rate"]["delivered_fps"].as_f64();
            let dropped_pct = performance["overload"]["pct"].as_f64();
            performance["overload"]["suggested"] = serde_json::json!(open
                .zip(dropped_pct)
                .and_then(|(open, dropped_pct)| open.slower(delivered_fps, dropped_pct)));
        }
        Some(performance)
    }

    /// Notes the mode that opens and the other modes of the camera, for the
    /// advice of the warnings (FR-CAP-012, FR-CAP-016).
    #[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
    fn note_mode_limits(&self, device_id: &str, open: bandwidth::OpenMode) {
        self.open_modes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(device_id.to_owned(), open);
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
