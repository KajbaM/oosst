//! Simulator camera and microphone devices driven by a scenario file
//! (FR-CAP-011, FR-SIM-001, FR-SIM-002, docs/19 §4, docs/14 §8.4).
//!
//! `--simulate <scenario.json>` replaces the real devices with these two
//! devices. They deliver raw frames and raw PCM at the capture boundary, so
//! everything after it is the normal pipeline: frame decode, detection
//! cascade, tracker, calibration transform, audio DSP and onset, gates
//! G1–G7, the shot decision, the session actor, storage and the stream hub.
//!
//! Clock: scenario time 0 is the instant when the station loads the
//! scenario. The simulated camera gives each frame the instant of its
//! mid-exposure time. The simulated microphone gives each audio period the
//! instant of its first sample. So the ground truth maps exactly to station
//! instants, and through the session clock origin to session time.
//!
//! A scripted path (`script`) runs on session time: when a session starts,
//! script time 0 moves to session time 0. The scripted shots and their
//! sounds move with it. Before the first session, script time is scenario
//! time.

pub mod api;
pub mod camera;
pub mod controls;
pub mod dataset;
pub mod microphone;
mod render_ahead;
pub mod sensors;

use crate::camera::{CameraCalibration, CameraDevice, CameraModeSetting};
use oosst_core::simulator::render::FrameRenderer;
use oosst_core::simulator::scenario::{in_fault, Event, FaultDevice, Scenario};
use oosst_core::simulator::sound::{injected_sound, scheduled_sounds, SoundEvent};
use oosst_core::simulator::trajectory::Trajectory;
use oosst_core::simulator::truth::{ground_truth, GroundTruth};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicI64, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

/// Device id of the simulated camera.
pub const CAMERA_ID: &str = "oosst-sim-camera";
/// Device id of the simulated microphone.
pub const MICROPHONE_ID: &str = "oosst-sim-microphone";
/// Display name of the simulated microphone.
pub const MICROPHONE_NAME: &str = "Simulated microphone";

/// The frame-rate dividers of the simulated camera modes.
const MODE_DIVIDERS: [u64; 3] = [1, 2, 4];

/// Counters of the simulated devices (A10).
#[derive(Default)]
pub struct SimStats {
    pub frames_delivered: AtomicU64,
    /// Frames lost on purpose (`camera.drop_probability`).
    pub frames_dropped: AtomicU64,
    /// Frames skipped because the simulator thread was late.
    pub frames_late: AtomicU64,
    /// Longest render and encode time of one frame, µs.
    pub max_frame_us: AtomicU64,
    /// Frames rendered and encoded. With `camera.frame_loop` it stops
    /// after the first pass of the loop (`soak-frame-loop`).
    pub frames_rendered: AtomicU64,
    /// Largest lateness of a frame before the camera skipped, µs.
    pub max_late_us: AtomicU64,
    pub camera_disconnects: AtomicU64,
    /// Open microphone inputs stopped by a `microphone_disconnect` fault.
    pub microphone_disconnects: AtomicU64,
    pub audio_periods: AtomicU64,
    /// Samples not delivered during audio dropouts.
    pub audio_samples_lost: AtomicU64,
}

