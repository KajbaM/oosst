//! `record-raw` (FR-DATA-009, docs/19 §3.2): records the raw camera frames
//! as captured and the microphone samples into a docs/19 §3.1 dataset
//! folder.
//!
//! The camera vision worker and the audio DSP worker push copies into a
//! [`RecorderTap`]: bounded queues that drop the oldest entry and count it
//! (A4, A10). They never wait for the writer. A writer thread drains the
//! queues, streams the frames into `frames.raw.zst` and keeps the samples
//! for `audio.flac`.

use crossbeam_queue::ArrayQueue;
use oosst_core::dataset::{FrameRecord, Manifest, MANIFEST_SCHEMA};
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Frames that the queue holds while the writer is late (about 2.5 s at 200 fps).
const FRAME_QUEUE: usize = 512;
/// Samples that the queue holds while the writer is late (4 s at 48 kHz).
const SAMPLE_QUEUE: usize = 48_000 * 4;

/// The queues between the real-time workers and the writer.
pub struct RecorderTap {
    frames: ArrayQueue<FrameRecord>,
    samples: ArrayQueue<f32>,
    pub dropped_frames: AtomicU64,
    pub dropped_samples: AtomicU64,
    /// Sample index of the first sample and the sample rate.
    audio_first: OnceLock<(u64, u32)>,
    /// Session time of the first sample. The worker maps it again every
    /// 0.1 s, so the value follows the converged audio clock model.
    audio_start_us: std::sync::atomic::AtomicI64,
    audio_count: AtomicU64,
    /// The instant of time 0 of the camera pipeline clock; the frame times
    /// count from it.
    frames_origin: OnceLock<Instant>,
}

impl Default for RecorderTap {
    fn default() -> Self {
        Self {
            frames: ArrayQueue::new(FRAME_QUEUE),
            samples: ArrayQueue::new(SAMPLE_QUEUE),
            dropped_frames: AtomicU64::new(0),
            dropped_samples: AtomicU64::new(0),
            audio_first: OnceLock::new(),
            audio_start_us: std::sync::atomic::AtomicI64::new(0),
            audio_count: AtomicU64::new(0),
            frames_origin: OnceLock::new(),
        }
    }
}

