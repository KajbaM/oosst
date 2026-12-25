//! Source adapters (docs/18 §2 and §1 X3, FR-EXT-002).
//!
//! Each input of the station is a source adapter: the camera (V4L2), the
//! microphone (audio), the simulator and each external sensor. Each adapter gives the same four
//! answers through [`SourceAdapter`]: the devices that it finds, its status,
//! its controls and the streams that it produces. `GET /api/v1/devices/sources` lists the inputs through this
//! interface only.
//!
//! The adapters call the same device functions as the device endpoints, so
//! each answer has one implementation. They do not start a capture and they
//! do not touch the real-time threads (A4). The capture calls of docs/18 §2
//! (`open`, `start`, `stop`) stay in the camera pipeline, in the audio
//! service and in the sensor manager (`crate::sensors`).

use crate::{
    audio::AudioService,
    camera::{self, CameraControl, CameraDevice, CameraSettingsStore},
    device_link::{LinkState, LinkStatus},
    sim::SimDevices,
    AppState,
};
use axum::{extract::State, http::StatusCode, Json};
use oosst_core::{
    settings::Settings,
    stream::{KindDescriptor, StreamKind},
};
use serde::Serialize;
use serde_json::{Number, Value};
use std::sync::Arc;

/// The kind of a source adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Camera,
    Audio,
    Simulator,
    /// One external sensor (FR-SEN-002).
    Sensor,
}

/// A device that an adapter finds.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    /// How the device connects: `v4l2`, `audio` or `simulator`.
    pub transport: &'static str,
    pub available: bool,
    /// The stream kinds that the device can produce, for example `aim.v1`.
    pub capabilities: Vec<&'static str>,
}

/// The status of a source.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct SourceStatus {
    /// True when data arrives, or when the device watcher finds the
    /// selected device.
    pub connected: bool,
    /// Battery charge in %; `None` for a device without a battery.
    pub battery_pct: Option<f64>,
    /// Signal quality in %; `None` for a wired device.
    pub signal_pct: Option<f64>,
    pub errors: Vec<String>,
}

/// A control of a source. It uses the model of the camera controls
/// (docs/17 §4.1) with a unit and numbers that can be fractions.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ControlDescriptor {
    pub device_id: String,
    pub key: String,
    pub name: String,
    /// `int`, `float`, `bool`, `menu`, `int_menu`, `button`, `bitmask` or
    /// `unsupported`.
    pub kind: String,
    pub unit: Option<&'static str>,
    pub minimum: Option<Number>,
    pub maximum: Option<Number>,
    pub step: Option<Number>,
    pub default: Value,
    pub current: Value,
    pub read_only: bool,
    pub disabled_reason: Option<String>,
    pub menu: Option<Vec<String>>,
}

/// A stream that a source produces.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StreamDescriptor {
    /// The device of the stream; `None` when no device is selected.
    pub device_id: Option<String>,
    /// The registry entry of the kind: layout, channels, units, scales and
    /// tags (docs/18 §1 X1).
    pub kind: KindDescriptor,
    /// The rate of this source in Hz; `None` for an irregular stream.
    pub rate_hz: Option<f64>,
}

/// The interface of every input (docs/18 §2).
pub trait SourceAdapter: Send + Sync {
    fn kind(&self) -> SourceKind;
    /// The devices of this source. An error tells why the list failed.
    fn discover(&self) -> Result<Vec<DeviceInfo>, String>;
    fn status(&self) -> SourceStatus;
    /// The controls of the selected devices. An error tells why the
    /// station could not read them.
    fn controls(&self) -> Result<Vec<ControlDescriptor>, String>;
    fn streams(&self) -> Vec<StreamDescriptor>;
    /// The selection and the counters of a sensor (docs/17 §4.1); `None`
    /// for each other input.
    fn sensor(&self) -> Option<Value> {
        None
    }
}

/// The answers of one adapter (`GET /api/v1/devices/sources`).
#[derive(Debug, Serialize)]
pub struct SourceListing {
    pub kind: SourceKind,
    pub devices: Vec<DeviceInfo>,
    pub devices_error: Option<String>,
    pub status: SourceStatus,
    pub controls: Vec<ControlDescriptor>,
    pub controls_error: Option<String>,
    pub streams: Vec<StreamDescriptor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sensor: Option<Value>,
}