/// The loaded scenario and its devices' shared state.
pub struct SimDevices {
    pub path: PathBuf,
    pub scenario: Scenario,
    pub target: oosst_core::Target,
    /// The trajectory with the current script origin.
    trajectory: arc_swap::ArcSwap<Trajectory>,
    /// Counts the changes of the script origin.
    script_changes: AtomicU64,
    pub renderer: FrameRenderer,
    pub stats: SimStats,
    /// The camera controls (E2E-08).
    pub controls: controls::SimControls,
    /// The errors of the last re-apply of the stored controls.
    reapply_errors: Mutex<std::collections::BTreeMap<String, String>>,
    origin: Instant,
    /// Scenario events plus events injected at run time (FR-SIM-003).
    events: arc_swap::ArcSwap<Vec<Event>>,
    inject: Mutex<()>,
    /// The recorded dataset of `replay` (FR-DATA-009), or none.
    pub playback: Option<Arc<dataset::Playback>>,
    /// Record mode of `record-raw --simulate` (FR-DATA-009, design D1 of
    /// `lossless-record-simulator`): the devices lose no data.
    record: bool,
    /// The camera clock (design D7 of `lossless-record-simulator`): the
    /// scenario time of the newest frame that the camera sensor delivered
    /// or dropped on purpose, µs. `i64::MIN` while no camera runs.
    camera_clock_us: AtomicI64,
    /// The frames of the frame loop of the last closed camera. A camera
    /// that opens again does not render them again (`thread-priority`
    /// design D5).
    frame_loop: Mutex<Option<camera::FrameLoop>>,
}

impl SimDevices {
    /// Reads and validates a scenario file.
    pub fn load(path: &Path) -> Result<Arc<Self>, String> {
        Self::new(read_scenario(path)?, path.to_path_buf())
    }

    /// The devices of `record-raw --simulate` (FR-DATA-009): a scenario
    /// file in record mode. The camera delivers each frame of the scenario,
    /// and the camera and the microphone wait for the pipeline instead of
    /// dropping data. Only `record-raw` uses it; a live session and
    /// `replay` do not.
    pub fn load_recording(path: &Path) -> Result<Arc<Self>, String> {
        Self::with_playback(read_scenario(path)?, path.to_path_buf(), None, true)
    }

    /// The devices of `replay`: they play a recorded dataset folder
    /// (FR-DATA-009, docs/19 §3.2).
    pub fn from_dataset(folder: &Path) -> Result<Arc<Self>, String> {
        let playback = dataset::Playback::load(folder)?;
        let scenario = Scenario::from_json(&playback.scenario_json()?)
            .map_err(|error| format!("Dataset {}: {error}", folder.display()))?;
        Self::with_playback(
            scenario,
            folder.to_path_buf(),
            Some(Arc::new(playback)),
            false,
        )
    }

    pub fn new(scenario: Scenario, path: PathBuf) -> Result<Arc<Self>, String> {
        Self::with_playback(scenario, path, None, false)
    }

    fn with_playback(
        scenario: Scenario,
        path: PathBuf,
        playback: Option<Arc<dataset::Playback>>,
        record: bool,
    ) -> Result<Arc<Self>, String> {
        let target_json = crate::target_data(&scenario.target_id)
            .ok_or_else(|| format!("Unknown scenario target {}", scenario.target_id))?;
        let target = oosst_core::Target::load(&target_json)
            .map_err(|error| format!("Target {}: {error:?}", scenario.target_id))?;
        let trajectory = Trajectory::new(&scenario, target.black.diameter_mm);
        let renderer = FrameRenderer::new(&scenario, &target);
        let events = arc_swap::ArcSwap::from_pointee(scenario.events.clone());
        let controls = controls::SimControls::new(scenario.exposure_us);
        Ok(Arc::new(Self {
            path,
            scenario,
            target,
            trajectory: arc_swap::ArcSwap::from_pointee(trajectory),
            script_changes: AtomicU64::new(0),
            renderer,
            stats: SimStats::default(),
            controls,
            reapply_errors: Mutex::new(std::collections::BTreeMap::new()),
            origin: Instant::now(),
            events,
            inject: Mutex::new(()),
            playback,
            record,
            camera_clock_us: AtomicI64::new(i64::MIN),
            frame_loop: Mutex::new(None),
        }))
    }

    /// True in the record mode of `record-raw --simulate` (FR-DATA-009).
    pub fn record_mode(&self) -> bool {
        self.record
    }

    /// The camera sensor reached the frame at scenario time `t_us`
    /// (design D7).
    pub fn note_camera_frame(&self, t_us: i64) {
        self.camera_clock_us.fetch_max(t_us, Ordering::AcqRel);
    }

