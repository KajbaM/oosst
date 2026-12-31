//! The recorder tap and the dataset writer of `record-raw` (FR-DATA-009,
//! docs/19 §3.2).
//!
//! The camera vision worker and the audio DSP worker push copies into a
//! [`RecorderTap`]: bounded queues that drop the oldest entry and count it
//! (A4, A10). They never wait for the writer. A writer thread drains the
//! queues, streams the frames into `frames.raw.zst` and keeps the samples
//! for `audio.flac`.
//!
//! A recording of the simulated devices (`record-raw --simulate`) is
//! lossless (design of `lossless-record-simulator`): its tap waits for the
//! writer instead of dropping, and it takes a fixed time window of both
//! streams, so the dataset does not depend on the CPU load. It is not a
//! real-time path (docs/14 §1, principle 3).

use crossbeam_queue::ArrayQueue;
use oosst_core::dataset::{FrameRecord, Manifest, MANIFEST_SCHEMA};
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Frames that the queue holds while the writer is late (about 2.5 s at 200 fps).
const FRAME_QUEUE: usize = 512;
/// Samples that the queue holds while the writer is late (4 s at 48 kHz).
const SAMPLE_QUEUE: usize = 48_000 * 4;

/// The manifest `notes` of a lossless recording that the safety limit
/// ended (FR-DATA-009, design D4 of `lossless-record-simulator`).
pub const SAFETY_LIMIT_REASON: &str = "safety_limit";

/// The manifest `notes` of a recording that ended at its limit of bytes
/// (FR-DATA-011). It has each frame up to that time.
pub const SIZE_LIMIT_REASON: &str = "size_limit";

/// The wall-clock limit of a lossless recording: 10 × the duration plus
/// 30 s (FR-DATA-009).
pub fn safety_limit(duration: Duration) -> Duration {
    duration * 10 + Duration::from_secs(30)
}

/// The time window of a lossless recording (design D8 of
/// `lossless-record-simulator`): each stream starts with its first item at
/// or after the start and has the duration.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    /// The start for the frames.
    pub start: Instant,
    /// The same instant on the audio service clock, µs.
    pub audio_start_us: i64,
    pub duration: Duration,
}

impl Window {
    fn duration_us(&self) -> i64 {
        i64::try_from(self.duration.as_micros()).unwrap_or(i64::MAX)
    }

    /// True when the frame at `t_us` after `origin` is before the start.
    fn before(&self, origin: Instant, t_us: i64) -> bool {
        let offset = Duration::from_micros(t_us.unsigned_abs());
        if t_us >= 0 {
            origin + offset < self.start
        } else {
            origin < self.start + offset
        }
    }

    /// The samples of the duration at `rate`.
    fn samples(&self, rate: u32) -> u64 {
        let product = self.duration.as_micros() * u128::from(rate);
        u64::try_from(product.div_ceil(1_000_000)).unwrap_or(u64::MAX)
    }
}

/// The queues between the real-time workers and the writer.
pub struct RecorderTap {
    frames: ArrayQueue<FrameRecord>,
    /// Each sample with its position after the first sample.
    samples: ArrayQueue<(u64, f32)>,
    pub dropped_frames: AtomicU64,
    pub dropped_samples: AtomicU64,
    /// Sample index of the first sample and the sample rate.
    audio_first: OnceLock<(u64, u32)>,
    /// Session time of the first sample. The worker maps it again every
    /// 0.1 s, so the value follows the converged audio clock model.
    audio_start_us: AtomicI64,
    audio_count: AtomicU64,
    /// The index of the next sample when the input loses none.
    audio_next: AtomicU64,
    /// The instant of time 0 of the camera pipeline clock; the frame times
    /// count from it.
    frames_origin: OnceLock<Instant>,
    /// A lossless tap has a window. It waits for the writer instead of
    /// dropping the oldest entry (`record-raw --simulate`, FR-DATA-009).
    window: Option<Window>,
    /// The time of the first frame in the window, µs.
    first_frame_us: OnceLock<i64>,
    /// The frames and the audio of the window are complete.
    frames_done: AtomicBool,
    audio_done: AtomicBool,
    /// Set when the writer stops. It ends each wait of a lossless push.
    closed: AtomicBool,
    /// The most frame bytes that the tap takes (FR-DATA-011), or no limit.
    /// The frames in the queue are a part of them, so it limits the memory.
    limit_bytes: Option<u64>,
    taken_bytes: AtomicU64,
    /// A frame was more than `limit_bytes`: the tap takes no more frames.
    full: AtomicBool,
    /// Pushes of a lossless tap that waited for the writer (A10).
    pub waits: AtomicU64,
}

