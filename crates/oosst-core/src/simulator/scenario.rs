//! Scenario files for the simulator camera and microphone (FR-SIM-001,
//! FR-CAP-011, docs/19 §4.1).
//!
//! A scenario is a JSON document. It defines the camera geometry and image
//! format, the lighting, the shooter model, the shots, the audio levels and
//! a list of timed events and faults. Unknown fields are errors, so a typing
//! error in a scenario file never becomes a silent default (A10).
//!
//! Fields that docs/19 §4.1 does not show have defaults (docs/21 Q-SIM-1).

use super::script::Script;
use super::sensors::{Sensors, SimSensor};
use serde::{Deserialize, Serialize};

/// Schema id of the ground-truth export (A12).
pub const TRUTH_SCHEMA: &str = "oosst.sim.truth.v1";

/// The most frames in `camera.frame_loop`. The loop keeps each frame in
/// memory: 1000 YUYV frames of 640×480 use about 600 MB.
pub const MAX_FRAME_LOOP: u32 = 1000;

/// Pixel formats of the simulated camera (FR-CAP-004 formats).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PixelFormat {
    #[serde(rename = "MJPEG")]
    Mjpeg,
    #[serde(rename = "GREY")]
    Grey,
    #[serde(rename = "Y16")]
    Y16,
    #[serde(rename = "YUYV")]
    Yuyv,
    #[serde(rename = "UYVY")]
    Uyvy,
    #[serde(rename = "NV12")]
    Nv12,
    #[serde(rename = "I420")]
    I420,
}

impl PixelFormat {
    /// The V4L2 FourCC that the station uses for this format.
    pub fn fourcc(self) -> &'static str {
        match self {
            PixelFormat::Mjpeg => "MJPG",
            PixelFormat::Grey => "GREY",
            PixelFormat::Y16 => "Y16 ",
            PixelFormat::Yuyv => "YUYV",
            PixelFormat::Uyvy => "UYVY",
            PixelFormat::Nv12 => "NV12",
            PixelFormat::I420 => "YU12",
        }
    }

    /// Bytes per row of the first plane.
    pub fn stride(self, width: u32) -> u32 {
        match self {
            PixelFormat::Y16 | PixelFormat::Yuyv | PixelFormat::Uyvy => width * 2,
            _ => width,
        }
    }

    /// Packs a luma plane into the raw bytes of this format. MJPEG is not
    /// packed here: the station encodes it (the core has no JPEG encoder).
    /// Chroma is neutral (128).
    pub fn pack(self, luma: &[u8], width: u32, height: u32) -> Vec<u8> {
        let pixels = (width as usize) * (height as usize);
        match self {
            PixelFormat::Mjpeg | PixelFormat::Grey => luma.to_vec(),
            PixelFormat::Y16 => luma
                .iter()
                .flat_map(|&y| (u16::from(y) << 2).to_le_bytes())
                .collect(),
            PixelFormat::Yuyv => luma.iter().flat_map(|&y| [y, 128]).collect(),
            PixelFormat::Uyvy => luma.iter().flat_map(|&y| [128, y]).collect(),
            PixelFormat::Nv12 | PixelFormat::I420 => {
                let mut bytes = luma.to_vec();
                bytes.resize(pixels + pixels / 2, 128);
                bytes
            }
        }
    }
}

/// Mounting orientation of the simulated camera (docs/10 §3). The values
/// are the `orientation.*` setting that makes the raw frames upright, so
/// the renderer draws the upright frame and maps it to the raw frame with
/// the inverse transform (docs/21 Q-SIM-2).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Orientation {
    /// Clockwise rotation: 0, 90, 180 or 270.
    pub rotate: u16,
    pub mirror_h: bool,
    pub mirror_v: bool,
}

impl Orientation {
    /// The core transform of this orientation (FR-CAL-002).
    pub fn transform(&self) -> Result<crate::geometry::Orientation, String> {
        Ok(crate::geometry::Orientation {
            rotate: crate::geometry::Rotation::from_degrees(self.rotate).map_err(|_| {
                format!(
                    "orientation.rotate = {} must be 0, 90, 180 or 270",
                    self.rotate
                )
            })?,
            mirror_h: self.mirror_h,
            mirror_v: self.mirror_v,
        })
    }
}

