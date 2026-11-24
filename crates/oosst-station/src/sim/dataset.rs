//! Dataset playback (FR-DATA-009, docs/19 §3.2): `replay` plays a recorded
//! dataset through the simulated devices, so the frames and the audio go
//! through the same camera pipeline and audio service as live data (A2).
//!
//! The playback waits until it is armed (after the replay session starts).
//! The first device that asks after that fixes the base: the scenario time
//! of the first frame, a short lead after the arm. Frame `i` is due at
//! `base + t_i − t_0`, and audio sample `k` at
//! `base + audio_start − t_0 + k / rate`.

use oosst_core::dataset::{FrameFormat, FrameRecord, Manifest};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// Lead between the arm and the first frame, µs.
const LEAD_US: i64 = 300_000;

pub struct Playback {
    pub manifest: Manifest,
    pub frames: Vec<FrameRecord>,
    pub audio: Vec<f32>,
    pub rate: u32,
    /// Time of the first frame in the recording, µs.
    pub t0_us: i64,
    armed: AtomicBool,
    base_us: OnceLock<i64>,
}

impl Playback {
    /// Reads `manifest.json`, `frames.raw.zst` and the audio of a folder.
    pub fn load(folder: &Path) -> Result<Self, String> {
        let manifest: Manifest = serde_json::from_str(
            &std::fs::read_to_string(folder.join("manifest.json"))
                .map_err(|error| format!("{}: {error}", folder.join("manifest.json").display()))?,
        )
        .map_err(|error| format!("manifest.json: {error}"))?;
        if manifest.schema != oosst_core::dataset::MANIFEST_SCHEMA {
            return Err(format!(
                "manifest.json: unknown schema `{}`",
                manifest.schema
            ));
        }
        let frames = crate::dataset_io::read_frames(&folder.join("frames.raw.zst"))?;
        let first = frames.first().ok_or("the dataset has no frames")?;
        let t0_us = first.t_us;
        let (audio, rate) = crate::dataset_io::read_flac(&folder.join(&manifest.audio_file))?;
        Ok(Self {
            manifest,
            frames,
            audio,
            rate,
            t0_us,
            armed: AtomicBool::new(false),
            base_us: OnceLock::new(),
        })
    }

    /// Starts the playback at the next device request.
    pub fn arm(&self) {
        self.armed.store(true, Ordering::Release);
    }

    /// The scenario time of the first frame, once armed.
    pub fn base(&self, now_us: i64) -> Option<i64> {
        if !self.armed.load(Ordering::Acquire) {
            return None;
        }
        Some(*self.base_us.get_or_init(|| now_us + LEAD_US))
    }

    /// The scenario time after the last frame, once armed.
    pub fn end_us(&self) -> Option<i64> {
        let base = *self.base_us.get()?;
        let last = self.frames.last().map_or(self.t0_us, |frame| frame.t_us);
        Some(base + last - self.t0_us)
    }

    /// The sample of the dataset audio at scenario time `t_us`, or silence.
    pub fn sample_at(&self, base: i64, t_us: f64) -> f32 {
        let start = (base + self.manifest.audio_start_us - self.t0_us) as f64;
        let k = (t_us - start) * f64::from(self.rate) / 1e6;
        if k < 0.0 {
            return 0.0;
        }
        self.audio.get(k as usize).copied().unwrap_or(0.0)
    }

