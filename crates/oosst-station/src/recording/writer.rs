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
    samples: ArrayQueue<f32>,
    pub dropped_frames: AtomicU64,
    pub dropped_samples: AtomicU64,
    /// Sample index of the first sample and the sample rate.
    audio_first: OnceLock<(u64, u32)>,
    /// Session time of the first sample. The worker maps it again every
    /// 0.1 s, so the value follows the converged audio clock model.
    audio_start_us: AtomicI64,
    audio_count: AtomicU64,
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
    pub fn push_frame(&self, origin: Instant, record: FrameRecord) {
        let t_us = record.t_us;
        if let Some(window) = &self.window {
            if self.frames_done.load(Ordering::Acquire) || window.before(origin, t_us) {
                return;
            }
        }
        if !self.take_bytes(record.bytes.len()) {
            return;
        }
        self.frames_origin.get_or_init(|| origin);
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
    pub fn push_sample(&self, value: f32, index: u64, rate: u32, map: impl Fn(u64) -> i64) {
        if let Some(window) = &self.window {
            if self.audio_done.load(Ordering::Acquire)
                || (self.audio_first.get().is_none() && map(index) < window.audio_start_us)
            {
                return;
            }
        }
        let (first, rate) = *self.audio_first.get_or_init(|| (index, rate));
        let count = self.audio_count.load(Ordering::Relaxed);
        if count.is_multiple_of(u64::from(rate / 10).max(1)) {
            self.audio_start_us.store(map(first), Ordering::Relaxed);
        }
        if self.put(&self.samples, value) {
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
            let Some(sample) = tap.samples.pop() else {
                break;
            };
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

    /// A window of `ms` that starts now, with audio time 0 at the start.
    fn window(ms: u64) -> Window {
        Window {
            start: Instant::now(),
            audio_start_us: 0,
            duration: Duration::from_millis(ms),
        }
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

    /// FR-DATA-009 (design D3 of `lossless-record-simulator`): a lossless
    /// tap with a slow writer loses no frame and no sample, keeps the
    /// order and counts the waits.
    #[test]
    fn fr_data_009_lossless_tap_with_a_slow_writer_loses_no_data() {
        let tap = std::sync::Arc::new(RecorderTap::lossless(window(3_600_000)));
        let frames = FRAME_QUEUE as u64 + 40;
        let samples = SAMPLE_QUEUE as u64 + 4_000;
        // The vision worker and the audio worker push at the same time.
        let frame_producer = {
            let tap = std::sync::Arc::clone(&tap);
            std::thread::Builder::new()
                .name("test-frames".to_owned())
                .spawn(move || {
                    let origin = Instant::now();
                    for seq in 0..frames {
                        tap.push_frame(origin, record(seq));
                    }
                })
                .expect("frame thread")
        };
        let sample_producer = {
            let tap = std::sync::Arc::clone(&tap);
            std::thread::Builder::new()
                .name("test-samples".to_owned())
                .spawn(move || {
                    for index in 0..samples {
                        tap.push_sample(index as f32, index, 48_000, |_| 0);
                    }
                })
                .expect("sample thread")
        };
        // The writer is late: it starts after both queues are full. A loaded
        // computer can need some time to fill them. The producers then get
        // 100 ms more to wait in their next push.
        let deadline = Instant::now() + Duration::from_secs(30);
        while !(tap.frames.is_full() && tap.samples.is_full()) {
            assert!(Instant::now() < deadline, "the queues are not full");
            std::thread::sleep(Duration::from_millis(1));
        }
        std::thread::sleep(Duration::from_millis(100));
        let (mut seqs, mut values) = (Vec::new(), Vec::new());
        while seqs.len() < frames as usize || values.len() < samples as usize {
            while let Some(frame) = tap.frames.pop() {
                seqs.push(frame.seq);
            }
            while let Some(value) = tap.samples.pop() {
                values.push(value);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        frame_producer.join().expect("frame thread");
        sample_producer.join().expect("sample thread");
        assert_eq!(seqs, (0..frames).collect::<Vec<_>>());
        assert!(values.iter().enumerate().all(|(k, &v)| v == k as f32));
        assert_eq!(tap.dropped_frames.load(Ordering::Relaxed), 0);
        assert_eq!(tap.dropped_samples.load(Ordering::Relaxed), 0);
        assert!(
            tap.waits.load(Ordering::Relaxed) >= 2,
            "a frame and a sample waited"
        );
    }

    /// FR-DATA-009, A4: a normal tap never waits. It drops the oldest
    /// entry and counts it, and it counts no wait.
    #[test]
    fn fr_data_009_normal_tap_drops_the_oldest_and_does_not_wait() {
        let tap = RecorderTap::default();
        assert!(tap.window.is_none());
        let started = Instant::now();
        for seq in 0..(FRAME_QUEUE as u64 + 5) {
            tap.push_frame(started, record(seq));
        }
        assert!(started.elapsed() < Duration::from_millis(500));
        assert_eq!(tap.dropped_frames.load(Ordering::Relaxed), 5);
        assert_eq!(tap.waits.load(Ordering::Relaxed), 0);
    }

    /// FR-DATA-009 (design D3): a stop of the writer ends the wait of a
    /// lossless push, so a stop cannot hang. The push then drops the
    /// oldest entry and counts it (A10).
    #[test]
    fn fr_data_009_close_ends_a_lossless_wait() {
        let tap = std::sync::Arc::new(RecorderTap::lossless(window(3_600_000)));
        let origin = Instant::now();
        for seq in 0..FRAME_QUEUE as u64 {
            tap.push_frame(origin, record(seq));
        }
        let done = std::sync::Arc::new(AtomicBool::new(false));
        let pusher = {
            let (tap, done) = (std::sync::Arc::clone(&tap), std::sync::Arc::clone(&done));
            std::thread::Builder::new()
                .name("test-pusher".to_owned())
                .spawn(move || {
                    tap.push_frame(origin, record(FRAME_QUEUE as u64));
                    done.store(true, Ordering::Release);
                })
                .expect("pusher thread")
        };
        std::thread::sleep(Duration::from_millis(50));
        assert!(!done.load(Ordering::Acquire), "the push waits for space");
        tap.close();
        pusher.join().expect("pusher");
        assert!(done.load(Ordering::Acquire));
        assert_eq!(tap.dropped_frames.load(Ordering::Relaxed), 1);
    }

    /// FR-DATA-009 (design D8): a lossless tap takes the same time window of
    /// both streams. The items before the start and after the end are not in
    /// the recording, also when they are in the pipeline.
    #[test]
    fn fr_data_009_lossless_tap_takes_one_time_window() {
        let origin = Instant::now();
        let tap = RecorderTap::lossless(Window {
            start: origin + Duration::from_micros(45_000),
            audio_start_us: 45_000,
            duration: Duration::from_millis(100),
        });
        // The audio thread is late: the frames come first.
        for seq in 0..40 {
            assert!(!tap.complete());
            tap.push_frame(origin, record(seq));
        }
        for index in 0..20_000 {
            tap.push_sample(0.0, index, 48_000, |index| {
                index as i64 * 1_000_000 / 48_000
            });
        }
        assert!(tap.complete());
        let times: Vec<i64> = std::iter::from_fn(|| tap.frames.pop())
            .map(|frame| frame.t_us)
            .collect();
        assert_eq!(times.first(), Some(&50_000));
        assert_eq!(times.last(), Some(&150_000));
        // 100 ms of audio from the first sample at or after 45 ms.
        assert_eq!(tap.samples.len(), 4_800);
        assert_eq!(tap.audio_origin(), Some((45_000, 48_000)));
        // A frame time before the pipeline start is before the window.
        let window = window(100);
        assert!(window.before(window.start, -1));
        assert!(!window.before(window.start + Duration::from_millis(5), -5_000));
        assert_eq!(
            safety_limit(Duration::from_secs(15)),
            Duration::from_secs(180)
        );
    }

    /// FR-DATA-009 (design D8): the writer of a lossless recording stops on
    /// the data, also before the duration on the wall clock. A recording
    /// that does not reach the end before the safety limit is not
    /// complete, and the manifest names the reason.
    #[test]
    fn fr_data_009_lossless_writer_stops_on_the_data_or_the_safety_limit() {
        let base = Instant::now();
        let session_of = move |at: Instant| {
            i64::try_from(at.saturating_duration_since(base).as_micros()).unwrap_or(i64::MAX)
        };
        let run = |frames: u64, limit: Duration| {
            let folder =
                std::env::temp_dir().join(format!("oosst-record-{}", uuid::Uuid::now_v7()));
            let tap = RecorderTap::lossless(Window {
                start: base,
                audio_start_us: 0,
                duration: Duration::from_millis(300),
            });
            for seq in 0..frames {
                tap.push_frame(base, record(seq));
            }
            for index in 0..48_000 {
                tap.push_sample(0.0, index, 48_000, |_| 0);
            }
            let started = Instant::now();
            let manifest = write_dataset_until(
                &tap,
                &folder,
                Duration::from_millis(300),
                limit,
                &RecordingInfo::default(),
                |us| us,
                session_of,
            )
            .expect("dataset");
            let elapsed = started.elapsed();
            let _ = std::fs::remove_dir_all(&folder);
            assert!(
                tap.closed.load(Ordering::Acquire),
                "the writer closes the tap"
            );
            (manifest, elapsed)
        };
        // The frames reach 1 s and the audio 1 s: past the end of the
        // 300 ms window, so the writer does not wait for the wall clock.
        // The dataset has only the frames of the window.
        let (manifest, elapsed) = run(101, Duration::from_secs(30));
        assert!(elapsed < Duration::from_millis(250), "{elapsed:?}");
        assert!(manifest.complete);
        assert_eq!(manifest.frames, 31);
        assert_eq!(manifest.notes, "");
        // The frames end at 50 ms: the safety limit ends the recording.
        let (manifest, elapsed) = run(6, Duration::from_millis(400));
        assert!(elapsed >= Duration::from_millis(400), "{elapsed:?}");
        assert!(!manifest.complete);
        assert_eq!(manifest.frames, 6);
        assert_eq!(manifest.notes, SAFETY_LIMIT_REASON);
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