impl Default for RecorderTap {
    fn default() -> Self {
        Self {
            frames: ArrayQueue::new(FRAME_QUEUE),
            samples: ArrayQueue::new(SAMPLE_QUEUE),
            dropped_frames: AtomicU64::new(0),
            dropped_samples: AtomicU64::new(0),
            audio_first: OnceLock::new(),
            audio_start_us: AtomicI64::new(0),
            audio_count: AtomicU64::new(0),
            audio_next: AtomicU64::new(0),
            frames_origin: OnceLock::new(),
            window: None,
            first_frame_us: OnceLock::new(),
            frames_done: AtomicBool::new(false),
            audio_done: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            limit_bytes: None,
            taken_bytes: AtomicU64::new(0),
            full: AtomicBool::new(false),
            waits: AtomicU64::new(0),
        }
    }
}

impl RecorderTap {
    /// The tap of a lossless recording (`record-raw --simulate`,
    /// FR-DATA-009): a push waits for space in steps of 1 ms and counts the
    /// wait. It takes only the data of `window`. The writer ends when the
    /// window is complete.
    pub fn lossless(window: Window) -> Self {
        Self {
            window: Some(window),
            ..Self::default()
        }
    }

    /// A tap that takes at most `limit_bytes` of frames (FR-DATA-011). The
    /// recording ends at the first frame that does not fit.
    pub fn limited(limit_bytes: u64) -> Self {
        Self {
            limit_bytes: Some(limit_bytes),
            ..Self::default()
        }
    }

    /// True when the recording reached its limit of bytes.
    pub fn is_full(&self) -> bool {
        self.full.load(Ordering::Acquire)
    }

    /// Counts `bytes` of a frame. False when the tap takes no more frames.
    fn take_bytes(&self, bytes: usize) -> bool {
        let Some(limit) = self.limit_bytes else {
            return true;
        };
        if self.is_full() {
            return false;
        }
        let bytes = bytes as u64;
        let fits = self.taken_bytes.fetch_add(bytes, Ordering::Relaxed) + bytes <= limit;
        if !fits {
            self.full.store(true, Ordering::Release);
        }
        fits
    }

    /// Ends each wait of a lossless push. The writer calls it when it
    /// stops; a later push to a full queue drops the oldest entry.
    pub fn close(&self) {
        self.closed.store(true, Ordering::Release);
    }