impl SourceListing {
    pub fn of(adapter: &dyn SourceAdapter) -> Self {
        let (devices, devices_error) = split(adapter.discover());
        let (controls, controls_error) = split(adapter.controls());
        Self {
            kind: adapter.kind(),
            devices,
            devices_error,
            status: adapter.status(),
            controls,
            controls_error,
            streams: adapter.streams(),
            sensor: adapter.sensor(),
        }
    }
}

fn split<T>(result: Result<Vec<T>, String>) -> (Vec<T>, Option<String>) {
    match result {
        Ok(items) => (items, None),
        Err(error) => (Vec::new(), Some(error)),
    }
}

/// The adapters of the station. Simulator mode replaces the camera and the
/// microphone with the simulator (FR-CAP-011).
pub fn station_adapters(
    camera: &Arc<CameraSettingsStore>,
    audio: &Arc<AudioService>,
) -> Vec<Box<dyn SourceAdapter>> {
    match camera.simulator() {
        Some(simulator) => vec![Box::new(SimulatorSource {
            simulator: Arc::clone(simulator),
            camera: Arc::clone(camera),
            audio: Arc::clone(audio),
        })],
        None => vec![
            Box::new(CameraSource {
                settings: Arc::clone(camera),
            }),
            Box::new(AudioSource {
                audio: Arc::clone(audio),
            }),
        ],
    }
}

/// `GET /api/v1/devices/sources`: every input through the adapter
/// interface. Device calls can block, so they run off the async threads.
pub async fn list(
    State(state): State<AppState>,
    role: Option<axum::Extension<crate::access::Role>>,
) -> Result<Json<Vec<SourceListing>>, (StatusCode, String)> {
    let camera = Arc::clone(&state.camera_settings);
    let audio = Arc::clone(&state.audio);
    let role = role.map(|axum::Extension(role)| role);
    tokio::task::spawn_blocking(move || {
        let mut adapters = station_adapters(&camera, &audio);
        adapters.extend(crate::sensors::sources(&state.sensors, role));
        adapters
            .iter()
            .map(|adapter| SourceListing::of(adapter.as_ref()))
            .collect()
    })
    .await
    .map(Json)
    .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))
}

/// The native camera (V4L2 on Linux, Media Foundation on Windows).
pub struct CameraSource {
    pub settings: Arc<CameraSettingsStore>,
}

fn camera_info(device: CameraDevice, transport: &'static str) -> DeviceInfo {
    DeviceInfo {
        id: device.id,
        name: device.name,
        transport,
        available: device.available,
        capabilities: vec![StreamKind::Aim.id()],
    }
}

fn camera_control(device_id: &str, control: CameraControl) -> ControlDescriptor {
    ControlDescriptor {
        device_id: device_id.to_owned(),
        key: control.id,
        name: control.name,
        kind: control.kind,
        unit: None,
        minimum: Some(control.minimum.into()),
        maximum: Some(control.maximum.into()),
        step: Some(control.step.into()),
        default: control.default.into(),
        current: control.current,
        read_only: control.read_only,
        disabled_reason: control.disabled_reason,
        menu: control.menu,
    }
}

/// The end of each message about a device that the station does not find.
const NOT_CONNECTED: &str = "is not connected";

/// Status from a device link; `connected` also when the watcher finds the
/// device. The error of the link can already tell that the device is not
/// connected; then the result of the watcher adds no second message.
fn link_status(link: &LinkState, device: &str) -> SourceStatus {
    let mut errors = Vec::new();
    if link.status == LinkStatus::Lost {
        errors.extend(link.last_error.clone());
    }
    if let (Some(false), Some(id)) = (link.present, &link.device_id) {
        if !errors.iter().any(|error| error.ends_with(NOT_CONNECTED)) {
            errors.push(format!("{device} {id} {NOT_CONNECTED}"));
        }
    }
    SourceStatus {
        connected: link.status == LinkStatus::Connected || link.present == Some(true),
        errors,
        ..SourceStatus::default()
    }
}

fn aim_stream(device_id: Option<String>, fps: Option<f64>) -> StreamDescriptor {
    StreamDescriptor {
        device_id,
        kind: StreamKind::Aim.descriptor(),
        rate_hz: fps.or(StreamKind::Aim.nominal_rate_hz()),
    }
}

impl SourceAdapter for CameraSource {
    fn kind(&self) -> SourceKind {
        SourceKind::Camera
    }

    fn discover(&self) -> Result<Vec<DeviceInfo>, String> {
        Ok(camera::enumerate(&self.settings)?
            .into_iter()
            .map(|device| {
                camera_info(
                    device,
                    crate::station_platform::camera_backend(std::env::consts::OS),
                )
            })
            .collect())
    }

