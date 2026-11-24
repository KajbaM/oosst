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
    /// Session time of the first sample and the sample rate.
    audio_origin: OnceLock<(i64, u32)>,
}

impl Default for RecorderTap {
    fn default() -> Self {
        Self {
            frames: ArrayQueue::new(FRAME_QUEUE),
            samples: ArrayQueue::new(SAMPLE_QUEUE),
            dropped_frames: AtomicU64::new(0),
            dropped_samples: AtomicU64::new(0),
            audio_origin: OnceLock::new(),
        }
    }
}

impl RecorderTap {
    /// Called by the vision worker. Never blocks.
    pub fn push_frame(&self, record: FrameRecord) {
        if self.frames.force_push(record).is_some() {
            self.dropped_frames.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Called by the audio worker for each sample in order. `origin` gives
    /// the session time of this sample and the rate; it runs once.
    pub fn push_sample(&self, value: f32, origin: impl FnOnce() -> (i64, u32)) {
        self.audio_origin.get_or_init(origin);
        if self.samples.force_push(value).is_some() {
            self.dropped_samples.fetch_add(1, Ordering::Relaxed);
        }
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
) -> Result<Manifest, String> {
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut frames = FrameWriter::create(&folder.join("frames.raw.zst"))?;
    let mut samples: Vec<f32> = Vec::new();
    let started = Instant::now();
    let drain = |frames: &mut FrameWriter, samples: &mut Vec<f32>| -> Result<(), String> {
        while let Some(record) = tap.frames.pop() {
            frames.write(&record)?;
        }
        while let Some(sample) = tap.samples.pop() {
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
    let (audio_start_us, audio_rate) = tap.audio_origin.get().copied().unwrap_or((0, 48_000));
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
    let duration = Duration::from_secs_f64(record.duration_s);
    let writer_tap = std::sync::Arc::clone(&tap);
    let result =
        tokio::task::spawn_blocking(move || write_dataset(&writer_tap, &folder, duration, &info))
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
    result?
}

/// `oosst-station replay <DIR> --emit <FILE>` (FR-DATA-009, docs/19 §3.2):
/// plays the dataset through the simulated devices and the live pipeline,
/// then writes the shots and the sound decisions. Times are on the dataset
/// clock (the recorded frame times), so two replays compare directly.
pub async fn replay(
    state: crate::AppState,
    simulator: std::sync::Arc<crate::sim::SimDevices>,
    emit: &Path,
) -> Result<oosst_core::dataset::Expected, String> {
    use axum::response::IntoResponse;
    let playback = simulator
        .playback
        .clone()
        .ok_or("the station does not play a dataset")?;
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
    // Wait for the end of the dataset plus the follow-through and the shot
    // decisions.
    loop {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if playback
            .end_us()
            .is_some_and(|end| simulator.now_us() > end + 2_500_000)
        {
            break;
        }
    }
    let origin = crate::sim::api::session_origin_us(&state, &simulator)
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
    Ok(expected)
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
    fn fr_data_009_full_queues_drop_the_oldest_and_count_it() {
        let tap = RecorderTap::default();
        for seq in 0..(FRAME_QUEUE as u64 + 3) {
            tap.push_frame(record(seq));
        }
        assert_eq!(tap.dropped_frames.load(Ordering::Relaxed), 3);
        assert_eq!(tap.frames.pop().map(|record| record.seq), Some(3));
        tap.push_sample(0.5, || (1_000, 48_000));
        tap.push_sample(0.25, || (9_999, 1));
        assert_eq!(tap.audio_origin.get(), Some(&(1_000, 48_000)));
    }

    #[test]
    fn fr_data_009_writer_makes_the_dataset_folder() {
        let folder = std::env::temp_dir().join(format!("oosst-record-{}", uuid::Uuid::now_v7()));
        let tap = RecorderTap::default();
        for seq in 0..10 {
            tap.push_frame(record(seq));
        }
        for n in 0..4800 {
            tap.push_sample((n as f32 / 4800.0) - 0.5, || (-2_000, 48_000));
        }
        let info = RecordingInfo {
            target_id: "issf_10m_air_pistol".to_owned(),
            created_utc: "2026-11-24T10:00:00Z".to_owned(),
            ..RecordingInfo::default()
        };
        let manifest =
            write_dataset(&tap, &folder, Duration::from_millis(50), &info).expect("dataset");
        assert_eq!(manifest.frames, 10);
        assert!(manifest.complete);
        assert_eq!(manifest.audio_start_us, -2_000);
        let frames =
            crate::dataset_io::read_frames(&folder.join("frames.raw.zst")).expect("frames");
        assert_eq!(frames.len(), 10);
        assert_eq!(frames[9], record(9));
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
