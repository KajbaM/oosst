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

pub mod api;
pub mod camera;
pub mod microphone;

use crate::camera::{CameraCalibration, CameraDevice, CameraModeSetting};
use oosst_core::simulator::render::FrameRenderer;
use oosst_core::simulator::scenario::{in_fault, Event, FaultDevice, Scenario};
use oosst_core::simulator::sound::{scheduled_sounds, SoundEvent};
use oosst_core::simulator::trajectory::Trajectory;
use oosst_core::simulator::truth::{ground_truth, GroundTruth};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

/// Device id of the simulated camera.
pub const CAMERA_ID: &str = "oosst-sim-camera";
/// Device id of the simulated microphone.
pub const MICROPHONE_ID: &str = "oosst-sim-microphone";

/// Counters of the simulated devices (A10).
#[derive(Default)]
pub struct SimStats {
    pub frames_delivered: AtomicU64,
    /// Frames lost on purpose (`camera.drop_probability`).
    pub frames_dropped: AtomicU64,
    /// Frames skipped because the simulator thread was late.
    pub frames_late: AtomicU64,
    pub camera_disconnects: AtomicU64,
    pub audio_periods: AtomicU64,
    /// Samples not delivered during audio dropouts.
    pub audio_samples_lost: AtomicU64,
}

/// The loaded scenario and its devices' shared state.
pub struct SimDevices {
    pub path: PathBuf,
    pub scenario: Scenario,
    pub target: oosst_core::Target,
    pub trajectory: Trajectory,
    pub renderer: FrameRenderer,
    pub stats: SimStats,
    origin: Instant,
    /// Scenario events plus events injected at run time (FR-SIM-003).
    events: arc_swap::ArcSwap<Vec<Event>>,
    inject: Mutex<()>,
}

impl SimDevices {
    /// Reads and validates a scenario file.
    pub fn load(path: &Path) -> Result<Arc<Self>, String> {
        let json = std::fs::read_to_string(path)
            .map_err(|error| format!("Cannot read scenario {}: {error}", path.display()))?;
        let scenario = Scenario::from_json(&json)
            .map_err(|error| format!("Scenario {}: {error}", path.display()))?;
        Self::new(scenario, path.to_path_buf())
    }

    pub fn new(scenario: Scenario, path: PathBuf) -> Result<Arc<Self>, String> {
        let target_json = crate::target_data(&scenario.target_id)
            .ok_or_else(|| format!("Unknown scenario target {}", scenario.target_id))?;
        let target = oosst_core::Target::load(target_json)
            .map_err(|error| format!("Target {}: {error:?}", scenario.target_id))?;
        let trajectory = Trajectory::new(&scenario, target.black.diameter_mm);
        let renderer = FrameRenderer::new(&scenario, &target);
        let events = arc_swap::ArcSwap::from_pointee(scenario.events.clone());
        Ok(Arc::new(Self {
            path,
            scenario,
            target,
            trajectory,
            renderer,
            stats: SimStats::default(),
            origin: Instant::now(),
            events,
            inject: Mutex::new(()),
        }))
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
            | Event::ClockJump { t_s, .. } => t_s,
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

    /// The one camera mode of the scenario.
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

    /// The exact calibration of the scenario geometry: scale from
    /// `px_per_mm`, no zero offset (docs/10 §4).
    pub fn calibration(&self) -> Option<CameraCalibration> {
        Some(CameraCalibration {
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

    pub fn camera_device(&self) -> CameraDevice {
        let connected = self.camera_connected();
        CameraDevice {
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

    /// `GET /devices/cameras/{id}/modes` of the simulated camera.
    pub fn modes_json(&self) -> Value {
        let mode = self.mode();
        json!({
            "id": CAMERA_ID,
            "formats": [{
                "fourcc": mode.fourcc,
                "description": format!("Simulated {:?}", self.scenario.format),
                "sizes": [{
                    "width": mode.width,
                    "height": mode.height,
                    "frame_rates": [{
                        "interval_numerator": mode.interval_numerator,
                        "interval_denominator": mode.interval_denominator,
                        "fps": self.scenario.fps,
                    }],
                }],
            }],
        })
    }

    /// The scheduled sounds with the injected events.
    pub fn sounds(&self) -> Vec<SoundEvent> {
        let mut scenario = self.scenario.clone();
        scenario.events = self.events().as_ref().clone();
        scheduled_sounds(&scenario, &self.trajectory)
    }

    /// The ground truth (FR-SIM-002) with an optional sampled path.
    pub fn truth(&self, path: Option<(i64, i64, i64)>) -> GroundTruth {
        ground_truth(
            &self.scenario,
            &self.trajectory,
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
        json!({
            "active": true,
            "scenario": {
                "name": self.scenario.name,
                "path": self.path.display().to_string(),
                "seed": self.scenario.seed,
                "duration_s": self.scenario.duration_s,
                "target_id": self.scenario.target_id,
                "fire_mode": self.scenario.shots.fire_mode,
                "shots": self.trajectory.cycles().len(),
            },
            "now_us": now_us,
            "phase": self.trajectory.phase_at(now_us),
            "events": events.len(),
            "camera": {
                "id": CAMERA_ID,
                "connected": !in_fault(&events, now_us, FaultDevice::Camera),
                "frames_delivered": stats.frames_delivered.load(Ordering::Relaxed),
                "frames_dropped": stats.frames_dropped.load(Ordering::Relaxed),
                "frames_late": stats.frames_late.load(Ordering::Relaxed),
                "disconnects": stats.camera_disconnects.load(Ordering::Relaxed),
            },
            "microphone": {
                "id": MICROPHONE_ID,
                "dropout": in_fault(&events, now_us, FaultDevice::Microphone),
                "periods": stats.audio_periods.load(Ordering::Relaxed),
                "samples_lost": stats.audio_samples_lost.load(Ordering::Relaxed),
            },
        })
    }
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
        let cameras = crate::camera::enumerate(&store);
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
        assert!(crate::camera::controls(CAMERA_ID, &store)
            .expect("controls")
            .is_empty());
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
            camera::open(&simulator).is_err(),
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

    #[test]
    fn fr_cap_011_simulated_preview_is_a_jpeg_of_the_scene() {
        let simulator = devices();
        let jpeg = camera::preview_jpeg(&simulator).expect("preview");
        let image = image::load_from_memory(&jpeg).expect("jpeg").into_luma8();
        assert_eq!((image.width(), image.height()), (640, 480));
    }
}