    fn status(&self) -> SourceStatus {
        link_status(&self.settings.link.snapshot(), "Camera")
    }

    /// The controls of the selected camera. Reading them re-applies the
    /// stored values first, as `GET …/controls` does (docs/21 Q-CAP-6).
    fn controls(&self) -> Result<Vec<ControlDescriptor>, String> {
        let Some(id) = self.settings.snapshot().selected_device_id else {
            return Ok(Vec::new());
        };
        Ok(camera::controls(&id, &self.settings)?
            .into_iter()
            .map(|control| camera_control(&id, control))
            .collect())
    }

    fn streams(&self) -> Vec<StreamDescriptor> {
        let device_id = self.settings.snapshot().selected_device_id;
        let mode = device_id
            .as_deref()
            .and_then(|id| self.settings.mode_for(id));
        let fps = mode.as_ref().map(camera::bandwidth::mode_fps);
        vec![aim_stream(device_id, fps)]
    }
}

/// The native microphone.
pub struct AudioSource {
    pub audio: Arc<AudioService>,
}

/// The audio settings that a client can change as controls (docs/17 §4.1).
/// Ranges, defaults and names come from the settings schema (A3).
const AUDIO_CONTROLS: [(&str, &str); 2] = [
    ("audio.abs_threshold_db", "dBFS"),
    ("audio.refractory_ms", "ms"),
];

fn audio_controls(audio: &AudioService, device_id: &str) -> Vec<ControlDescriptor> {
    let current = serde_json::to_value(&*audio.settings()).unwrap_or(Value::Null);
    let defaults = serde_json::to_value(Settings::default()).unwrap_or(Value::Null);
    let pointer = |key: &str| format!("/{}", key.replace('.', "/"));
    AUDIO_CONTROLS
        .iter()
        .map(|&(key, unit)| {
            let schema = Settings::leaf_schema(key).unwrap_or(Value::Null);
            let number = |field: &str| schema.get(field).and_then(Value::as_number).cloned();
            let integer = schema["type"] == "integer";
            ControlDescriptor {
                device_id: device_id.to_owned(),
                key: key.to_owned(),
                name: schema["description"]
                    .as_str()
                    .unwrap_or(key)
                    .trim_end_matches('.')
                    .to_owned(),
                kind: if integer { "int" } else { "float" }.to_owned(),
                unit: Some(unit),
                minimum: number("minimum"),
                maximum: number("maximum"),
                step: integer.then(|| 1.into()),
                default: defaults.pointer(&pointer(key)).cloned().unwrap_or_default(),
                current: current.pointer(&pointer(key)).cloned().unwrap_or_default(),
                read_only: false,
                disabled_reason: None,
                menu: None,
            }
        })
        .collect()
}

fn envelope_stream(device_id: Option<String>) -> StreamDescriptor {
    StreamDescriptor {
        device_id,
        kind: StreamKind::AudioEnv.descriptor(),
        rate_hz: StreamKind::AudioEnv.nominal_rate_hz(),
    }
}

impl AudioSource {
    /// The selected input; `auto` when the settings select none.
    fn device_id(&self) -> String {
        self.audio
            .settings()
            .audio
            .device_id
            .clone()
            .unwrap_or_else(|| "auto".to_owned())
    }
}

impl SourceAdapter for AudioSource {
    fn kind(&self) -> SourceKind {
        SourceKind::Audio
    }

    fn discover(&self) -> Result<Vec<DeviceInfo>, String> {
        let devices = self.audio.devices()?;
        Ok(devices
            .as_array()
            .into_iter()
            .flatten()
            .map(|device| DeviceInfo {
                id: device["id"].as_str().unwrap_or_default().to_owned(),
                name: device["name"].as_str().unwrap_or_default().to_owned(),
                transport: "audio",
                available: true,
                capabilities: vec![StreamKind::AudioEnv.id()],
            })
            .collect())
    }

    fn status(&self) -> SourceStatus {
        link_status(&self.audio.link.snapshot(), "Microphone")
    }

    fn controls(&self) -> Result<Vec<ControlDescriptor>, String> {
        Ok(audio_controls(&self.audio, &self.device_id()))
    }

    fn streams(&self) -> Vec<StreamDescriptor> {
        vec![envelope_stream(Some(self.device_id()))]
    }
}

/// The simulated camera and microphone of `--simulate` (FR-CAP-011).
pub struct SimulatorSource {
    pub simulator: Arc<SimDevices>,
    pub camera: Arc<CameraSettingsStore>,
    pub audio: Arc<AudioService>,
}

