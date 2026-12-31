//! `record-raw` (FR-DATA-009, docs/19 §3.2): records the raw camera frames
//! as captured and the microphone samples into a docs/19 §3.1 dataset
//! folder, and `replay` plays a dataset through the live pipeline.
//!
//! The recorder tap and the dataset writer are in `recording/writer.rs`.

pub mod images;
mod writer;

use oosst_core::dataset::Manifest;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
pub use writer::{
    safety_limit, write_dataset, RecorderTap, RecordingInfo, Window, SAFETY_LIMIT_REASON,
    SIZE_LIMIT_REASON,
};

/// The result of `record-raw` for its console line (FR-DATA-009, A10).
#[derive(Clone, Debug)]
pub struct Recorded {
    pub manifest: Manifest,
    /// Frames that the simulated camera skipped because it was late.
    pub late_frames: u64,
    /// Pushes of a lossless tap that waited for the writer.
    pub tap_waits: u64,
}

impl Recorded {
    /// One console line with the counts of the recording in `out`.
    pub fn line(&self, out: &Path) -> String {
        format!(
            "OOSST record-raw: {} frames, {} audio samples, complete {}, \
             late frames {}, tap waits {} -> {}",
            self.manifest.frames,
            self.manifest.audio["samples"],
            self.manifest.complete,
            self.late_frames,
            self.tap_waits,
            out.display()
        )
    }
}

/// Reads the test hook [`REPLAY_VISION_DELAY_ENV`] once (FR-DATA-009,
/// docs/19 §3.2). Only a lossless source applies the delay. It is not a
/// setting.
fn read_vision_delay(state: &crate::AppState) -> Result<(), String> {
    if let Some(delay_us) = delay_from_env(REPLAY_VISION_DELAY_ENV)? {
        state.camera_settings.set_replay_vision_delay_us(delay_us);
    }
    Ok(())
}

/// The value of the test hook `name` in µs, if it is set.
fn delay_from_env(name: &str) -> Result<Option<u64>, String> {
    let Ok(value) = std::env::var(name) else {
        return Ok(None);
    };
    value
        .trim()
        .parse()
        .map(Some)
        .map_err(|_| format!("{name}: `{value}` is not a number of µs"))
}