/// Grey levels of the rendered target (docs/19 §4.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lighting {
    pub paper: f64,
    pub black: f64,
    /// Grey levels added from the left edge (−g/2) to the right edge (+g/2).
    pub gradient: f64,
    pub noise_sigma: f64,
    /// Optical blur, pixels (extension, default 1).
    pub blur_sigma: f64,
    /// Light modulation frequency, Hz (extension, default 0: steady light).
    pub flicker_hz: f64,
    /// Light modulation amplitude, fraction of the brightness (extension).
    pub flicker_amplitude: f64,
}

impl Default for Lighting {
    fn default() -> Self {
        Self {
            paper: 200.0,
            black: 25.0,
            gradient: 20.0,
            noise_sigma: 3.0,
            blur_sigma: 1.0,
            flicker_hz: 0.0,
            flicker_amplitude: 0.0,
        }
    }
}

/// Camera transport faults and image details (extension).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CameraModel {
    /// Probability that one frame is lost in the driver (a sequence gap).
    pub drop_probability: f64,
    /// Standard deviation of the frame timestamp error, µs.
    pub jitter_us: f64,
    /// Draw white ring lines inside the black area.
    pub ring_lines: bool,
    /// Width of a ring line, nominal mm.
    pub ring_line_mm: f64,
    /// Draw the ring numbers when the target has `labels.numbers`.
    pub ring_numbers: bool,
    /// Camera roll φ, degrees, counter-clockwise positive (docs/10 §4.5).
    pub roll_deg: f64,
    /// USB link speed of the simulated camera, Mbit/s (480 = USB 2.0).
    /// 0: not on USB, no bandwidth limit. With a speed, a mode that needs
    /// more than the USB budget does not start (FR-CAP-002).
    pub usb_speed_mbps: u32,
    /// Frames in the frame loop of a load test (`soak-frame-loop`). 0: no
    /// loop. With n frames, the camera renders the n frames from the hold
    /// start of the first shot once and then delivers them again in a loop,
    /// so the host CPU renders no more frames. The ground truth does not
    /// describe these frames.
    pub frame_loop: u32,
    /// Time of each answer of the device, ms: the list, the modes, a read or
    /// a write of the controls, and a test frame. A real camera can need some
    /// seconds (`camera-calls-off-async`). The frames are not delayed.
    pub answer_ms: u32,
    /// The station starts with the exact calibration of the scenario
    /// geometry for the simulated camera (docs/10 §4). `false`: the camera
    /// has no calibration, as on a new station (FR-CAL-007).
    pub calibrated: bool,
    /// Wrong images of the target for the spike filter (docs/08 §6.2).
    pub spikes: Vec<ImageSpike>,
}

/// One frame in which the target is at another place. The ground truth
/// keeps the true aim.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageSpike {
    /// Scenario time. The frame nearest to it is wrong.
    pub t_s: f64,
    /// The error of the aim in this frame, nominal mm.
    pub dx_mm: f64,
    pub dy_mm: f64,
}

impl Default for CameraModel {
    fn default() -> Self {
        Self {
            drop_probability: 0.0,
            jitter_us: 0.0,
            ring_lines: true,
            ring_line_mm: 0.2,
            ring_numbers: true,
            roll_deg: 0.0,
            usb_speed_mbps: 0,
            frame_loop: 0,
            answer_ms: 0,
            calibrated: true,
            spikes: Vec::new(),
        }
    }
}

/// Shooter model (docs/19 §4.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shooter {
    /// Informative label.
    pub skill: String,
    /// Stationary standard deviation of the hold drift per axis, mm.
    pub hold_sigma_mm: f64,
    pub tremor_hz: f64,
    pub tremor_mm: f64,
    pub pulse_mm: f64,
    pub breath_mm: f64,
    pub flinch_mm: f64,
    /// Hold time from the end of the approach to the shot, s.
    pub aim_time_s: [f64; 2],
    /// Off-target (reload) time, s (extension; docs/19 §4.2 "3–8 s").
    pub off_target_s: [f64; 2],
    /// Approach time, s (extension; docs/19 §4.2 "1–2 s").
    pub approach_s: [f64; 2],
    /// Follow-through after the shot, s (extension; docs/19 §4.2 "1.5 s").
    pub follow_through_s: f64,
    /// Mean point of impact, mm (extension).
    pub mpi_mm: [f64; 2],
    /// Mean rate of step-like hold corrections, 1/s (extension).
    pub corrections_per_s: f64,
}