impl SourceAdapter for SimulatorSource {
    fn kind(&self) -> SourceKind {
        SourceKind::Simulator
    }

    fn discover(&self) -> Result<Vec<DeviceInfo>, String> {
        Ok(vec![
            camera_info(self.simulator.camera_device(), "simulator"),
            DeviceInfo {
                id: crate::sim::MICROPHONE_ID.to_owned(),
                name: crate::sim::MICROPHONE_NAME.to_owned(),
                transport: "simulator",
                available: self.simulator.microphone_connected(),
                capabilities: vec![StreamKind::AudioEnv.id()],
            },
        ])
    }

    fn status(&self) -> SourceStatus {
        let camera = self.simulator.camera_device();
        let microphone = self.simulator.microphone_connected();
        let mut errors: Vec<String> = camera.diagnostic.into_iter().collect();
        if !microphone {
            errors.push("Simulated microphone disconnect (scenario fault)".to_owned());
        }
        SourceStatus {
            connected: camera.available && microphone,
            errors,
            ..SourceStatus::default()
        }
    }

    fn controls(&self) -> Result<Vec<ControlDescriptor>, String> {
        let id = crate::sim::CAMERA_ID;
        let mut controls: Vec<ControlDescriptor> = camera::controls(id, &self.camera)?
            .into_iter()
            .map(|control| camera_control(id, control))
            .collect();
        controls.extend(audio_controls(&self.audio, crate::sim::MICROPHONE_ID));
        Ok(controls)
    }

    fn streams(&self) -> Vec<StreamDescriptor> {
        let fps = camera::bandwidth::mode_fps(&self.simulator.mode());
        vec![
            aim_stream(Some(crate::sim::CAMERA_ID.to_owned()), Some(fps)),
            envelope_stream(Some(crate::sim::MICROPHONE_ID.to_owned())),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oosst_core::simulator::scenario::Scenario;

    const SCENARIO: &str = include_str!("../../../testdata/scenarios/basic_ap10.json");

    fn simulator() -> Arc<SimDevices> {
        let scenario = Scenario::from_json(SCENARIO).expect("scenario");
        SimDevices::new(scenario, "basic_ap10.json".into()).expect("devices")
    }

    fn simulator_adapter() -> SimulatorSource {
        let simulator = simulator();
        SimulatorSource {
            camera: Arc::new(CameraSettingsStore::simulated(Arc::clone(&simulator))),
            audio: Arc::new(AudioService::with_simulator(Arc::clone(&simulator))),
            simulator,
        }
    }

    fn stream_ids(listing: &SourceListing) -> Vec<&'static str> {
        listing
            .streams
            .iter()
            .map(|stream| stream.kind.id)
            .collect()
    }

    /// FR-EXT-006: the capture and the device watcher both find that the
    /// camera is absent. The card gets one message.
    #[test]
    fn fr_ext_006_an_absent_device_gives_one_message() {
        let link = crate::device_link::DeviceLink::default();
        link.set_present(Some("cam"), false);
        let absent = ["Camera cam is not connected"];
        assert_eq!(link_status(&link.snapshot(), "Camera").errors, absent);
        link.lost("cam", absent[0], None);
        assert_eq!(link_status(&link.snapshot(), "Camera").errors, absent);
        // Another reason does not tell that the device is absent.
        link.lost("cam", "Camera stopped", None);
        assert_eq!(
            link_status(&link.snapshot(), "Camera").errors,
            ["Camera stopped", absent[0]]
        );
    }

    /// FR-EXT-006: the camera adapter names an absent camera with the words
    /// that [`link_status`] knows.
    #[cfg(target_os = "linux")]
    #[test]
    fn fr_ext_006_the_reason_of_the_camera_adapter_is_not_repeated() {
        let store = CameraSettingsStore::with_audio_test_history(std::time::Instant::now());
        let reason = camera::modes("usb-ffff_ffff-none-index0", &store).expect_err("absent");
        let link = crate::device_link::DeviceLink::default();
        link.lost("usb-ffff_ffff-none-index0", &reason, None);
        link.set_present(Some("usb-ffff_ffff-none-index0"), false);
        assert_eq!(link_status(&link.snapshot(), "Camera").errors, [reason]);
    }

    /// FR-EXT-002, docs/18 §2: the simulator adapter answers discover,
    /// status, controls and stream descriptors.
    #[test]
    fn fr_ext_002_simulator_adapter_answers_through_the_interface() {
        let adapter = simulator_adapter();
        let listing = SourceListing::of(&adapter);
        assert_eq!(listing.kind, SourceKind::Simulator);
        let ids: Vec<&str> = listing.devices.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, [crate::sim::CAMERA_ID, crate::sim::MICROPHONE_ID]);
        assert!(listing.devices.iter().all(|d| d.transport == "simulator"));
        assert!(listing.status.connected, "{:?}", listing.status.errors);
        assert!(listing.status.errors.is_empty());
        assert_eq!(listing.controls_error, None);
        let brightness = crate::sim::controls::BRIGHTNESS.to_string();
        let camera_control = listing
            .controls
            .iter()
            .find(|control| control.key == brightness)
            .expect("brightness");
        assert_eq!(camera_control.device_id, crate::sim::CAMERA_ID);
        let threshold = listing
            .controls
            .iter()
            .find(|control| control.key == "audio.abs_threshold_db")
            .expect("threshold");
        assert_eq!(threshold.device_id, crate::sim::MICROPHONE_ID);
        assert_eq!(threshold.unit, Some("dBFS"));
        assert_eq!(
            threshold.minimum.as_ref().and_then(Number::as_f64),
            Some(-80.0)
        );
        assert_eq!(
            threshold.maximum.as_ref().and_then(Number::as_f64),
            Some(0.0)
        );
        let defaults = Settings::default();
        assert_eq!(
            threshold.default,
            serde_json::json!(defaults.audio.abs_threshold_db)
        );
        assert_eq!(stream_ids(&listing), ["aim.v1", "audio.env.v1"]);
        let fps = camera::bandwidth::mode_fps(&adapter.simulator.mode());
        assert_eq!(listing.streams[0].rate_hz, Some(fps));
        assert_eq!(listing.streams[1].rate_hz, Some(500.0));
    }

