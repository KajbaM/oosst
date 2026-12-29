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
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::OnceLock;

/// Lead between the arm and the first frame, µs.
const LEAD_US: i64 = 300_000;
/// The pipeline maps a frame time through two clock readings, so the time
/// of the last frame can differ from [`Playback::end_us`] by a few µs.
const LAST_FRAME_SLACK_US: i64 = 1_000;
/// A frame of the dataset does not go more than this time ahead of the
/// decided audio, µs (FR-DATA-009). A shot decision needs the frames up to
/// the confirm window or the interpolation limit after the shot (at most
/// about 0.3 s), and it reads the frames before the shot from the frame
/// history (512 frames, 5.1 s at 100 fps). So 1 s is long enough for the
/// decision and short enough for the history.
const MAX_AHEAD_OF_AUDIO_US: i64 = 1_000_000;

pub struct Playback {
    pub manifest: Manifest,
    pub frames: Vec<FrameRecord>,
    pub audio: Vec<f32>,
    pub rate: u32,
    /// Time of the first frame in the recording, µs.
    pub t0_us: i64,
    armed: AtomicBool,
    /// The number of frames that the dataset camera delivered.
    delivered: AtomicUsize,
    /// The number of frames that the camera pipeline received.
    received: AtomicUsize,
    base_us: OnceLock<i64>,
    /// The scenario time up to which the dataset microphone gave audio, µs.
    audio_until_us: AtomicI64,
    /// The scenario time up to which each sound has its decision, µs.
    decided_until_us: AtomicI64,
    /// The test hook `OOSST_REPLAY_AUDIO_DELAY_US` (docs/19 §3.2), µs.
    audio_delay_us: AtomicU64,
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
            delivered: AtomicUsize::new(0),
            received: AtomicUsize::new(0),
            base_us: OnceLock::new(),
            audio_until_us: AtomicI64::new(i64::MIN),
            decided_until_us: AtomicI64::new(i64::MIN),
            audio_delay_us: AtomicU64::new(0),
        })
    }

    /// Starts the playback at the next device request.
    pub fn arm(&self) {
        self.armed.store(true, Ordering::Release);
    }

    /// The next frame of the dataset. A camera that opens again goes on
    /// after the last frame that it delivered.
    pub fn next_frame(&self) -> Option<&FrameRecord> {
        self.frames.get(self.delivered.load(Ordering::Acquire))
    }

    /// The dataset camera delivers the frame of [`Self::next_frame`].
    pub fn frame_delivered(&self) {
        self.delivered.fetch_add(1, Ordering::AcqRel);
    }

    /// The camera pipeline received a frame of the dataset.
    pub fn frame_received(&self) {
        self.received.fetch_add(1, Ordering::AcqRel);
    }

    /// The frames that the camera pipeline did not receive. The counters of
    /// the pipeline start again when the camera opens again, so this count
    /// does not use them (A10).
    pub fn missing_frames(&self) -> u64 {
        let received = self.received.load(Ordering::Acquire);
        self.frames.len().saturating_sub(received) as u64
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

    /// The part of the dataset after scenario time `until_us`, s. `None`
    /// means that nothing is done.
    pub fn left_s(&self, until_us: Option<i64>) -> f64 {
        let last = self.frames.last().map_or(self.t0_us, |frame| frame.t_us);
        let length = last - self.t0_us;
        let left = match (self.end_us(), until_us) {
            (Some(end), Some(until)) => end.saturating_sub(until).clamp(0, length),
            _ => length,
        };
        left as f64 / 1e6
    }

    /// The clock of the timeouts in a replay (FR-DATA-009, docs/19 §3.2),
    /// scenario µs. Until the vision thread has processed the last frame of
    /// the dataset, it is the time of the newest processed frame
    /// (`newest_frame_us`), or the base before the first frame, and never
    /// after `now_us`. Before the arm and after the last frame, it is
    /// `now_us`. So a slow pipeline does not force a timeout.
    pub fn clock_us(&self, newest_frame_us: Option<i64>, now_us: i64) -> i64 {
        let (Some(&base), Some(_)) = (self.base_us.get(), self.end_us()) else {
            return now_us;
        };
        match newest_frame_us {
            Some(_) if self.has_processed_last_frame(newest_frame_us) => now_us,
            Some(newest) => newest.min(now_us),
            None => base.min(now_us),
        }
    }

    /// True when the newest processed frame is the last frame of the
    /// dataset.
    pub fn has_processed_last_frame(&self, newest_frame_us: Option<i64>) -> bool {
        self.end_us()
            .zip(newest_frame_us)
            .is_some_and(|(end, newest)| newest >= end - LAST_FRAME_SLACK_US)
    }

    /// Sets the test hook: the dataset microphone waits once for this time
    /// after the arm, like an audio thread that starts late.
    pub fn set_audio_delay_us(&self, delay_us: u64) {
        self.audio_delay_us.store(delay_us, Ordering::Relaxed);
    }

    /// The delay of the test hook, once; then 0.
    pub fn take_audio_delay_us(&self) -> u64 {
        self.audio_delay_us.swap(0, Ordering::Relaxed)
    }

    /// The dataset microphone gave the audio up to scenario time `t_us`.
    pub fn note_audio_until(&self, t_us: i64) {
        self.audio_until_us.fetch_max(t_us, Ordering::Release);
    }

    /// The scenario time up to which the dataset microphone gave audio.
    pub fn audio_until_us(&self) -> i64 {
        self.audio_until_us.load(Ordering::Acquire)
    }

    /// Each sound up to scenario time `t_us` has its decision, or it waits
    /// for frames that the camera can deliver.
    pub fn note_decided_until(&self, t_us: i64) {
        self.decided_until_us.fetch_max(t_us, Ordering::Release);
    }

    /// True when the frame at scenario time `t_us` is not too far ahead of
    /// the audio. The dataset camera waits until then. Without this limit a
    /// late audio thread finds no frames for its first shot: the frame
    /// history does not hold them any more (FR-DATA-009, A15).
    pub fn frame_may_start(&self, t_us: i64) -> bool {
        t_us <= self
            .decided_until_us
            .load(Ordering::Acquire)
            .saturating_add(MAX_AHEAD_OF_AUDIO_US)
    }

    /// The scenario time up to which the DSP worker has handled the audio,
    /// for a backlog of `samples`.
    pub fn handled_until_us(&self, audio_until_us: i64, samples: u64) -> i64 {
        let backlog_us = samples as f64 * 1e6 / f64::from(self.rate.max(1));
        audio_until_us.saturating_sub(libm::ceil(backlog_us) as i64)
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
            delivered: AtomicUsize::new(0),
            received: AtomicUsize::new(0),
            base_us: OnceLock::new(),
            audio_until_us: AtomicI64::new(i64::MIN),
            decided_until_us: AtomicI64::new(i64::MIN),
            audio_delay_us: AtomicU64::new(0),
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
    fn fr_data_009_replay_clock_follows_the_newest_frame_until_the_last_frame() {
        let playback = playback(990_000);
        // Before the arm: the wall clock.
        assert_eq!(playback.clock_us(None, 7_000_000), 7_000_000);
        playback.arm();
        assert_eq!(playback.base(5_000_000), Some(5_300_000));
        // No frame yet: the base, never after now.
        assert_eq!(playback.clock_us(None, 5_100_000), 5_100_000);
        assert_eq!(playback.clock_us(None, 9_000_000), 5_300_000);
        // A slow pipeline: the newest processed frame, not the wall clock.
        assert_eq!(playback.clock_us(Some(5_310_000), 9_000_000), 5_310_000);
        assert_eq!(playback.clock_us(Some(5_310_000), 5_305_000), 5_305_000);
        // The last frame (5_320_000) was processed: the wall clock again.
        assert_eq!(playback.clock_us(Some(5_319_998), 9_000_000), 9_000_000);
        assert_eq!(playback.clock_us(Some(5_320_000), 9_000_000), 9_000_000);
    }

    /// FR-DATA-009, docs/09 §5.2: in a replay, a wall clock after the
    /// decision timeout does not force a decision while the newest
    /// processed frame is before the timeout. After the last frame of the
    /// dataset, the wall clock applies, so a late candidate still gets one.
    #[test]
    fn fr_data_009_replay_decision_timeout_runs_on_the_data_clock() {
        use oosst_core::audio::{DecisionTiming, DecisionTrigger};
        let playback = playback(990_000);
        playback.arm();
        assert_eq!(playback.base(5_000_000), Some(5_300_000));
        // A candidate with its timeout before the last frame (5_320_000);
        // no aim sample reaches the required time.
        let timing = DecisionTiming::new(5_250_000, false, 0, 10_000);
        let timeout = 5_250_000 + 10_000 + oosst_core::audio::context::DECISION_TIMEOUT_EXTRA_US;
        assert_eq!(timing.due(None, None, timeout - 1), None);
        assert_eq!(
            timing.due(None, None, timeout),
            Some(DecisionTrigger::Timeout)
        );
        let wall_us = timeout + 5_000_000;
        // The pipeline is late: the newest frame is before the timeout.
        let now = playback.clock_us(Some(timeout - 1), wall_us);
        assert_eq!(timing.due(None, None, now), None);
        // The last frame was processed: the wall clock decides.
        let now = playback.clock_us(Some(5_320_000), wall_us);
        assert_eq!(timing.due(None, None, now), Some(DecisionTrigger::Timeout));
    }

    /// The error of a replay that does not end names what is left.
    #[test]
    fn fr_data_009_the_part_of_a_replay_that_is_left() {
        let playback = playback(990_000);
        assert_eq!(playback.left_s(None), 0.02);
        playback.arm();
        let base = playback.base(0).expect("armed");
        assert_eq!(playback.left_s(Some(i64::MIN)), 0.02);
        assert_eq!(playback.left_s(Some(base + 15_000)), 0.005);
        assert_eq!(playback.left_s(Some(base + 2_000_000)), 0.0);
    }

    #[test]
    fn fr_data_009_replay_frames_wait_for_the_decided_audio() {
        let playback = playback(990_000);
        // No audio yet: no frame.
        assert!(!playback.frame_may_start(0));
        playback.note_decided_until(5_000_000);
        assert!(playback.frame_may_start(5_000_000 + MAX_AHEAD_OF_AUDIO_US));
        assert!(!playback.frame_may_start(5_000_001 + MAX_AHEAD_OF_AUDIO_US));
        // The time does not go back.
        playback.note_decided_until(4_000_000);
        assert!(playback.frame_may_start(5_000_000 + MAX_AHEAD_OF_AUDIO_US));
        // 100 samples at 1 kHz wait for the DSP worker.
        assert_eq!(playback.handled_until_us(5_000_000, 100), 4_900_000);
        assert_eq!(playback.handled_until_us(i64::MIN, 100), i64::MIN);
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