impl Default for Shooter {
    fn default() -> Self {
        Self {
            skill: "national".to_owned(),
            hold_sigma_mm: 4.0,
            tremor_hz: 9.5,
            tremor_mm: 0.15,
            pulse_mm: 0.3,
            breath_mm: 3.0,
            flinch_mm: 0.8,
            aim_time_s: [4.0, 9.0],
            off_target_s: [3.0, 8.0],
            approach_s: [1.0, 2.0],
            follow_through_s: 1.5,
            mpi_mm: [0.0, 0.0],
            corrections_per_s: 0.3,
        }
    }
}

/// Fire mode of the simulated shots (docs/16 `session.fire_mode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SimFireMode {
    #[default]
    Dry,
    Air,
    Cartridge,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shots {
    pub count: u32,
    pub fire_mode: SimFireMode,
    /// Muzzle flip after the shot (docs/19 §4.2 step 5).
    pub recoil: bool,
    /// Draws a hole in the target for each shot (FR-CAL-013).
    pub holes: bool,
    /// Hole − true aim at the shot, nominal mm: the zero error that hole
    /// detection must find.
    pub hole_offset_mm: [f64; 2],
}

impl Default for Shots {
    fn default() -> Self {
        Self {
            count: 10,
            fire_mode: SimFireMode::Dry,
            recoil: false,
            holes: false,
            hole_offset_mm: [0.0, 0.0],
        }
    }
}

/// Simulated microphone (docs/19 §4.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AudioModel {
    pub rate: u32,
    /// Peak level of the own shot sound, dBFS.
    pub click_db: f64,
    /// RMS level of the pink-noise bed, dBFS.
    pub noise_db: f64,
    /// True A/V offset: `t_shot = t_onset + av_offset` (docs/09 §6.1).
    pub av_offset_ms: f64,
    /// Sample-clock error against the host clock, ppm (extension).
    pub drift_ppm: f64,
}

impl Default for AudioModel {
    fn default() -> Self {
        Self {
            rate: 48_000,
            click_db: -12.0,
            noise_db: -60.0,
            av_offset_ms: 0.0,
            drift_ppm: 0.0,
        }
    }
}

/// A timed event or fault (docs/19 §4.1 `events`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    /// A shot on the next lane: attenuated and darker (docs/09 §11).
    NeighbourShot { t_s: f64, db: f64 },
    /// Handling noise: a thump plus rustle, peak `db` dBFS.
    HandlingNoise {
        t_s: f64,
        #[serde(default = "default_handling_db")]
        db: f64,
    },
    /// The camera stops delivering frames and cannot be opened.
    CameraDisconnect { t_s: f64, duration_s: f64 },
    /// The microphone delivers no samples (the samples are lost).
    AudioDropout { t_s: f64, duration_s: f64 },
    /// The microphone is disconnected: the open input stops with an error
    /// and the input cannot be opened until the fault window ends.
    MicrophoneDisconnect { t_s: f64, duration_s: f64 },
    /// The host timestamps of the audio periods jump by `jump_ms`.
    ClockJump { t_s: f64, jump_ms: f64 },
    /// The connection to a simulated sensor is lost until the window ends.
    /// Without `sensor`, all sensors (FR-SEN-008).
    SensorDisconnect {
        t_s: f64,
        duration_s: f64,
        #[serde(default)]
        sensor: Option<SimSensor>,
    },
    /// The samples of a simulated sensor are lost and the connection stays.
    SensorDrop {
        t_s: f64,
        duration_s: f64,
        #[serde(default)]
        sensor: Option<SimSensor>,
    },
    /// The device clock of a simulated sensor jumps by `jump_ms`.
    SensorClockJump {
        t_s: f64,
        jump_ms: f64,
        #[serde(default)]
        sensor: Option<SimSensor>,
    },
}

fn default_handling_db() -> f64 {
    -20.0
}