    /// FR-EXT-002: the camera, audio and simulator sources each answer
    /// discover, status, controls and stream descriptors through the same
    /// adapter interface. The station lists its inputs through it. The test
    /// does not depend on connected camera or audio hardware.
    #[test]
    fn fr_ext_002_one_source_adapter_interface() {
        let native_camera = Arc::new(CameraSettingsStore::with_audio_test_history(
            std::time::Instant::now(),
        ));
        let native_audio = Arc::new(AudioService::new());
        let adapters: Vec<Box<dyn SourceAdapter>> = vec![
            Box::new(CameraSource {
                settings: Arc::clone(&native_camera),
            }),
            Box::new(AudioSource {
                audio: Arc::clone(&native_audio),
            }),
            Box::new(simulator_adapter()),
        ];
        let listings: Vec<SourceListing> = adapters
            .iter()
            .map(|adapter| SourceListing::of(adapter.as_ref()))
            .collect();
        let kinds: Vec<SourceKind> = listings.iter().map(|listing| listing.kind).collect();
        assert_eq!(
            kinds,
            [SourceKind::Camera, SourceKind::Audio, SourceKind::Simulator]
        );
        assert_eq!(stream_ids(&listings[0]), ["aim.v1"]);
        assert_eq!(stream_ids(&listings[1]), ["audio.env.v1"]);
        assert_eq!(stream_ids(&listings[2]), ["aim.v1", "audio.env.v1"]);
        let audio_keys: Vec<&str> = listings[1]
            .controls
            .iter()
            .map(|control| control.key.as_str())
            .collect();
        assert_eq!(
            audio_keys,
            ["audio.abs_threshold_db", "audio.refractory_ms"]
        );
        for listing in &listings {
            // Each device that discover finds names the streams it gives.
            for device in &listing.devices {
                assert!(!device.capabilities.is_empty(), "{}", device.id);
            }
            let json = serde_json::to_value(listing).expect("listing");
            for field in ["kind", "devices", "status", "controls", "streams"] {
                assert!(json.get(field).is_some(), "{field}");
            }
        }

        // The station lists the native adapters, or only the simulator in
        // simulator mode.
        let station: Vec<SourceKind> = station_adapters(&native_camera, &native_audio)
            .iter()
            .map(|adapter| adapter.kind())
            .collect();
        assert_eq!(station, [SourceKind::Camera, SourceKind::Audio]);
        let simulated = simulator_adapter();
        let station: Vec<SourceKind> = station_adapters(&simulated.camera, &simulated.audio)
            .iter()
            .map(|adapter| adapter.kind())
            .collect();
        assert_eq!(station, [SourceKind::Simulator]);
    }
}