    /// The camera closed: the camera clock is clear (design D7).
    pub fn clear_camera_clock(&self) {
        self.camera_clock_us.store(i64::MIN, Ordering::Release);
    }

    /// The scenario time of the newest frame of the running camera, µs, or
    /// none while no camera runs (design D7).
    pub fn camera_clock_us(&self) -> Option<i64> {
        let clock = self.camera_clock_us.load(Ordering::Acquire);
        (clock != i64::MIN).then_some(clock)
    }

    /// True when the microphone in record mode can deliver a period that
    /// starts at scenario time `t_us`: no camera runs, or the camera has
    /// reached `t_us` (FR-DATA-009, design D7). A live session and `replay`
    /// never wait for the camera (A4).
    pub fn audio_may_start(&self, t_us: i64) -> bool {
        !self.record || self.camera_clock_us().is_none_or(|clock| t_us <= clock)
    }

    /// True when the devices lose no data: the dataset devices of `replay`
    /// and the devices in record mode (FR-DATA-009). The capture loop and
    /// the audio service then wait for the pipeline. The devices of a live
    /// session behave like real devices and never wait (A4).
    pub fn lossless(&self) -> bool {
        self.playback.is_some() || self.record
    }

    /// Scenario time of a station instant, µs.
    pub fn scenario_us(&self, at: Instant) -> i64 {
        match at.checked_duration_since(self.origin) {
            Some(after) => i64::try_from(after.as_micros()).unwrap_or(i64::MAX),
            None => -i64::try_from(self.origin.duration_since(at).as_micros()).unwrap_or(i64::MAX),
        }
    }

    /// Scenario time now, µs.
    pub fn now_us(&self) -> i64 {
        self.scenario_us(Instant::now())
    }

    /// The clock of the timeouts: in a replay, the data clock of
    /// [`dataset::Playback::clock_us`] with the newest processed frame
    /// time; else `now` (FR-DATA-009).
    pub fn replay_clock(&self, newest_frame: Option<Instant>, now: Instant) -> Instant {
        match &self.playback {
            Some(playback) => self.instant_at(playback.clock_us(
                newest_frame.map(|at| self.scenario_us(at)),
                self.scenario_us(now),
            )),
            None => now,
        }
    }

    /// The station instant of scenario time `t_us`.
    pub fn instant_at(&self, t_us: i64) -> Instant {
        if t_us >= 0 {
            self.origin + Duration::from_micros(t_us.unsigned_abs())
        } else {
            self.origin
                .checked_sub(Duration::from_micros(t_us.unsigned_abs()))
                .unwrap_or(self.origin)
        }
    }

    /// The trajectory with the current script origin.
    pub fn trajectory(&self) -> Arc<Trajectory> {
        self.trajectory.load_full()
    }

    /// Moves script time 0 to the station instant `at`, the session time 0
    /// of a new session (docs/19 §4.5). A scenario without a script does
    /// not change.
    pub fn set_script_origin(&self, at: Instant) {
        if self.scenario.script.is_none() {
            return;
        }
        let moved = self.trajectory().with_script_origin(self.scenario_us(at));
        self.trajectory.store(Arc::new(moved));
        self.script_changes.fetch_add(1, Ordering::AcqRel);
    }

    /// The number of script origin changes. The microphone renders its
    /// sounds again when the number changes.
    pub fn script_changes(&self) -> u64 {
        self.script_changes.load(Ordering::Acquire)
    }

    /// Scenario events and injected events.
    pub fn events(&self) -> Arc<Vec<Event>> {
        self.events.load_full()
    }