impl RecorderTap {
    /// Called by the vision worker with the origin of its frame clock.
    /// Never blocks.
    pub fn push_frame(&self, origin: Instant, record: FrameRecord) {
        self.frames_origin.get_or_init(|| origin);
        if self.frames.force_push(record).is_some() {
            self.dropped_frames.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Called by the audio worker for each sample in order, with its index
    /// and the rate. `map` gives the session time of a sample index with the
    /// current clock model; it runs for the first sample every 0.1 s.
    pub fn push_sample(&self, value: f32, index: u64, rate: u32, map: impl FnOnce(u64) -> i64) {
        let (first, rate) = *self.audio_first.get_or_init(|| (index, rate));
        let count = self.audio_count.fetch_add(1, Ordering::Relaxed);
        if count.is_multiple_of(u64::from(rate / 10).max(1)) {
            self.audio_start_us.store(map(first), Ordering::Relaxed);
        }
        if self.samples.force_push(value).is_some() {
            self.dropped_samples.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Session time of the first sample and the rate, after the recording.
    pub fn audio_origin(&self) -> Option<(i64, u32)> {
        let (_, rate) = *self.audio_first.get()?;
        Some((self.audio_start_us.load(Ordering::Relaxed), rate))
    }
}

/// Streams frame records into a zstd file.
struct FrameWriter {
    encoder: zstd::stream::write::Encoder<'static, std::fs::File>,
    buffer: Vec<u8>,
    count: u64,
}

impl FrameWriter {
    fn create(path: &Path) -> Result<Self, String> {
        let file =
            std::fs::File::create(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let encoder =
            zstd::stream::write::Encoder::new(file, 3).map_err(|error| format!("zstd: {error}"))?;
        Ok(Self {
            encoder,
            buffer: Vec::new(),
            count: 0,
        })
    }

    fn write(&mut self, record: &FrameRecord) -> Result<(), String> {
        self.buffer.clear();
        oosst_core::dataset::encode(record, &mut self.buffer);
        self.encoder
            .write_all(&self.buffer)
            .map_err(|error| format!("frames.raw.zst: {error}"))?;
        self.count += 1;
        Ok(())
    }

    fn finish(self) -> Result<u64, String> {
        self.encoder
            .finish()
            .map_err(|error| format!("frames.raw.zst: {error}"))?;
        Ok(self.count)
    }
}

/// What the recorder writes into the manifest besides the counts.
#[derive(Clone, Debug, Default)]
pub struct RecordingInfo {
    pub camera: Value,
    pub audio: Value,
    pub target_id: String,
    pub calibration: Value,
    pub scenario: Value,
    pub created_utc: String,
}

/// Drains the tap into `folder` for `duration`, then writes `audio.flac`
/// and `manifest.json`. Runs on a blocking thread; the caller installs the
/// tap before and removes it after.
pub fn write_dataset(
    tap: &RecorderTap,
    folder: &Path,
    duration: Duration,
    info: &RecordingInfo,
    audio_to_session_us: impl Fn(i64) -> i64,
    instant_to_session_us: impl Fn(Instant) -> i64,
) -> Result<Manifest, String> {
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut frames = FrameWriter::create(&folder.join("frames.raw.zst"))?;
    let mut samples: Vec<f32> = Vec::new();
    let started = Instant::now();
    // The frames count from the camera pipeline start; the dataset uses the
    // session clock (A7).
    // Each drain takes only the items that are in the tap when it starts.
    // Otherwise a camera that delivers frames as fast as the writer
    // compresses them keeps the drain busy past the duration.
    let drain = |frames: &mut FrameWriter, samples: &mut Vec<f32>| -> Result<(), String> {
        for _ in 0..tap.frames.len() {
            let Some(mut record) = tap.frames.pop() else {
                break;
            };
            if let Some(origin) = tap.frames_origin.get() {
                record.t_us += instant_to_session_us(*origin);
            }
            frames.write(&record)?;
        }
        for _ in 0..tap.samples.len() {
            let Some(sample) = tap.samples.pop() else {
                break;
            };
            samples.push(sample);
        }
        Ok(())
    };
    while started.elapsed() < duration {
        drain(&mut frames, &mut samples)?;
        std::thread::sleep(Duration::from_millis(20));
    }
    drain(&mut frames, &mut samples)?;
    let count = frames.finish()?;
    // The audio worker maps sample indexes to the audio service clock; the
    // frames use the session clock (A7).
    let (audio_epoch_us, audio_rate) = tap.audio_origin().unwrap_or((0, 48_000));
    let audio_start_us = audio_to_session_us(audio_epoch_us);
    crate::dataset_io::write_flac(&folder.join("audio.flac"), &samples, audio_rate)?;
    let dropped_frames = tap.dropped_frames.load(Ordering::Relaxed);
    let dropped_samples = tap.dropped_samples.load(Ordering::Relaxed);
    let manifest = Manifest {
        schema: MANIFEST_SCHEMA.to_owned(),
        station_version: env!("CARGO_PKG_VERSION").to_owned(),
        core_version: oosst_core::VERSION.to_owned(),
        created_utc: info.created_utc.clone(),
        duration_s: duration.as_secs_f64(),
        camera: info.camera.clone(),
        audio: json!({"device": info.audio, "samples": samples.len()}),
        target_id: info.target_id.clone(),
        calibration: info.calibration.clone(),
        audio_file: "audio.flac".to_owned(),
        audio_rate,
        audio_start_us,
        frames: count,
        dropped_frames,
        dropped_audio_periods: dropped_samples,
        complete: dropped_frames == 0 && dropped_samples == 0 && count > 0,
        scenario: info.scenario.clone(),
        notes: String::new(),
        licence: "CC-BY-4.0".to_owned(),
    };
    let text = serde_json::to_string_pretty(&manifest).map_err(|error| error.to_string())?;
    std::fs::write(folder.join("manifest.json"), text)
        .map_err(|error| format!("manifest.json: {error}"))?;
    Ok(manifest)
}

/// `oosst-station record-raw` (FR-DATA-009): starts a camera session with
/// the target, waits until the camera delivers frames, records for the
/// duration through the taps, then ends the session. The station keeps
/// running only for this command.
pub async fn record_raw(
    state: crate::AppState,
    record: crate::cli::RecordRaw,
    scenario: Option<&Path>,
) -> Result<Manifest, String> {
    use axum::response::IntoResponse;
    let body = json!({
        "title": "record-raw",
        "target_id": record.target_id,
        "input_mode": "camera",
    });
    let request: crate::session_api::NewSessionRequest =
        serde_json::from_value(body).map_err(|error| error.to_string())?;
    let response = crate::session_api::new_session(
        axum::extract::State(state.clone()),
        axum::Extension(crate::access::Role::Owner),
        axum::Json(request),
    )
    .await
    .into_response();
    if !response.status().is_success() {
        return Err(format!(
            "the camera session did not start: {}",
            response.status()
        ));
    }
    // The camera opens for the session; wait for its frames (NFR-PERF-006).
    let selected = state.camera_settings.snapshot().selected_device_id;
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let running = selected
            .as_deref()
            .and_then(|id| state.camera_settings.performance_for(id))
            .is_some_and(|performance| performance["running"] == true);
        if running {
            break;
        }
        if Instant::now() > deadline {
            return Err("the camera delivers no frames".to_owned());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let camera = json!({
        "device_id": selected,
        "settings": serde_json::to_value(state.camera_settings.snapshot()).unwrap_or(Value::Null),
    });
    let calibration = match (&state.history, state.camera_settings.equipment()) {
        (Some(history), Some((equipment, _))) => history
            .calibration_current(&equipment, &record.target_id)
            .ok()
            .flatten()
            .map(|current| current["version"]["params"].clone())
            .unwrap_or(Value::Null),
        _ => Value::Null,
    };
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or_default();
    let info = RecordingInfo {
        camera,
        audio: state.audio.status()["input"].clone(),
        target_id: record.target_id.clone(),
        calibration,
        // A synthetic recording keeps its scenario: replay takes the camera
        // geometry from it, and the ground truth comes from it (docs/19 §3.2).
        scenario: scenario
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null),
        created_utc: crate::history::utc_from_unix_ms(now_ms),
    };
    // Session time 0 as an instant, to map the audio clock (A7).
    let (reply, origin) = tokio::sync::oneshot::channel();
    state
        .commands
        .send(crate::Command::ClockOrigin(reply))
        .await
        .map_err(|_| "the session actor stopped".to_owned())?;
    let session_origin = origin
        .await
        .map_err(|_| "the session actor stopped".to_owned())?
        .ok_or("the session clock does not run")?;
    let audio = std::sync::Arc::clone(&state.audio);
    let session_of = move |at: Instant| match at.checked_duration_since(session_origin) {
        Some(after) => i64::try_from(after.as_micros()).unwrap_or(i64::MAX),
        None => -i64::try_from(session_origin.duration_since(at).as_micros()).unwrap_or(i64::MAX),
    };
    let audio_to_session = move |epoch_us: i64| session_of(audio.instant_at(epoch_us));
    let tap = std::sync::Arc::new(RecorderTap::default());
    state
        .camera_settings
        .recorder
        .store(Some(std::sync::Arc::clone(&tap)));
    state
        .audio
        .recorder
        .store(Some(std::sync::Arc::clone(&tap)));
    let folder = record.out.clone();
    let truth_folder = record.out.clone();
    let duration = Duration::from_secs_f64(record.duration_s);
    let writer_tap = std::sync::Arc::clone(&tap);
    let result = tokio::task::spawn_blocking(move || {
        write_dataset(
            &writer_tap,
            &folder,
            duration,
            &info,
            audio_to_session,
            session_of,
        )
    })
    .await
    .map_err(|error| error.to_string());
    state.camera_settings.recorder.store(None);
    state.audio.recorder.store(None);
    // End the recording session; a refusal only leaves it running until exit.
    if let Ok(request) = serde_json::from_value::<crate::session_api::ActionRequest>(
        json!({"name": "session.end", "args": {}}),
    ) {
        let _ = crate::session_api::action(
            axum::extract::State(state.clone()),
            axum::Extension(crate::access::Role::Owner),
            axum::Json(request),
        )
        .await;
    }
    let manifest = result??;
    // A synthetic recording also gets `truth.json`: the expected outputs
    // from the scenario ground truth, not from the implementation (docs/19
    // §3.2). It becomes `expected.json` of a golden dataset after review.
    if let Some(simulator) = state.camera_settings.simulator() {
        let origin = crate::sim::api::session_origin_us_waiting(&state, simulator)
            .await
            .ok_or("the session clock does not run")?;
        let frames = crate::dataset_io::read_frames(&truth_folder.join("frames.raw.zst"))?;
        let (first, last) = match (frames.first(), frames.last()) {
            (Some(first), Some(last)) => (first.t_us, last.t_us),
            _ => (0, 0),
        };
        let truth = truth_of(&simulator.truth(None), origin, first, last);
        let text = serde_json::to_string_pretty(&truth).map_err(|error| error.to_string())?;
        std::fs::write(truth_folder.join("truth.json"), text)
            .map_err(|error| format!("truth.json: {error}"))?;
    }
    Ok(manifest)
}

/// The expected outputs of the own shots of a scenario that fall inside the
/// recorded frames, on the dataset clock. A shot within 0.5 s of either
/// end is left out: its decision depends on frames that the dataset may
/// not hold.
pub fn truth_of(
    truth: &oosst_core::simulator::truth::GroundTruth,
    session_origin_us: i64,
    first_us: i64,
    last_us: i64,
) -> oosst_core::dataset::Expected {
    let inside = |t_us: i64| t_us >= first_us + 500_000 && t_us <= last_us - 500_000;
    let shots: Vec<_> = truth
        .shots
        .iter()
        .filter(|shot| inside(shot.t_us - session_origin_us))
        .collect();
    oosst_core::dataset::Expected {
        schema: oosst_core::dataset::EXPECTED_SCHEMA.to_owned(),
        core_version: oosst_core::VERSION.to_owned(),
        shots: shots
            .iter()
            .map(|shot| oosst_core::dataset::ExpectedShot {
                t_us: shot.t_us - session_origin_us,
                x_mm: shot.x_mm,
                y_mm: shot.y_mm,
                score_tenths: shot.score_tenths.unwrap_or(0),
            })
            .collect(),
        sound_events: shots
            .iter()
            .map(|shot| oosst_core::dataset::ExpectedSound {
                t_us: shot.onset_us - session_origin_us,
                accepted: true,
                reason: None,
            })
            .collect(),
        episodes: 0,
        tolerances: oosst_core::dataset::Tolerances::synthetic(),
    }
}

/// `oosst-station replay <DIR> --emit <FILE>` (FR-DATA-009, docs/19 §3.2):
/// plays the dataset through the simulated devices and the live pipeline,
/// then writes the shots and the sound decisions. Times are on the dataset
/// clock (the recorded frame times), so two replays compare directly.
/// The test hook of `replay` that delays the vision thread by this many µs
/// per frame (FR-DATA-009, docs/19 §3.2).
pub const REPLAY_VISION_DELAY_ENV: &str = "OOSST_REPLAY_VISION_DELAY_US";

/// Audio after the last frame that `replay` waits for: the follow-through
/// and the envelope windows of a shot near the end, µs.
const REPLAY_TAIL_US: i64 = 2_500_000;

/// The data losses and forced decisions of one replay (FR-DATA-009,
/// A10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReplayCounts {
    /// Frames that the capture-to-vision hand-off dropped.
    pub dropped_frames: u64,
    /// Audio samples that the sample ring dropped.
    pub dropped_audio_samples: u64,
    /// Audio periods that the period ring dropped.
    pub dropped_audio_periods: u64,
    /// Camera samples that the input loop did not forward because the
    /// history ring overwrote them (cursor jumps).
    pub cursor_jumps: u64,
    /// Shot decisions that the decision timeout forced.
    pub timeout_decisions: u64,
}

impl ReplayCounts {
    /// Reads the counts of the simulated camera and of the audio service.
    pub fn read(state: &crate::AppState) -> Self {
        let camera = state
            .camera_settings
            .performance_for(crate::sim::CAMERA_ID)
            .unwrap_or_default();
        let audio = state.audio.status();
        Self {
            dropped_frames: camera["pipeline_drops"].as_u64().unwrap_or(0),
            dropped_audio_samples: audio["dropped_samples"].as_u64().unwrap_or(0),
            dropped_audio_periods: audio["clock"]["period_drops"].as_u64().unwrap_or(0),
            cursor_jumps: camera["forward_overruns"].as_u64().unwrap_or(0),
            timeout_decisions: state.audio.timeout_decisions(),
        }
    }

    /// The result of the replay (FR-DATA-009): an error that names the
    /// counts when a frame, an audio sample or period, or a camera sample
    /// was lost. Timeout decisions alone are not an error, because a real
    /// recording can have a gap.
    pub fn check(&self) -> Result<(), String> {
        let lost = self.dropped_frames
            + self.dropped_audio_samples
            + self.dropped_audio_periods
            + self.cursor_jumps;
        if lost == 0 {
            Ok(())
        } else {
            Err(format!(
                "the replay lost data, so its result is not valid. {}",
                self.line()
            ))
        }
    }

    /// One console line with all counts.
    pub fn line(&self) -> String {
        format!(
            "OOSST replay counts: dropped frames {}, dropped audio samples {}, \
             dropped audio periods {}, cursor jumps {}, timeout decisions {}",
            self.dropped_frames,
            self.dropped_audio_samples,
            self.dropped_audio_periods,
            self.cursor_jumps,
            self.timeout_decisions
        )
    }
}

pub async fn replay(
    state: crate::AppState,
    simulator: std::sync::Arc<crate::sim::SimDevices>,
    emit: &Path,
) -> Result<(oosst_core::dataset::Expected, ReplayCounts), String> {
    use axum::response::IntoResponse;
    let playback = simulator
        .playback
        .clone()
        .ok_or("the station does not play a dataset")?;
    // Test hook: a slow vision thread (FR-DATA-009, docs/19 §3.2). It is
    // read once here; it is not a setting.
    if let Ok(value) = std::env::var(REPLAY_VISION_DELAY_ENV) {
        let delay_us = value
            .trim()
            .parse::<u64>()
            .map_err(|_| format!("{REPLAY_VISION_DELAY_ENV}: `{value}` is not a number of µs"))?;
        state.camera_settings.set_replay_vision_delay_us(delay_us);
    }
    let body = json!({
        "title": "replay",
        "target_id": playback.manifest.target_id,
        "input_mode": "camera",
    });
    let request: crate::session_api::NewSessionRequest =
        serde_json::from_value(body).map_err(|error| error.to_string())?;
    let response = crate::session_api::new_session(
        axum::extract::State(state.clone()),
        axum::Extension(crate::access::Role::Owner),
        axum::Json(request),
    )
    .await
    .into_response();
    if !response.status().is_success() {
        return Err(format!(
            "the replay session did not start: {}",
            response.status()
        ));
    }
    playback.arm();
    // The end follows the data, not the wall clock (FR-DATA-009): the vision
    // thread processed the last frame, the DSP worker handled the audio up
    // to the follow-through and envelope windows after it, and no decision
    // waits. Two checks in a row must agree, so the input loop has
    // forwarded the last frame. The wall clock is only a safety limit.
    let limit = Duration::from_secs_f64(playback.manifest.duration_s.max(0.0) * 10.0 + 30.0);
    let started = std::time::Instant::now();
    let mut done_once = false;
    loop {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if started.elapsed() > limit {
            return Err(format!(
                "the replay did not end within {} s. {}",
                limit.as_secs(),
                ReplayCounts::read(&state).line()
            ));
        }
        let done = playback.end_us().is_some_and(|end| {
            let newest = state
                .camera_settings
                .newest_frame_at(crate::sim::CAMERA_ID)
                .map(|at| simulator.scenario_us(at));
            playback.has_processed_last_frame(newest)
                && playback.audio_until_us() > end + REPLAY_TAIL_US
                && state.audio.caught_up()
        });
        if done && done_once {
            break;
        }
        done_once = done;
    }
    let origin = crate::sim::api::session_origin_us_waiting(&state, &simulator)
        .await
        .ok_or("the session clock does not run")?;
    let base = playback.base(simulator.now_us()).unwrap_or(0);
    let to_dataset = |t_session: i64| t_session + origin - base + playback.t0_us;
    let snapshot = serde_json::to_value(
        crate::session_api::session(axum::extract::State(state.clone()))
            .await
            .map_err(|status| format!("session snapshot: {status}"))?
            .0,
    )
    .map_err(|error| error.to_string())?;
    let shots = snapshot["shots"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|shot| oosst_core::dataset::ExpectedShot {
            t_us: to_dataset(shot["t_us"].as_i64().unwrap_or(0)),
            x_mm: shot["x_mm"].as_f64().unwrap_or(f64::NAN),
            y_mm: shot["y_mm"].as_f64().unwrap_or(f64::NAN),
            score_tenths: u16::try_from(shot["score_tenths"].as_u64().unwrap_or(0)).unwrap_or(0),
        })
        .collect();
    let sound_events = snapshot["sound_events"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|event| oosst_core::dataset::ExpectedSound {
            t_us: to_dataset(
                event["t_onset_us"]
                    .as_i64()
                    .or_else(|| event["t_us"].as_i64())
                    .unwrap_or(0),
            ),
            accepted: event["accepted"].as_bool().unwrap_or(false),
            reason: event["reason"].as_str().map(str::to_owned),
        })
        .collect();
    let expected = oosst_core::dataset::Expected {
        schema: oosst_core::dataset::EXPECTED_SCHEMA.to_owned(),
        core_version: oosst_core::VERSION.to_owned(),
        shots,
        sound_events,
        episodes: 0,
        tolerances: if playback.manifest.scenario.is_null() {
            oosst_core::dataset::Tolerances::real()
        } else {
            oosst_core::dataset::Tolerances::synthetic()
        },
    };
    let text = serde_json::to_string_pretty(&expected).map_err(|error| error.to_string())?;
    std::fs::write(emit, text).map_err(|error| format!("{}: {error}", emit.display()))?;
    Ok((expected, ReplayCounts::read(&state)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use oosst_core::dataset::FrameFormat;

    fn record(seq: u64) -> FrameRecord {
        FrameRecord {
            t_us: seq as i64 * 10_000,
            seq,
            width: 4,
            height: 2,
            format: FrameFormat::Grey8,
            exposure_us: 1000,
            bytes: vec![seq as u8; 8],
        }
    }

    #[test]
    fn fr_data_009_replay_that_drops_data_fails_and_names_the_counts() {
        assert_eq!(ReplayCounts::default().check(), Ok(()));
        // Timeout decisions alone: a real recording can have a gap.
        let timeouts = ReplayCounts {
            timeout_decisions: 2,
            ..ReplayCounts::default()
        };
        assert_eq!(timeouts.check(), Ok(()));
        for counts in [
            ReplayCounts {
                dropped_frames: 3,
                ..ReplayCounts::default()
            },
            ReplayCounts {
                dropped_audio_samples: 256,
                ..ReplayCounts::default()
            },
            ReplayCounts {
                dropped_audio_periods: 1,
                ..ReplayCounts::default()
            },
            ReplayCounts {
                cursor_jumps: 7,
                ..ReplayCounts::default()
            },
        ] {
            let error = counts.check().expect_err("lost data");
            assert!(error.contains(&counts.line()), "{error}");
        }
        let line = ReplayCounts {
            dropped_frames: 1,
            dropped_audio_samples: 2,
            dropped_audio_periods: 3,
            cursor_jumps: 4,
            timeout_decisions: 5,
        }
        .line();
        assert_eq!(
            line,
            "OOSST replay counts: dropped frames 1, dropped audio samples 2, \
             dropped audio periods 3, cursor jumps 4, timeout decisions 5"
        );
    }

    #[test]
    fn fr_data_009_full_queues_drop_the_oldest_and_count_it() {
        let tap = RecorderTap::default();
        for seq in 0..(FRAME_QUEUE as u64 + 3) {
            tap.push_frame(Instant::now(), record(seq));
        }
        assert_eq!(tap.dropped_frames.load(Ordering::Relaxed), 3);
        assert_eq!(tap.frames.pop().map(|record| record.seq), Some(3));
        tap.push_sample(0.5, 100, 48_000, |index| index as i64 * 10);
        tap.push_sample(0.25, 101, 1, |_| 9_999);
        assert_eq!(tap.audio_origin(), Some((1_000, 48_000)));
        // Every 4800 samples the first index is mapped again.
        for index in 102..(100 + 4800) {
            tap.push_sample(0.0, index, 48_000, |_| 0);
        }
        tap.push_sample(0.0, 4900, 48_000, |first| first as i64 * 10 + 7);
        assert_eq!(tap.audio_origin(), Some((1_007, 48_000)));
    }

    #[test]
    fn fr_data_009_writer_stops_at_the_duration_while_frames_keep_coming() {
        // A camera that delivers frames as fast as the writer compresses
        // them kept the drain busy, so `record-raw` never reached its
        // duration (2026-12-03, 2 CPUs under load).
        let folder = std::env::temp_dir().join(format!("oosst-record-{}", uuid::Uuid::now_v7()));
        let tap = std::sync::Arc::new(RecorderTap::default());
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let producer = {
            let (tap, stop) = (std::sync::Arc::clone(&tap), std::sync::Arc::clone(&stop));
            std::thread::Builder::new()
                .name("test-producer".to_owned())
                .spawn(move || {
                    // Noise does not compress, so each frame costs the writer time.
                    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
                    let bytes: Vec<u8> = (0..640 * 480)
                        .map(|_| {
                            state ^= state << 13;
                            state ^= state >> 7;
                            state ^= state << 17;
                            state as u8
                        })
                        .collect();
                    let started = Instant::now();
                    let mut seq = 0;
                    while !stop.load(Ordering::Relaxed)
                        && started.elapsed() < Duration::from_secs(6)
                    {
                        let mut frame = record(seq);
                        frame.bytes.clone_from(&bytes);
                        tap.push_frame(started, frame);
                        seq += 1;
                    }
                })
                .expect("producer thread")
        };
        let started = Instant::now();
        let manifest = write_dataset(
            &tap,
            &folder,
            Duration::from_millis(200),
            &RecordingInfo::default(),
            |us| us,
            |_| 0,
        )
        .expect("dataset");
        let elapsed = started.elapsed();
        stop.store(true, Ordering::Relaxed);
        producer.join().expect("producer");
        let _ = std::fs::remove_dir_all(&folder);
        assert!(
            elapsed < Duration::from_secs(3),
            "the writer ran {elapsed:?}"
        );
        assert!(manifest.frames > 0);
        // A tap that overflowed marks the dataset incomplete (A10). Whether
        // it overflows in 200 ms depends on the load of the machine.
        assert_eq!(manifest.complete, manifest.dropped_frames == 0);
    }

    #[test]
    fn fr_data_009_writer_makes_the_dataset_folder() {
        let folder = std::env::temp_dir().join(format!("oosst-record-{}", uuid::Uuid::now_v7()));
        let tap = RecorderTap::default();
        for seq in 0..10 {
            tap.push_frame(Instant::now(), record(seq));
        }
        for n in 0..4800 {
            tap.push_sample((n as f32 / 4800.0) - 0.5, n, 48_000, |_| -2_000);
        }
        let info = RecordingInfo {
            target_id: "issf_10m_air_pistol".to_owned(),
            created_utc: "2026-11-24T10:00:00Z".to_owned(),
            ..RecordingInfo::default()
        };
        let manifest = write_dataset(
            &tap,
            &folder,
            Duration::from_millis(50),
            &info,
            |us| us + 5,
            |_| 1_000,
        )
        .expect("dataset");
        assert_eq!(manifest.frames, 10);
        assert!(manifest.complete);
        // The audio clock maps to the session clock.
        assert_eq!(manifest.audio_start_us, -1_995);
        let frames =
            crate::dataset_io::read_frames(&folder.join("frames.raw.zst")).expect("frames");
        assert_eq!(frames.len(), 10);
        // The frame times move to the session clock.
        assert_eq!(frames[9].t_us, record(9).t_us + 1_000);
        let (audio, rate) =
            crate::dataset_io::read_flac(&folder.join("audio.flac")).expect("audio");
        assert_eq!((audio.len(), rate), (4800, 48_000));
        let read: Manifest = serde_json::from_str(
            &std::fs::read_to_string(folder.join("manifest.json")).expect("manifest"),
        )
        .expect("parse");
        assert_eq!(read, manifest);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