    /// The scenario JSON of the simulated devices for this dataset: its
    /// frame size, format, rate, target and audio rate, with no scripted
    /// shots.
    pub fn scenario_json(&self) -> Result<String, String> {
        let first = &self.frames[0];
        let span_us = self.frames.last().map_or(0, |frame| frame.t_us) - self.t0_us;
        let fps = if self.frames.len() > 1 && span_us > 0 {
            (self.frames.len() - 1) as f64 * 1e6 / span_us as f64
        } else {
            30.0
        };
        let format = match first.format {
            FrameFormat::Grey8 => "GREY",
            FrameFormat::Y16 => "Y16",
            FrameFormat::Yuyv => "YUYV",
            FrameFormat::Uyvy => "UYVY",
            FrameFormat::Nv12 => "NV12",
            FrameFormat::I420 => "I420",
            FrameFormat::Mjpeg => "MJPEG",
        };
        let period_us = 1e6 / fps;
        let exposure = if first.exposure_us > 0 {
            f64::from(first.exposure_us).min(period_us)
        } else {
            period_us / 2.0
        };
        // A synthetic recording keeps its scenario (camera geometry, scale,
        // lighting); a real one gives the scale and the roll of its
        // calibration. The dataset sets the frames, the audio and no shots.
        let mut scenario = match &self.manifest.scenario {
            serde_json::Value::Object(_) => self.manifest.scenario.clone(),
            _ => {
                let params = &self.manifest.calibration;
                let mut camera = serde_json::json!({});
                if let Some(roll) = params["roll_deg"].as_f64() {
                    camera["roll_deg"] = serde_json::json!(roll);
                }
                serde_json::json!({
                    "px_per_mm": params["scale"]["s_locked"].as_f64().unwrap_or(2.0),
                    "camera": camera,
                })
            }
        };
        let object = scenario
            .as_object_mut()
            .ok_or("the dataset scenario is not an object")?;
        object.remove("events");
        object.remove("mjpeg_quality");
        for (key, value) in [
            (
                "name",
                serde_json::json!(format!("dataset playback ({} frames)", self.frames.len())),
            ),
            ("seed", serde_json::json!(0)),
            (
                "duration_s",
                serde_json::json!(self.manifest.duration_s + 30.0),
            ),
            ("fps", serde_json::json!((fps * 1000.0).round() / 1000.0)),
            ("format", serde_json::json!(format)),
            ("resolution", serde_json::json!([first.width, first.height])),
            ("target_id", serde_json::json!(self.manifest.target_id)),
            ("shots", serde_json::json!({"count": 0, "fire_mode": "dry"})),
            ("audio", serde_json::json!({"rate": self.rate})),
            (
                "script",
                serde_json::json!({"path": [{"t_s": 0, "x_mm": 0, "y_mm": 0}], "shots": []}),
            ),
        ] {
            object.insert(key.to_owned(), value);
        }
        // A synthetic recording keeps its exposure; else the recorded one,
        // or half a frame period.
        if first.exposure_us > 0 || !object.contains_key("exposure_us") {
            object.insert(
                "exposure_us".to_owned(),
                serde_json::json!(exposure.floor().max(1.0) as u32),
            );
        }
        Ok(scenario.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playback(start_us: i64) -> Playback {
        let frames = (0..3)
            .map(|seq| FrameRecord {
                t_us: 1_000_000 + seq * 10_000,
                seq: seq as u64,
                width: 16,
                height: 16,
                format: FrameFormat::Grey8,
                exposure_us: 1000,
                bytes: vec![0; 256],
            })
            .collect();
        Playback {
            manifest: Manifest {
                schema: oosst_core::dataset::MANIFEST_SCHEMA.to_owned(),
                station_version: String::new(),
                core_version: String::new(),
                created_utc: String::new(),
                duration_s: 1.0,
                camera: serde_json::Value::Null,
                audio: serde_json::Value::Null,
                target_id: "issf_10m_air_pistol".to_owned(),
                calibration: serde_json::Value::Null,
                audio_file: "audio.flac".to_owned(),
                audio_rate: 1000,
                audio_start_us: start_us,
                frames: 3,
                dropped_frames: 0,
                dropped_audio_periods: 0,
                complete: true,
                scenario: serde_json::Value::Null,
                notes: String::new(),
                licence: String::new(),
            },
            frames,
            audio: (0..100).map(|k| k as f32).collect(),
            rate: 1000,
            t0_us: 1_000_000,
            armed: AtomicBool::new(false),
            base_us: OnceLock::new(),
        }
    }

    #[test]
    fn fr_data_009_playback_waits_for_the_arm_and_keeps_its_base() {
        let playback = playback(990_000);
        assert_eq!(playback.base(5_000_000), None);
        assert_eq!(playback.end_us(), None);
        playback.arm();
        assert_eq!(playback.base(5_000_000), Some(5_300_000));
        assert_eq!(playback.base(9_000_000), Some(5_300_000));
        assert_eq!(playback.end_us(), Some(5_320_000));
        // The audio starts 10 ms before the first frame, at 1 kHz.
        assert_eq!(playback.sample_at(5_300_000, 5_290_000.0), 0.0);
        assert_eq!(playback.sample_at(5_300_000, 5_295_000.0), 5.0);
        assert_eq!(playback.sample_at(5_300_000, 5_289_000.0), 0.0);
        assert_eq!(playback.sample_at(5_300_000, 9_000_000.0), 0.0);
    }

    #[test]
    fn fr_data_009_playback_scenario_has_the_dataset_geometry() {
        let mut playback = playback(0);
        playback.rate = 48_000;
        let json = playback.scenario_json().expect("json");
        let scenario =
            oosst_core::simulator::scenario::Scenario::from_json(&json).expect("scenario");
        assert_eq!(scenario.resolution, [16, 16]);
        assert!((scenario.fps - 100.0).abs() < 1e-9);
        assert_eq!(scenario.shots.count, 0);
        assert_eq!(scenario.target_id, "issf_10m_air_pistol");
    }
}