impl Event {
    pub fn t_s(&self) -> f64 {
        match self {
            Event::NeighbourShot { t_s, .. }
            | Event::HandlingNoise { t_s, .. }
            | Event::CameraDisconnect { t_s, .. }
            | Event::AudioDropout { t_s, .. }
            | Event::MicrophoneDisconnect { t_s, .. }
            | Event::ClockJump { t_s, .. }
            | Event::SensorDisconnect { t_s, .. }
            | Event::SensorDrop { t_s, .. }
            | Event::SensorClockJump { t_s, .. } => *t_s,
        }
    }

    /// Start time, µs of scenario time.
    pub fn t_us(&self) -> i64 {
        seconds_to_us(self.t_s())
    }

    /// `[start, end)` of a fault window, µs, for faults with a duration.
    pub fn window_us(&self) -> Option<(i64, i64)> {
        match self {
            Event::CameraDisconnect { t_s, duration_s }
            | Event::AudioDropout { t_s, duration_s }
            | Event::MicrophoneDisconnect { t_s, duration_s }
            | Event::SensorDisconnect {
                t_s, duration_s, ..
            }
            | Event::SensorDrop {
                t_s, duration_s, ..
            } => Some((seconds_to_us(*t_s), seconds_to_us(*t_s + *duration_s))),
            _ => None,
        }
    }

    fn validate(&self) -> Result<(), String> {
        let t_s = self.t_s();
        if !t_s.is_finite() || t_s < 0.0 {
            return Err(format!(
                "event time {t_s} s must be finite and not negative"
            ));
        }
        match self {
            Event::NeighbourShot { db, .. } | Event::HandlingNoise { db, .. } => {
                check_range("event db", *db, -120.0, 0.0)
            }
            Event::CameraDisconnect { duration_s, .. }
            | Event::AudioDropout { duration_s, .. }
            | Event::MicrophoneDisconnect { duration_s, .. }
            | Event::SensorDisconnect { duration_s, .. }
            | Event::SensorDrop { duration_s, .. } => {
                check_range("event duration_s", *duration_s, 0.001, 3600.0)
            }
            Event::ClockJump { jump_ms, .. } | Event::SensorClockJump { jump_ms, .. } => {
                check_range("event jump_ms", *jump_ms, -10_000.0, 10_000.0)
            }
        }
    }
}

/// Scenario time in µs from seconds.
pub fn seconds_to_us(seconds: f64) -> i64 {
    libm::round(seconds * 1_000_000.0) as i64
}

/// One scenario file (docs/19 §4.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    /// Informative name (extension).
    #[serde(default)]
    pub name: String,
    pub seed: u64,
    pub duration_s: f64,
    pub fps: f64,
    pub format: PixelFormat,
    pub resolution: [u32; 2],
    pub target_id: String,
    pub px_per_mm: f64,
    #[serde(default)]
    pub orientation: Orientation,
    #[serde(default)]
    pub lighting: Lighting,
    #[serde(default = "default_exposure_us")]
    pub exposure_us: u32,
    #[serde(default = "default_mjpeg_quality")]
    pub mjpeg_quality: u8,
    #[serde(default)]
    pub camera: CameraModel,
    #[serde(default)]
    pub shooter: Shooter,
    #[serde(default)]
    pub shots: Shots,
    #[serde(default)]
    pub audio: AudioModel,
    #[serde(default)]
    pub events: Vec<Event>,
    /// Scripted aim path and shots in place of the shooter model.
    #[serde(default)]
    pub script: Option<Script>,
    /// Simulated sensors (FR-SEN-008). Default: no sensor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensors: Option<Sensors>,
}

fn default_exposure_us() -> u32 {
    1500
}

fn default_mjpeg_quality() -> u8 {
    80
}

pub(super) fn check_range(name: &str, value: f64, min: f64, max: f64) -> Result<(), String> {
    if value.is_finite() && value >= min && value <= max {
        Ok(())
    } else {
        Err(format!("{name} = {value} is outside [{min}, {max}]"))
    }
}

fn check_span(name: &str, span: [f64; 2], min: f64, max: f64) -> Result<(), String> {
    check_range(name, span[0], min, max)?;
    check_range(name, span[1], min, max)?;
    if span[0] > span[1] {
        return Err(format!("{name} = {span:?} must be [low, high]"));
    }
    Ok(())
}