    /// Puts `item` into `queue`. A normal tap drops the oldest entry when
    /// the queue is full. A lossless tap waits in steps of 1 ms until the
    /// writer makes space or closes the tap. Returns true when an entry was
    /// dropped.
    fn put<T>(&self, queue: &ArrayQueue<T>, item: T) -> bool {
        if self.window.is_none() {
            return queue.force_push(item).is_some();
        }
        let mut item = item;
        let mut waited = false;
        loop {
            match queue.push(item) {
                Ok(()) => {
                    if waited {
                        self.waits.fetch_add(1, Ordering::Relaxed);
                    }
                    return false;
                }
                Err(back) if self.closed.load(Ordering::Acquire) => {
                    return queue.force_push(back).is_some();
                }
                Err(back) => {
                    item = back;
                    waited = true;
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        }
    }

    /// Called by the vision worker with the origin of its frame clock.
    /// Never blocks, except for a lossless tap.
    ///
    /// A camera that comes back has a new clock origin. The time of the
    /// record then changes to the first origin.
    pub fn push_frame(&self, origin: Instant, mut record: FrameRecord) {
        let t_us = record.t_us;
        if let Some(window) = &self.window {
            if self.frames_done.load(Ordering::Acquire) || window.before(origin, t_us) {
                return;
            }
        }
        if !self.take_bytes(record.bytes.len()) {
            return;
        }
        let first = *self.frames_origin.get_or_init(|| origin);
        record.t_us += super::us_after(first, origin);
        if self.put(&self.frames, record) {
            self.dropped_frames.fetch_add(1, Ordering::Relaxed);
        }
        if let Some(window) = &self.window {
            let first = *self.first_frame_us.get_or_init(|| t_us);
            if t_us - first >= window.duration_us() {
                self.frames_done.store(true, Ordering::Release);
            }
        }
    }

    /// Called by the audio worker for each sample in order, with its index
    /// and the rate. `map` gives the audio service time of a sample index
    /// with the current clock model; it runs for the first sample every
    /// 0.1 s, and for each sample before the start of the window.
    /// Never blocks, except for a lossless tap.
    ///
    /// Samples that the input lost make a hole in the indexes. The tap
    /// counts them, and the writer puts silence there. An input that opens
    /// again starts at index 0 with a new clock model. The tap does not take
    /// its samples and counts them as lost.
    pub fn push_sample(&self, value: f32, index: u64, rate: u32, map: impl Fn(u64) -> i64) {
        if let Some(window) = &self.window {
            if self.audio_done.load(Ordering::Acquire)
                || (self.audio_first.get().is_none() && map(index) < window.audio_start_us)
            {
                return;
            }
        }
        let (first, rate) = *self.audio_first.get_or_init(|| (index, rate));
        let next = self.audio_next.load(Ordering::Relaxed);
        if index < next {
            self.audio_next.store(u64::MAX, Ordering::Relaxed);
            self.dropped_samples.fetch_add(1, Ordering::Relaxed);
            return;
        }
        if next > 0 {
            self.dropped_samples
                .fetch_add(index - next, Ordering::Relaxed);
        }
        self.audio_next.store(index + 1, Ordering::Relaxed);
        let count = self.audio_count.load(Ordering::Relaxed);
        if count.is_multiple_of(u64::from(rate / 10).max(1)) {
            self.audio_start_us.store(map(first), Ordering::Relaxed);
        }
        if self.put(&self.samples, (index - first, value)) {
            self.dropped_samples.fetch_add(1, Ordering::Relaxed);
        }
        self.audio_count.fetch_add(1, Ordering::Release);
        if self
            .window
            .is_some_and(|window| count + 1 >= window.samples(rate))
        {
            self.audio_done.store(true, Ordering::Release);
        }
    }

    /// Session time of the first sample and the rate, after the recording.
    pub fn audio_origin(&self) -> Option<(i64, u32)> {
        let (_, rate) = *self.audio_first.get()?;
        Some((self.audio_start_us.load(Ordering::Relaxed), rate))
    }

    /// True when the tap has the frames and the audio of its window
    /// (design D8 of `lossless-record-simulator`).
    fn complete(&self) -> bool {
        self.frames_done.load(Ordering::Acquire) && self.audio_done.load(Ordering::Acquire)
    }
}

/// Closes the tap when the writer stops, also on an error.
struct CloseOnDrop<'a>(&'a RecorderTap);

impl Drop for CloseOnDrop<'_> {
    fn drop(&mut self) {
        self.0.close();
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
    pub licence: String,
}

/// Drains the tap into `folder` for `duration`, then writes `audio.flac`
/// and `manifest.json`. Runs on a blocking thread; the caller installs the
/// tap before and removes it after. A lossless tap ends with its window, with
/// the [`safety_limit`] of the duration.
pub fn write_dataset(
    tap: &RecorderTap,
    folder: &Path,
    duration: Duration,
    info: &RecordingInfo,
    audio_to_session_us: impl Fn(i64) -> i64,
    instant_to_session_us: impl Fn(Instant) -> i64,
) -> Result<Manifest, String> {
    write_dataset_until(
        tap,
        folder,
        duration,
        safety_limit(duration),
        info,
        audio_to_session_us,
        instant_to_session_us,
    )
}

/// [`write_dataset`] with the safety limit `limit` of a lossless tap.
fn write_dataset_until(
    tap: &RecorderTap,
    folder: &Path,
    duration: Duration,
    limit: Duration,
    info: &RecordingInfo,
    audio_to_session_us: impl Fn(i64) -> i64,
    instant_to_session_us: impl Fn(Instant) -> i64,
) -> Result<Manifest, String> {
    let _close = CloseOnDrop(tap);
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
            let Some((position, sample)) = tap.samples.pop() else {
                break;
            };
            // Silence in place of lost samples: the later sounds keep their
            // times.
            let position = usize::try_from(position).unwrap_or(usize::MAX);
            samples.resize(position.max(samples.len()), 0.0);
            samples.push(sample);
        }
        Ok(())
    };
    let mut safety_stop = false;
    loop {
        if tap.window.is_some() {
            // A lossless recording ends when the window is complete (design
            // D8). The wall clock is only a safety limit.
            if tap.complete() {
                break;
            }
            if started.elapsed() > limit {
                safety_stop = true;
                break;
            }
        } else if started.elapsed() >= duration || tap.is_full() {
            break;
        }
        drain(&mut frames, &mut samples)?;
        std::thread::sleep(Duration::from_millis(20));
    }
    let recorded = if tap.is_full() {
        started.elapsed().min(duration)
    } else {
        duration
    };
    drain(&mut frames, &mut samples)?;
    let count = frames.finish()?;
    // The audio worker maps sample indexes to the audio service clock; the
    // frames use the session clock (A7).
    let (audio_epoch_us, audio_rate) = tap.audio_origin().unwrap_or((0, 48_000));
    let audio_start_us = audio_to_session_us(audio_epoch_us);
    let sample_count = samples.len();
    if samples.is_empty() {
        // A recording without a microphone: `replay` needs an audio file, and
        // it plays silence after the end of the file.
        samples.resize(audio_rate as usize / 10, 0.0);
    }
    crate::dataset_io::write_flac(&folder.join("audio.flac"), &samples, audio_rate)?;
    let dropped_frames = tap.dropped_frames.load(Ordering::Relaxed);
    let dropped_samples = tap.dropped_samples.load(Ordering::Relaxed);
    let manifest = Manifest {
        schema: MANIFEST_SCHEMA.to_owned(),
        station_version: env!("CARGO_PKG_VERSION").to_owned(),
        core_version: oosst_core::VERSION.to_owned(),
        created_utc: info.created_utc.clone(),
        duration_s: recorded.as_secs_f64(),
        camera: info.camera.clone(),
        audio: json!({"device": info.audio, "samples": sample_count}),
        target_id: info.target_id.clone(),
        calibration: info.calibration.clone(),
        audio_file: "audio.flac".to_owned(),
        audio_rate,
        audio_start_us,
        frames: count,
        dropped_frames,
        dropped_audio_periods: dropped_samples,
        complete: !safety_stop && dropped_frames == 0 && dropped_samples == 0 && count > 0,
        scenario: info.scenario.clone(),
        // The reason of an incomplete lossless recording (design D4). The
        // dataset format does not change (`oosst.dataset.v1`).
        notes: if safety_stop {
            SAFETY_LIMIT_REASON.to_owned()
        } else if tap.is_full() {
            SIZE_LIMIT_REASON.to_owned()
        } else {
            String::new()
        },
        licence: info.licence.clone(),
    };
    let text = serde_json::to_string_pretty(&manifest).map_err(|error| error.to_string())?;
    std::fs::write(folder.join("manifest.json"), text)
        .map_err(|error| format!("manifest.json: {error}"))?;
    Ok(manifest)
}

#[cfg(test)]
#[path = "writer_tests.rs"]
mod tests;