    /// Adds an event at run time (FR-SIM-003). `t_s` of the event is
    /// relative to now; the stored event has the absolute scenario time.
    pub fn inject(&self, mut event: Event) -> Result<Event, String> {
        let now_s = self.now_us() as f64 / 1e6;
        let start = match &mut event {
            Event::NeighbourShot { t_s, .. }
            | Event::HandlingNoise { t_s, .. }
            | Event::CameraDisconnect { t_s, .. }
            | Event::AudioDropout { t_s, .. }
            | Event::MicrophoneDisconnect { t_s, .. }
            | Event::ClockJump { t_s, .. }
            | Event::SensorDisconnect { t_s, .. }
            | Event::SensorDrop { t_s, .. }
            | Event::SensorClockJump { t_s, .. } => t_s,
        };
        if !start.is_finite() || *start < 0.0 || *start > 3600.0 {
            return Err("The event delay t_s must be in [0, 3600] s".to_owned());
        }
        *start += now_s;
        let mut check = self.scenario.clone();
        check.events = vec![event.clone()];
        check.validate()?;
        let _guard = self
            .inject
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut events = self.events.load().as_ref().clone();
        events.push(event.clone());
        self.events.store(Arc::new(events));
        Ok(event)
    }

    /// True while no camera fault window is open.
    pub fn camera_connected(&self) -> bool {
        !in_fault(&self.events(), self.now_us(), FaultDevice::Camera)
    }