impl Scenario {
    /// Parses and validates a scenario document.
    pub fn from_json(json: &str) -> Result<Self, String> {
        let scenario: Scenario =
            serde_json::from_str(json).map_err(|error| format!("invalid scenario: {error}"))?;
        scenario.validate()?;
        Ok(scenario)
    }

    /// Checks every value range. Returns the first problem.
    pub fn validate(&self) -> Result<(), String> {
        check_range("duration_s", self.duration_s, 0.1, 86_400.0)?;
        check_range("fps", self.fps, 1.0, 1000.0)?;
        let [width, height] = self.resolution;
        if !(16..=4096).contains(&width) || !(16..=4096).contains(&height) {
            return Err(format!("resolution {width}x{height} is outside 16-4096 px"));
        }
        if matches!(
            self.format,
            PixelFormat::Nv12 | PixelFormat::I420 | PixelFormat::Yuyv | PixelFormat::Uyvy
        ) && (width % 2 != 0 || height % 2 != 0)
        {
            return Err("chroma-subsampled formats need an even resolution".to_owned());
        }
        if self.target_id.is_empty() {
            return Err("target_id is empty".to_owned());
        }
        check_range("px_per_mm", self.px_per_mm, 0.05, 100.0)?;
        self.orientation.transform()?;
        let light = &self.lighting;
        check_range("lighting.paper", light.paper, 0.0, 255.0)?;
        check_range("lighting.black", light.black, 0.0, 255.0)?;
        check_range("lighting.gradient", light.gradient, -255.0, 255.0)?;
        check_range("lighting.noise_sigma", light.noise_sigma, 0.0, 64.0)?;
        check_range("lighting.blur_sigma", light.blur_sigma, 0.0, 8.0)?;
        let period_us = 1_000_000.0 / self.fps;
        check_range("exposure_us", f64::from(self.exposure_us), 1.0, period_us)?;
        check_range("mjpeg_quality", f64::from(self.mjpeg_quality), 1.0, 100.0)?;
        check_range(
            "camera.drop_probability",
            self.camera.drop_probability,
            0.0,
            0.9,
        )?;
        check_range(
            "camera.jitter_us",
            self.camera.jitter_us,
            0.0,
            period_us / 4.0,
        )?;
        check_range("camera.ring_line_mm", self.camera.ring_line_mm, 0.0, 5.0)?;
        check_range("camera.roll_deg", self.camera.roll_deg, -45.0, 45.0)?;
        for spike in &self.camera.spikes {
            check_range("camera.spikes.t_s", spike.t_s, 0.0, self.duration_s)?;
            check_range("camera.spikes.dx_mm", spike.dx_mm, -500.0, 500.0)?;
            check_range("camera.spikes.dy_mm", spike.dy_mm, -500.0, 500.0)?;
        }
        check_range(
            "camera.usb_speed_mbps",
            f64::from(self.camera.usb_speed_mbps),
            0.0,
            20_000.0,
        )?;
        check_range(
            "camera.frame_loop",
            f64::from(self.camera.frame_loop),
            0.0,
            f64::from(MAX_FRAME_LOOP),
        )?;
        check_range(
            "camera.answer_ms",
            f64::from(self.camera.answer_ms),
            0.0,
            60_000.0,
        )?;
        let shooter = &self.shooter;
        check_range("shooter.hold_sigma_mm", shooter.hold_sigma_mm, 0.0, 200.0)?;
        check_range("shooter.tremor_hz", shooter.tremor_hz, 1.0, 30.0)?;
        check_range("shooter.tremor_mm", shooter.tremor_mm, 0.0, 20.0)?;
        check_range("shooter.pulse_mm", shooter.pulse_mm, 0.0, 20.0)?;
        check_range("shooter.breath_mm", shooter.breath_mm, 0.0, 50.0)?;
        check_range("shooter.flinch_mm", shooter.flinch_mm, 0.0, 50.0)?;
        check_span("shooter.aim_time_s", shooter.aim_time_s, 0.5, 60.0)?;
        check_span("shooter.off_target_s", shooter.off_target_s, 1.0, 600.0)?;
        check_span("shooter.approach_s", shooter.approach_s, 0.2, 10.0)?;
        check_range(
            "shooter.follow_through_s",
            shooter.follow_through_s,
            0.2,
            10.0,
        )?;
        check_range("shooter.mpi_mm[0]", shooter.mpi_mm[0], -500.0, 500.0)?;
        check_range("shooter.mpi_mm[1]", shooter.mpi_mm[1], -500.0, 500.0)?;
        check_range(
            "shooter.corrections_per_s",
            shooter.corrections_per_s,
            0.0,
            5.0,
        )?;
        check_range("shots.count", f64::from(self.shots.count), 0.0, 10_000.0)?;
        for offset in self.shots.hole_offset_mm {
            check_range("shots.hole_offset_mm", offset, -100.0, 100.0)?;
        }
        check_range("audio.rate", f64::from(self.audio.rate), 8000.0, 192_000.0)?;
        check_range("audio.click_db", self.audio.click_db, -90.0, 0.0)?;
        check_range("audio.noise_db", self.audio.noise_db, -140.0, -10.0)?;
        check_range("audio.av_offset_ms", self.audio.av_offset_ms, -100.0, 100.0)?;
        check_range("audio.drift_ppm", self.audio.drift_ppm, -1000.0, 1000.0)?;
        if let Some(script) = &self.script {
            script.validate(self.duration_s)?;
            if script.shots.len() != self.shots.count as usize {
                return Err(format!(
                    "shots.count = {} must equal the {} script shots",
                    self.shots.count,
                    script.shots.len()
                ));
            }
        }
        if let Some(sensors) = &self.sensors {
            sensors.validate()?;
        }
        self.events.iter().try_for_each(Event::validate)
    }