/// The devices, the settings and the calibration of a recording for its
/// manifest, without a scenario and a licence.
fn recording_info(state: &crate::AppState, target_id: &str) -> RecordingInfo {
    let camera = state.camera_settings.snapshot();
    let calibration = match (&state.history, state.camera_settings.equipment()) {
        (Some(history), Some((equipment, _))) => history
            .calibration_current(&equipment, target_id)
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
    RecordingInfo {
        camera: json!({
            "device_id": camera.selected_device_id,
            "settings": serde_json::to_value(&camera).unwrap_or(Value::Null),
        }),
        audio: state.audio.status()["input"].clone(),
        target_id: target_id.to_owned(),
        calibration,
        scenario: Value::Null,
        created_utc: crate::history::utc_from_unix_ms(now_ms),
        licence: String::new(),
    }
}

/// Session time 0 as an instant (A7); `None` before the first session.
async fn session_origin(state: &crate::AppState) -> Result<Option<Instant>, String> {
    let (reply, origin) = tokio::sync::oneshot::channel();
    state
        .commands
        .send(crate::Command::ClockOrigin(reply))
        .await
        .map_err(|_| "the session actor stopped".to_owned())?;
    origin
        .await
        .map_err(|_| "the session actor stopped".to_owned())
}

/// The time from `origin` to `at`, µs; negative before `origin`.
fn us_after(origin: Instant, at: Instant) -> i64 {
    match at.checked_duration_since(origin) {
        Some(after) => i64::try_from(after.as_micros()).unwrap_or(i64::MAX),
        None => -i64::try_from(origin.duration_since(at).as_micros()).unwrap_or(i64::MAX),
    }
}

/// The files of a dataset folder (docs/19 §3.1).
const DATASET_FILES: [&str; 5] = [
    "manifest.json",
    "frames.raw.zst",
    "audio.flac",
    "truth.json",
    "expected.json",
];

/// An error when `folder` has a file of a dataset. A new recording would
/// replace it, and nobody can record the same shots again (FR-DATA-009).
fn refuse_dataset(folder: &Path) -> Result<(), String> {
    match DATASET_FILES
        .iter()
        .map(|name| folder.join(name))
        .find(|path| path.exists())
    {
        Some(path) => Err(format!(
            "{} exists. Select a new folder for the recording.",
            path.display()
        )),
        None => Ok(()),
    }
}

/// `oosst-station record-raw` (FR-DATA-009): starts a camera session with
/// the target, waits until the camera delivers frames, records for the
/// duration through the taps, then ends the session. The station keeps
/// running only for this command. With the simulated devices in record
/// mode the recording is lossless and ends on the data; it fails when it
/// reaches the [`safety_limit`].
pub async fn record_raw(
    state: crate::AppState,
    record: crate::cli::RecordRaw,
    scenario: Option<&Path>,
) -> Result<Recorded, String> {
    use axum::response::IntoResponse;
    refuse_dataset(&record.out)?;
    let simulator = state.camera_settings.simulator().cloned();
    let lossless = simulator
        .as_ref()
        .is_some_and(|simulator| simulator.record_mode());
    if lossless {
        // The test hook applies to each lossless source (design D5).
        read_vision_delay(&state)?;
    }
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
            .is_some_and(|performance| performance["running"] == true)
            // The window of a lossless recording starts when the frames
            // flow: on a busy computer the first frame can be late.
            && (!lossless
                || selected
                    .as_deref()
                    .and_then(|id| state.camera_settings.newest_frame_at(id))
                    .is_some());
        if running {
            break;
        }
        if Instant::now() > deadline {
            return Err("the camera delivers no frames".to_owned());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let info = RecordingInfo {
        // A synthetic recording keeps its scenario: replay takes the camera
        // geometry from it, and the ground truth comes from it (docs/19 §3.2).
        scenario: scenario
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null),
        licence: "CC-BY-4.0".to_owned(),
        ..recording_info(&state, &record.target_id)
    };
    // Session time 0 as an instant, to map the audio clock (A7).
    let session_origin = session_origin(&state)
        .await?
        .ok_or("the session clock does not run")?;
    let audio = std::sync::Arc::clone(&state.audio);
    let duration = Duration::from_secs_f64(record.duration_s);
    let session_of = move |at: Instant| us_after(session_origin, at);
    let tap = std::sync::Arc::new(if lossless {
        let start = Instant::now();
        RecorderTap::lossless(Window {
            start,
            audio_start_us: audio.us_since_epoch(start),
            duration,
        })
    } else {
        RecorderTap::default()
    });
    let audio_to_session = move |epoch_us: i64| session_of(audio.instant_at(epoch_us));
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
    let recorded = Recorded {
        late_frames: simulator.as_ref().map_or(0, |simulator| {
            simulator.stats.frames_late.load(Ordering::Relaxed)
        }),
        tap_waits: tap.waits.load(Ordering::Relaxed),
        manifest,
    };
    if recorded.manifest.notes == SAFETY_LIMIT_REASON {
        return Err(format!(
            "the recording did not reach the end of its duration within {} s, \
             so it is not complete. {}",
            safety_limit(duration).as_secs(),
            recorded.line(&truth_folder)
        ));
    }
    // A synthetic recording also gets `truth.json`: the expected outputs
    // from the scenario ground truth, not from the implementation (docs/19
    // §3.2). It becomes `expected.json` of a golden dataset after review.
    if let Some(simulator) = &simulator {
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
    Ok(recorded)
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

/// The test hook of `replay` and `record-raw --simulate` that delays the
/// vision thread of a lossless source by this many µs per frame
/// (FR-DATA-009, docs/19 §3.2).
pub const REPLAY_VISION_DELAY_ENV: &str = "OOSST_REPLAY_VISION_DELAY_US";

/// The test hook of `replay` that delays the dataset microphone once by
/// this many µs, like an audio thread that starts late (FR-DATA-009,
/// docs/19 §3.2). It is not a setting.
pub const REPLAY_AUDIO_DELAY_ENV: &str = "OOSST_REPLAY_AUDIO_DELAY_US";

/// Audio after the last frame that `replay` waits for: the follow-through
/// and the envelope windows of a shot near the end, µs.
const REPLAY_TAIL_US: i64 = 2_500_000;

/// The data losses and forced decisions of one replay (FR-DATA-009,
/// A10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReplayCounts {
    /// Frames of the dataset that the camera pipeline did not get.
    pub skipped_frames: u64,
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
        let skipped = state
            .camera_settings
            .simulator()
            .and_then(|simulator| Some(simulator.playback.as_ref()?.missing_frames()));
        Self {
            skipped_frames: skipped.unwrap_or(0),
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
        let lost = self.skipped_frames
            + self.dropped_frames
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
            "OOSST replay counts: skipped frames {}, dropped frames {}, \
             dropped audio samples {}, dropped audio periods {}, cursor jumps {}, \
             timeout decisions {}",
            self.skipped_frames,
            self.dropped_frames,
            self.dropped_audio_samples,
            self.dropped_audio_periods,
            self.cursor_jumps,
            self.timeout_decisions
        )
    }
}

/// `oosst-station replay <DIR> --emit <FILE>` (FR-DATA-009, docs/19 §3.2):
/// plays the dataset through the simulated devices and the live pipeline,
/// then writes the shots and the sound decisions. Times are on the dataset
/// clock (the recorded frame times), so two replays compare directly.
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
    // Test hook: a slow vision thread (FR-DATA-009, docs/19 §3.2).
    read_vision_delay(&state)?;
    // Test hook: an audio thread that starts late.
    if let Some(delay_us) = delay_from_env(REPLAY_AUDIO_DELAY_ENV)? {
        playback.set_audio_delay_us(delay_us);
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
        let newest = state
            .camera_settings
            .newest_frame_at(crate::sim::CAMERA_ID)
            .map(|at| simulator.scenario_us(at));
        let done = playback.end_us().is_some_and(|end| {
            playback.has_processed_last_frame(newest)
                && playback.audio_until_us() > end + REPLAY_TAIL_US
                && state.audio.caught_up()
        });
        if started.elapsed() > limit {
            return Err(format!(
                "the replay did not end within {} s. Not done: {:.1} s of the frames, \
                 {:.1} s of the audio, {} open decisions. {}",
                limit.as_secs(),
                playback.left_s(newest),
                playback.left_s(Some(playback.audio_until_us())),
                state.audio.open_decisions(),
                ReplayCounts::read(&state).line()
            ));
        }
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
                skipped_frames: 9,
                ..ReplayCounts::default()
            },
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
            skipped_frames: 6,
            dropped_frames: 1,
            dropped_audio_samples: 2,
            dropped_audio_periods: 3,
            cursor_jumps: 4,
            timeout_decisions: 5,
        }
        .line();
        assert_eq!(
            line,
            "OOSST replay counts: skipped frames 6, dropped frames 1, \
             dropped audio samples 2, dropped audio periods 3, cursor jumps 4, \
             timeout decisions 5"
        );
    }
}