    /// The errors of the last re-apply of the stored controls, by id.
    pub fn reapply_errors(&self) -> std::collections::BTreeMap<String, String> {
        self.reapply_errors
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn set_reapply_errors(&self, errors: std::collections::BTreeMap<String, String>) {
        *self
            .reapply_errors
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = errors;
    }

    /// True while no microphone disconnect window is open.
    pub fn microphone_connected(&self) -> bool {
        !in_fault(&self.events(), self.now_us(), FaultDevice::MicrophoneLink)
    }

    /// The scenario camera mode (the default mode).
    pub fn mode(&self) -> CameraModeSetting {
        let (numerator, denominator) = self.scenario.frame_interval();
        CameraModeSetting {
            fourcc: self.scenario.format.fourcc().to_owned(),
            width: self.scenario.resolution[0],
            height: self.scenario.resolution[1],
            interval_numerator: numerator,
            interval_denominator: denominator,
        }
    }

    /// The camera modes: the scenario rate divided by 1, 2 and 4, while
    /// the rate stays at least 1 fps.
    pub fn modes(&self) -> Vec<CameraModeSetting> {
        let base = self.mode();
        MODE_DIVIDERS
            .iter()
            .filter(|&&divider| self.scenario.fps / divider as f64 >= 1.0)
            .map(|&divider| CameraModeSetting {
                interval_numerator: base.interval_numerator * divider as u32,
                ..base.clone()
            })
            .collect()
    }

    /// The divider of a camera mode, when the camera has the mode.
    pub fn divider(&self, mode: &CameraModeSetting) -> Option<u64> {
        MODE_DIVIDERS
            .iter()
            .zip(self.modes())
            .find(|(_, candidate)| candidate == mode)
            .map(|(&divider, _)| divider)
    }

    /// The exact calibration of the scenario geometry: scale from
    /// `px_per_mm`, no zero offset (docs/10 §4). `None` when the scenario has
    /// `camera.calibrated` = false (FR-CAL-007).
    pub fn calibration(&self) -> Option<CameraCalibration> {
        self.scenario.camera.calibrated.then(|| CameraCalibration {
            target_id: self.scenario.target_id.clone(),
            px_per_nominal_mm: self.scenario.px_per_mm,
            image_width: self.scenario.resolution[0],
            image_height: self.scenario.resolution[1],
            zero_x_mm: 0.0,
            zero_y_mm: 0.0,
            quality_warning: None,
            radius_px: Some(self.renderer.radius_px()),
            saved_unix_ms: Some(crate::camera::unix_ms_now()),
        })
    }

    fn display_name(&self) -> String {
        if self.scenario.name.is_empty() {
            "Simulated camera".to_owned()
        } else {
            format!("Simulated camera ({})", self.scenario.name)
        }
    }

    /// Waits as long as the simulated camera needs for one answer
    /// (`camera.answer_ms`).
    pub fn wait_for_answer(&self) {
        let answer = Duration::from_millis(self.scenario.camera.answer_ms.into());
        if !answer.is_zero() {
            std::thread::sleep(answer);
        }
    }

    pub fn camera_device(&self) -> CameraDevice {
        let connected = self.camera_connected();
        let speed = self.scenario.camera.usb_speed_mbps;
        CameraDevice {
            identity: Some(oosst_core::devices::identity::DeviceIdentity {
                name: self.display_name(),
                ..Default::default()
            }),
            usb_speed_mbps: (speed > 0).then_some(speed),
            id: CAMERA_ID.to_owned(),
            name: self.display_name(),
            path: self.path.display().to_string(),
            bus: Some("simulator".to_owned()),
            driver: Some("oosst-sim".to_owned()),
            available: connected,
            diagnostic: (!connected)
                .then(|| "Simulated camera disconnect (scenario fault)".to_owned()),
        }
    }

    /// `GET /devices/cameras/{id}/modes` of the simulated camera, with
    /// the bandwidth of each mode (FR-CAP-002).
    pub fn modes_json(&self) -> Value {
        let base = self.mode();
        let rates: Vec<Value> = self
            .modes()
            .iter()
            .map(|mode| {
                json!({
                    "interval_numerator": mode.interval_numerator,
                    "interval_denominator": mode.interval_denominator,
                    "fps": crate::camera::bandwidth::mode_fps(mode),
                })
            })
            .collect();
        let speed = self.scenario.camera.usb_speed_mbps;
        crate::camera::bandwidth::annotate_modes(
            json!({
                "id": CAMERA_ID,
                "formats": [{
                    "fourcc": base.fourcc,
                    "description": format!("Simulated {:?}", self.scenario.format),
                    "sizes": [{
                        "width": base.width,
                        "height": base.height,
                        "frame_rates": rates,
                    }],
                }],
            }),
            (speed > 0).then_some(speed),
        )
    }

    /// The scheduled sounds with the injected events.
    pub fn sounds(&self) -> Vec<SoundEvent> {
        let mut sounds = scheduled_sounds(&self.scenario, &self.trajectory());
        let events = self.events();
        sounds.extend(
            events
                .iter()
                .skip(self.scenario.events.len())
                .enumerate()
                .filter_map(|(ordinal, event)| injected_sound(event, ordinal as u64)),
        );
        sounds.sort_by_key(|sound| sound.onset_us);
        sounds
    }

    /// The number of events of the scenario file. The injected events
    /// follow them in [`Self::events`] (FR-SIM-003).
    pub fn file_events(&self) -> usize {
        self.scenario.events.len()
    }

    /// The ground truth (FR-SIM-002) with an optional sampled path.
    pub fn truth(&self, path: Option<(i64, i64, i64)>) -> GroundTruth {
        ground_truth(
            &self.scenario,
            &self.trajectory(),
            &self.target,
            &self.sounds(),
            &self.events(),
            path,
        )
    }

    /// Status for `/api/v1/simulator` and the diagnostics.
    pub fn status_json(&self) -> Value {
        let now_us = self.now_us();
        let events = self.events();
        let stats = &self.stats;
        let trajectory = self.trajectory();
        json!({
            "active": true,
            "scenario": {
                "name": self.scenario.name,
                "path": self.path.display().to_string(),
                "seed": self.scenario.seed,
                "duration_s": self.scenario.duration_s,
                "target_id": self.scenario.target_id,
                "fire_mode": self.scenario.shots.fire_mode,
                "shots": trajectory.cycles().len(),
            },
            "now_us": now_us,
            "phase": trajectory.phase_at(now_us),
            "events": events.len(),
            "camera": {
                "id": CAMERA_ID,
                "connected": !in_fault(&events, now_us, FaultDevice::Camera),
                "frames_delivered": stats.frames_delivered.load(Ordering::Relaxed),
                "frames_dropped": stats.frames_dropped.load(Ordering::Relaxed),
                "frames_late": stats.frames_late.load(Ordering::Relaxed),
                "max_frame_us": stats.max_frame_us.load(Ordering::Relaxed),
                "frames_rendered": stats.frames_rendered.load(Ordering::Relaxed),
                "frame_loop": self.scenario.camera.frame_loop,
                "max_late_us": stats.max_late_us.load(Ordering::Relaxed),
                "disconnects": stats.camera_disconnects.load(Ordering::Relaxed),
                "half_rate": self.controls.half_rate(),
            },
            "microphone": {
                "id": MICROPHONE_ID,
                "connected": !in_fault(&events, now_us, FaultDevice::MicrophoneLink),
                "disconnects": stats.microphone_disconnects.load(Ordering::Relaxed),
                "dropout": in_fault(&events, now_us, FaultDevice::Microphone),
                "periods": stats.audio_periods.load(Ordering::Relaxed),
                "samples_lost": stats.audio_samples_lost.load(Ordering::Relaxed),
            },
        })
    }
}

/// Reads and validates a scenario file.
fn read_scenario(path: &Path) -> Result<Scenario, String> {
    let json = std::fs::read_to_string(path)
        .map_err(|error| format!("Cannot read scenario {}: {error}", path.display()))?;
    Scenario::from_json(&json).map_err(|error| format!("Scenario {}: {error}", path.display()))
}

/// Sleeps until `due`, in slices, so a stop flag is seen within 50 ms.
pub(crate) fn sleep_until(due: Instant, stop: impl Fn() -> bool) -> bool {
    loop {
        if stop() {
            return false;
        }
        let now = Instant::now();
        if now >= due {
            return true;
        }
        std::thread::sleep((due - now).min(Duration::from_millis(50)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::CameraSettingsStore;

    const SCENARIO: &str = include_str!("../../../../testdata/scenarios/basic_ap10.json");

    fn devices() -> Arc<SimDevices> {
        let scenario = Scenario::from_json(SCENARIO).expect("scenario");
        SimDevices::new(scenario, PathBuf::from("basic_ap10.json")).expect("devices")
    }

    /// A small dataset folder of 5 frames and 0.1 s of audio for the
    /// devices of `replay`. The caller removes it.
    pub(super) fn dataset_folder() -> PathBuf {
        let folder = std::env::temp_dir().join(format!("oosst-sim-mode-{}", uuid::Uuid::now_v7()));
        let tap = crate::recording::RecorderTap::default();
        let origin = Instant::now();
        for seq in 0..5_u64 {
            tap.push_frame(
                origin,
                oosst_core::dataset::FrameRecord {
                    t_us: seq as i64 * 10_000,
                    seq,
                    width: 64,
                    height: 48,
                    format: oosst_core::dataset::FrameFormat::Grey8,
                    exposure_us: 1000,
                    bytes: vec![128; 64 * 48],
                },
            );
        }
        for index in 0..4800 {
            tap.push_sample(0.0, index, 48_000, |_| 0);
        }
        let info = crate::recording::RecordingInfo {
            target_id: "issf_10m_air_pistol".to_owned(),
            ..crate::recording::RecordingInfo::default()
        };
        crate::recording::write_dataset(
            &tap,
            &folder,
            Duration::from_millis(50),
            &info,
            |us| us,
            |_| 0,
        )
        .expect("dataset");
        folder
    }

    /// FR-DATA-009 (design D1 of `lossless-record-simulator`): only the
    /// devices of `record-raw --simulate` have the record mode. A live
    /// session and `replay` do not.
    #[test]
    fn fr_data_009_only_record_raw_sets_the_record_mode() {
        let scenario_path = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/scenarios/basic_ap10.json"
        ));
        let live = SimDevices::load(&scenario_path).expect("live devices");
        assert!(!live.record_mode());
        assert!(!live.lossless(), "a live session behaves like real devices");
        let recording = SimDevices::load_recording(&scenario_path).expect("record devices");
        assert!(recording.record_mode());
        assert!(recording.lossless());
        assert_eq!(recording.scenario, live.scenario);

        // `replay` plays a dataset folder: lossless, but not in record mode.
        let folder = dataset_folder();
        let replay = SimDevices::from_dataset(&folder).expect("replay devices");
        let _ = std::fs::remove_dir_all(&folder);
        assert!(!replay.record_mode());
        assert!(replay.lossless());
    }

    #[test]
    fn fr_cap_011_simulator_mode_selects_and_calibrates_the_simulated_camera() {
        let simulator = devices();
        let mode = simulator.mode();
        assert_eq!(
            (mode.fourcc.as_str(), mode.width, mode.height),
            ("MJPG", 640, 480)
        );
        assert_eq!(
            (mode.interval_numerator, mode.interval_denominator),
            (1, 100)
        );
        let calibration = simulator.calibration().expect("calibration");
        assert_eq!(calibration.px_per_nominal_mm, 1.7);
        assert!((calibration.radius_px.unwrap_or(0.0) - 59.5 / 2.0 * 1.7).abs() < 1e-9);
        let store = CameraSettingsStore::simulated(Arc::clone(&simulator));
        let snapshot = store.snapshot();
        assert_eq!(snapshot.selected_device_id.as_deref(), Some(CAMERA_ID));
        assert!(snapshot
            .calibrations
            .contains_key(&format!("{CAMERA_ID}|issf_10m_air_pistol")));
        let cameras = crate::camera::enumerate(&store).expect("cameras");
        assert_eq!(cameras.len(), 1);
        assert_eq!(cameras[0].id, CAMERA_ID);
        assert!(
            crate::camera::modes("video0", &store).is_err(),
            "real cameras are hidden"
        );
        assert_eq!(
            crate::camera::modes(CAMERA_ID, &store).expect("modes")["formats"][0]["fourcc"],
            "MJPG"
        );
        let mut other = mode.clone();
        other.interval_denominator = 30;
        assert!(crate::camera::set_mode(CAMERA_ID, &other, &store).is_err());
        assert!(crate::camera::set_mode(CAMERA_ID, &mode, &store).is_ok());
        let mut half = mode.clone();
        half.interval_numerator = 2;
        assert_eq!(simulator.divider(&half), Some(2));
        assert!(crate::camera::set_mode(CAMERA_ID, &half, &store).is_ok());
        assert_eq!(simulator.modes().len(), 3);
        assert_eq!(
            crate::camera::modes(CAMERA_ID, &store).expect("modes")["formats"][0]["sizes"][0]
                ["frame_rates"][1]["fps"],
            50.0
        );
        assert_eq!(
            crate::camera::controls(CAMERA_ID, &store)
                .expect("controls")
                .len(),
            10
        );
    }

    #[test]
    fn fr_sim_003_injected_events_start_now_and_reach_truth_and_devices() {
        let simulator = devices();
        let before = simulator.sounds().len();
        let event = simulator
            .inject(Event::CameraDisconnect {
                t_s: 0.0,
                duration_s: 5.0,
            })
            .expect("disconnect");
        assert!(
            event.t_s() >= 0.0 && event.t_s() < 5.0,
            "absolute scenario time"
        );
        assert!(!simulator.camera_connected());
        assert!(!simulator.camera_device().available);
        assert!(
            camera::open(&simulator, &simulator.mode()).is_err(),
            "no open during the fault"
        );
        simulator
            .inject(Event::NeighbourShot {
                t_s: 1.0,
                db: -30.0,
            })
            .expect("neighbour");
        assert_eq!(simulator.sounds().len(), before + 1);
        assert_eq!(simulator.truth(None).events.len(), 5);
        assert!(simulator
            .inject(Event::NeighbourShot {
                t_s: -1.0,
                db: -30.0
            })
            .is_err());
        assert!(simulator
            .inject(Event::AudioDropout {
                t_s: 0.0,
                duration_s: 0.0
            })
            .is_err());
        let status = simulator.status_json();
        assert_eq!(status["camera"]["connected"], false);
        assert_eq!(status["events"], 5);
    }

    /// The time between two frames with consecutive numbers. A busy computer
    /// makes the simulated camera skip a frame, so the first pair can have a
    /// gap. A camera that skips a number for each frame never has such a pair.
    fn frame_step(source: &mut dyn crate::camera::FrameSource) -> std::time::Duration {
        let mut last = source.next_frame().expect("frame");
        for _ in 0..200 {
            let next = source.next_frame().expect("frame");
            if next.sequence == last.sequence + 1 {
                return next.arrived_at.duration_since(last.arrived_at);
            }
            last = next;
        }
        panic!("no two frames with consecutive numbers");
    }

    #[test]
    fn fr_cap_002_simulated_usb_link_refuses_a_mode_above_the_budget() {
        let mut scenario = Scenario::from_json(SCENARIO).expect("scenario");
        scenario.format = oosst_core::simulator::scenario::PixelFormat::Grey;
        scenario.camera.usb_speed_mbps = 480;
        let simulator = SimDevices::new(scenario, PathBuf::from("usb2.json")).expect("devices");
        let full = simulator.mode();
        let error = camera::open(&simulator, &full)
            .err()
            .expect("100 fps GREY does not fit USB 2.0");
        assert!(
            error.ends_with("Select a lower mode: GREY 640×480 at 50 fps."),
            "{error}"
        );
        let rates = &simulator.modes_json()["formats"][0]["sizes"][0]["frame_rates"];
        assert_eq!(rates[0]["bandwidth"]["level"], "insufficient");
        assert_eq!(rates[1]["bandwidth"]["level"], "ok");
        assert_eq!(simulator.camera_device().usb_speed_mbps, Some(480));
        let half = simulator.modes()[1].clone();
        let mut source = camera::open(&simulator, &half).expect("50 fps fits");
        assert_eq!(source.format().period_us, 20_000);
        assert_eq!(
            frame_step(&mut *source),
            std::time::Duration::from_millis(20)
        );
    }

    #[test]
    fn fr_cap_012_auto_exposure_priority_halves_the_delivered_rate() {
        let simulator = devices();
        simulator
            .controls
            .set(controls::EXPOSURE_DYNAMIC_FRAMERATE, &json!(true))
            .expect("priority");
        let mut source = camera::open(&simulator, &simulator.mode()).expect("open");
        assert_eq!(
            source.format().period_us,
            10_000,
            "the mode rate stays 100 fps"
        );
        assert_eq!(
            frame_step(&mut *source),
            std::time::Duration::from_millis(20)
        );
        assert_eq!(simulator.status_json()["camera"]["half_rate"], true);
    }

    #[test]
    fn fr_cap_008_microphone_disconnect_window_is_reported() {
        let simulator = devices();
        assert!(simulator.microphone_connected());
        simulator
            .inject(Event::MicrophoneDisconnect {
                t_s: 0.0,
                duration_s: 2.0,
            })
            .expect("disconnect");
        assert!(!simulator.microphone_connected());
        assert_eq!(simulator.status_json()["microphone"]["connected"], false);
    }

    #[test]
    fn fr_cap_011_simulated_preview_is_a_jpeg_of_the_scene() {
        let simulator = devices();
        let jpeg = camera::preview_jpeg(&simulator).expect("preview");
        let image = image::load_from_memory(&jpeg).expect("jpeg").into_luma8();
        assert_eq!((image.width(), image.height()), (640, 480));
    }
}