    /// Nominal frame period, µs.
    pub fn frame_period_us(&self) -> f64 {
        1_000_000.0 / self.fps
    }

    /// The scenario duration, µs.
    pub fn duration_us(&self) -> i64 {
        seconds_to_us(self.duration_s)
    }

    /// The frame-rate fraction of the camera mode, as V4L2 reports it
    /// (`numerator / denominator` seconds per frame).
    pub fn frame_interval(&self) -> (u32, u32) {
        let fps = libm::round(self.fps * 1000.0);
        if libm::fabs(fps - libm::round(self.fps) * 1000.0) < 0.5 {
            (1, libm::round(self.fps) as u32)
        } else {
            (1000, fps as u32)
        }
    }
}

/// Which device a fault window affects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultDevice {
    /// `camera_disconnect`.
    Camera,
    /// `audio_dropout`: samples are lost, the input stays open.
    Microphone,
    /// `microphone_disconnect`: the input is lost.
    MicrophoneLink,
    /// `sensor_disconnect`: the connection to this sensor is lost.
    SensorLink(SimSensor),
    /// `sensor_drop`: the samples of this sensor are lost.
    SensorSamples(SimSensor),
}

/// True when scenario time `t_us` is inside a fault window of `device`.
pub fn in_fault(events: &[Event], t_us: i64, device: FaultDevice) -> bool {
    events.iter().any(|event| {
        let matches = match event {
            Event::CameraDisconnect { .. } => device == FaultDevice::Camera,
            Event::AudioDropout { .. } => device == FaultDevice::Microphone,
            Event::MicrophoneDisconnect { .. } => device == FaultDevice::MicrophoneLink,
            Event::SensorDisconnect { sensor, .. } => {
                matches!(device, FaultDevice::SensorLink(one) if sensor.is_none_or(|s| s == one))
            }
            Event::SensorDrop { sensor, .. } => {
                matches!(device, FaultDevice::SensorSamples(one) if sensor.is_none_or(|s| s == one))
            }
            _ => false,
        };
        matches
            && event
                .window_us()
                .is_some_and(|(start, end)| t_us >= start && t_us < end)
    })
}

/// Sum of the audio clock jumps at or before `t_us`, µs.
pub fn clock_jump_us(events: &[Event], t_us: i64) -> i64 {
    events
        .iter()
        .filter_map(|event| match event {
            Event::ClockJump { jump_ms, .. } if event.t_us() <= t_us => {
                Some(libm::round(jump_ms * 1000.0) as i64)
            }
            _ => None,
        })
        .sum()
}
