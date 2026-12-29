//! The luma decode of the camera frames, one after the other or with
//! helper threads (NFR-PERF-018, docs/08 §9, docs/14 §3).
//!
//! The vision thread decodes each frame itself while it has the time. The
//! decode of a large MJPEG frame can take longer than the frame period of
//! the camera, for example 24 ms for 1920×1080 on a Raspberry Pi 4. Then
//! helper threads decode the next frames at the same time. The vision
//! thread gets the frames in their order in each case, so the tracker and
//! its results do not depend on the helper threads.

use super::luma::{decode_luma_into, FrameGeometry};
use super::RawFrame;
use crossbeam_queue::ArrayQueue;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::thread::Thread;
use std::time::{Duration, Instant};

/// A captured frame: when the capture thread read it, its number, and its
/// data.
pub(super) type Captured = (Instant, u64, RawFrame);

/// The most helper threads of one capture.
const MAX_HELPERS: usize = 3;
/// The helper threads start to decode when the time for a frame is more
/// than this part of the frame period and [`WAITING`] frames wait.
const BUSY: f64 = 0.8;
/// The frames that wait for the vision thread when it is too slow. The time
/// for a frame alone does not show it: a processor of a Raspberry Pi has a
/// low clock rate until its load is high.
const WAITING: usize = 2;
/// The vision thread decodes alone again below this part of the period.
const CALM: f64 = 0.5;
/// The weight of a new frame in the mean time for a frame.
const WEIGHT: f64 = 0.125;
/// The longest wait of a helper thread for a frame. A new frame and the end
/// of the capture wake it at once.
const HELPER_PARK: Duration = Duration::from_millis(200);

/// The problem of a frame that the driver marks as damaged.
const DRIVER_DAMAGE: &str = "The camera driver marked the frame as damaged";

/// A frame after its decode.
pub(super) struct Decoded {
    pub number: u64,
    pub frame: RawFrame,
    /// The luma plane. It has no use when the frame has a `problem`.
    pub luma: Vec<u8>,
    /// Why the station refuses the frame: the driver marks it as damaged,
    /// or the station cannot decode it (FR-CAP-004). `None` for a good frame.
    pub problem: Option<String>,
    /// The time of the decode, µs.
    pub decode_us: u64,
    /// The time from the read of the frame until the vision thread got it,
    /// without the decode, µs. It shows a stall also when no frame is lost
    /// (A10).
    pub waited_us: u64,
}

fn micros(time: Duration) -> u64 {
    u64::try_from(time.as_micros()).unwrap_or(u64::MAX)
}

/// The frame format of a capture. It does not change during the capture.
#[derive(Clone, Copy)]
pub(super) struct Format<'a> {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub fourcc: &'a str,
    pub period_us: i64,
}

fn decode(
    format: Format<'_>,
    y16_bits: u8,
    (read_at, number, frame): Captured,
    mut luma: Vec<u8>,
) -> (Instant, Decoded) {
    #[cfg(test)]
    assert_ne!(
        frame.bytes,
        super::pipeline::FAULT_FRAME,
        "a fault of the test"
    );
    let started = Instant::now();
    let geometry = FrameGeometry {
        width: format.width,
        height: format.height,
        stride: format.stride,
        fourcc: format.fourcc,
        y16_bits,
    };
    // A damaged frame gives a wrong disc, so it is not tracked.
    let problem = if frame.damaged {
        Some(DRIVER_DAMAGE.to_owned())
    } else {
        decode_luma_into(&frame.bytes, &geometry, &mut luma).err()
    };
    let decoded = Decoded {
        number,
        frame,
        luma,
        problem,
        decode_us: micros(started.elapsed()),
        waited_us: 0,
    };
    (read_at, decoded)
}

/// Gives a frame to the vision thread.
fn hand_over((read_at, decoded): (Instant, Decoded)) -> Decoded {
    Decoded {
        waited_us: micros(read_at.elapsed()).saturating_sub(decoded.decode_us),
        ..decoded
    }
}

/// A frame for a helper thread, with its place in the order.
struct Job {
    ticket: u64,
    captured: Captured,
    luma: Vec<u8>,
}

/// The queues between the vision thread and its helper threads (A4: no
/// locks). A queue is never full: the vision thread gives out at most
/// [`MAX_HELPERS`] + 1 frames.
pub(super) struct Shared {
    jobs: ArrayQueue<Job>,
    done: ArrayQueue<(u64, (Instant, Decoded))>,
    /// The vision thread ended, so the helper threads end too.
    ended: AtomicBool,
    vision: OnceLock<Thread>,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            jobs: ArrayQueue::new(MAX_HELPERS + 1),
            done: ArrayQueue::new(MAX_HELPERS + 1),
            ended: AtomicBool::new(false),
            vision: OnceLock::new(),
        }
    }

    /// The work of a helper thread until the vision thread ends.
    pub fn help(&self, format: Format<'_>) {
        while !self.ended.load(Ordering::Acquire) {
            let Some(job) = self.jobs.pop() else {
                std::thread::park_timeout(HELPER_PARK);
                continue;
            };
            // Only MJPEG frames come here, so the Y16 bit depth has no use.
            let decoded = decode(format, 0, job.captured, job.luma);
            let _ = self.done.push((job.ticket, decoded));
            if let Some(vision) = self.vision.get() {
                vision.unpark();
            }
        }
    }
}

/// The helper threads that a host with `processors` processors permits. The
/// vision thread uses one processor, and one stays free for the capture,
/// the sound and the session. With two processors, one helper thread and
/// the vision thread share them: the vision thread then only tracks.
fn helpers_for(processors: usize) -> usize {
    match processors {
        0 | 1 => 0,
        2 => 1,
        _ => (processors - 2).min(MAX_HELPERS),
    }
}

/// The decode side of the vision thread.
pub(super) struct Decoder<'a, S> {
    shared: &'a Shared,
    format: Format<'a>,
    /// Starts a helper thread with this number. `None` means that the
    /// system refused the thread.
    start_helper: S,
    helpers: Vec<Thread>,
    /// The number of helper threads that this host permits.
    allowed: usize,
    /// The frames at the helper threads in the order of the capture.
    /// `None` is a frame whose decode is not complete.
    ahead: VecDeque<Option<(Instant, Decoded)>>,
    /// The ticket of the first entry of `ahead`.
    first: u64,
    /// Buffers for the next frames (A4: no allocation for each frame).
    spare: Vec<Vec<u8>>,
    /// The mean time of the decode and the tracking of a frame, µs.
    mean_us: Option<f64>,
    parallel: bool,
}

impl<'a, S: FnMut(usize) -> Option<Thread>> Decoder<'a, S> {
    /// Call it on the vision thread: the helper threads wake this thread.
    /// `processors` is the number of processors of the host.
    pub fn new(shared: &'a Shared, format: Format<'a>, processors: usize, start_helper: S) -> Self {
        let _ = shared.vision.set(std::thread::current());
        // Uncompressed frames need no decode, only a copy of the luma.
        let allowed = if format.fourcc == "MJPG" && format.period_us > 0 {
            helpers_for(processors)
        } else {
            0
        };
        Self {
            shared,
            format,
            start_helper,
            helpers: Vec::new(),
            allowed,
            ahead: VecDeque::with_capacity(MAX_HELPERS + 1),
            first: 0,
            spare: Vec::with_capacity(MAX_HELPERS + 2),
            mean_us: None,
            parallel: false,
        }
    }

    /// The next frame in the order of the capture. `None` means that no
    /// frame is ready: the thread then waits until a frame or a helper
    /// thread wakes it.
    pub fn next(&mut self, captured: &ArrayQueue<Captured>, y16_bits: u8) -> Option<Decoded> {
        if !self.parallel && self.ahead.is_empty() {
            let item = captured.pop()?;
            let luma = self.spare.pop().unwrap_or_default();
            return Some(hand_over(decode(self.format, y16_bits, item, luma)));
        }
        // One frame more than the helper threads: a helper thread that is
        // ready gets its next frame without a wait for this thread.
        let mut given = false;
        while self.parallel && self.ahead.len() <= self.helpers.len() {
            let Some(item) = captured.pop() else { break };
            let job = Job {
                ticket: self.first + self.ahead.len() as u64,
                captured: item,
                luma: self.spare.pop().unwrap_or_default(),
            };
            let _ = self.shared.jobs.push(job);
            self.ahead.push_back(None);
            given = true;
        }
        if given {
            for helper in &self.helpers {
                helper.unpark();
            }
        }
        while let Some((ticket, decoded)) = self.shared.done.pop() {
            let place = usize::try_from(ticket - self.first).ok();
            if let Some(entry) = place.and_then(|place| self.ahead.get_mut(place)) {
                *entry = Some(decoded);
            }
        }
        if self.ahead.front()?.is_none() {
            return None;
        }
        self.first += 1;
        self.ahead.pop_front().flatten().map(hand_over)
    }

    /// True while frames are at the helper threads.
    pub fn has_frames(&self) -> bool {
        !self.ahead.is_empty()
    }

    /// The number of helper threads that decode now. 0 means that the
    /// vision thread decodes.
    pub fn helpers(&self) -> usize {
        if self.parallel {
            self.helpers.len()
        } else {
            0
        }
    }

    /// Takes back the luma buffer of a frame that nobody reads.
    pub fn give_back(&mut self, luma: Vec<u8>) {
        if self.spare.len() < self.spare.capacity() {
            self.spare.push(luma);
        }
    }

    /// Records the time for one frame (decode and tracking) and selects who
    /// decodes the next frames. `waiting` is the number of frames in the
    /// queue of the capture.
    pub fn record(&mut self, used_us: u64, waiting: usize) {
        let used = used_us as f64;
        let mean = self
            .mean_us
            .map_or(used, |mean| mean + WEIGHT * (used - mean));
        self.mean_us = Some(mean);
        let part = mean / self.format.period_us.max(1) as f64;
        if self.parallel {
            self.parallel = part > CALM;
        } else if part > BUSY && waiting >= WAITING && self.allowed > 0 {
            while self.helpers.len() < self.allowed {
                let Some(helper) = (self.start_helper)(self.helpers.len()) else {
                    self.allowed = self.helpers.len();
                    break;
                };
                self.helpers.push(helper);
            }
            self.parallel = !self.helpers.is_empty();
        }
    }
}

/// Ends the helper threads with the vision thread, also after a panic. The
/// capture waits for all its threads.
impl<S> Drop for Decoder<'_, S> {
    fn drop(&mut self) {
        self.shared.ended.store(true, Ordering::Release);
        for helper in &self.helpers {
            helper.unpark();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: u16 = 320;
    const HEIGHT: u16 = 240;

    /// Frame `number` as MJPEG. Each frame has another image.
    fn jpeg(number: u64) -> Vec<u8> {
        let plane: Vec<u8> = (0..usize::from(WIDTH) * usize::from(HEIGHT))
            .map(|i| (((i * 7 + i / 320 * 13) as u64 * (number % 11 + 1)) >> 3) as u8)
            .collect();
        let mut out = Vec::new();
        jpeg_encoder::Encoder::new(&mut out, 90)
            .encode(&plane, WIDTH, HEIGHT, jpeg_encoder::ColorType::Luma)
            .expect("JPEG");
        out
    }

    fn captured(number: u64) -> Captured {
        let mut bytes = jpeg(number);
        if number % 10 == 4 {
            bytes.truncate(bytes.len() / 2);
        }
        let frame = RawFrame {
            bytes,
            sequence: number as u32,
            stamp: None,
            exposure_us: None,
            arrived_at: Instant::now(),
            damaged: number % 10 == 7,
        };
        (Instant::now(), number, frame)
    }

    fn format(period_us: i64) -> Format<'static> {
        Format {
            width: u32::from(WIDTH),
            height: u32::from(HEIGHT),
            stride: 0,
            fourcc: "MJPG",
            period_us,
        }
    }

    /// The number, the state and the luma of `frames` frames, and the
    /// largest number of helper threads. The queue gets a new frame when it
    /// has space.
    fn run(frames: u64, processors: usize, period_us: i64) -> (Vec<(u64, bool, Vec<u8>)>, usize) {
        let shared = Shared::new();
        let queue = ArrayQueue::new(6);
        let format = format(period_us);
        let mut output = Vec::new();
        let mut most = 0;
        std::thread::scope(|scope| {
            let shared = &shared;
            let mut decoder = Decoder::new(shared, format, processors, |number| {
                let helper = std::thread::Builder::new()
                    .name(format!("cam-decode-{number}"))
                    .spawn_scoped(scope, move || shared.help(format))
                    .expect("helper");
                Some(helper.thread().clone())
            });
            let mut next = 0;
            while (output.len() as u64) < frames {
                while next < frames && !queue.is_full() {
                    let _ = queue.push(captured(next));
                    next += 1;
                }
                let Some(decoded) = decoder.next(&queue, 10) else {
                    std::thread::park_timeout(Duration::from_millis(20));
                    continue;
                };
                decoder.record(decoded.decode_us, queue.len());
                most = most.max(decoder.helpers());
                let good = decoded.problem.is_none();
                let luma = if good {
                    decoded.luma.clone()
                } else {
                    Vec::new()
                };
                output.push((decoded.number, good, luma));
                decoder.give_back(decoded.luma);
            }
            assert!(!decoder.has_frames());
        });
        (output, most)
    }

    /// NFR-PERF-018 "Same order and same frames": the frames of the helper
    /// threads are equal to the frames of the vision thread alone, also
    /// with damaged frames between them.
    #[test]
    fn nfr_perf_018_helper_threads_give_the_same_frames_in_the_same_order() {
        let (alone, none) = run(60, 1, 1);
        let (parallel, helpers) = run(60, 8, 1);
        assert_eq!((none, helpers), (0, MAX_HELPERS));
        let numbers: Vec<u64> = alone.iter().map(|(number, ..)| *number).collect();
        assert_eq!(numbers, (0..60).collect::<Vec<_>>());
        assert_eq!(alone.iter().filter(|(_, good, _)| !good).count(), 12);
        assert!(alone == parallel, "a frame is different");
    }

    /// A pause of the vision thread shows in the wait of the frames that the
    /// helper threads decoded in the pause (A10).
    #[test]
    fn nfr_perf_018_the_wait_of_a_frame_includes_a_pause_of_the_vision_thread() {
        const PAUSE: Duration = Duration::from_millis(80);
        let shared = Shared::new();
        let queue = ArrayQueue::new(6);
        let format = format(1);
        std::thread::scope(|scope| {
            let shared = &shared;
            let mut decoder = Decoder::new(shared, format, 4, |_| {
                Some(scope.spawn(move || shared.help(format)).thread().clone())
            });
            decoder.record(1_000, WAITING);
            assert_eq!(decoder.helpers(), 2);
            for number in 0..3 {
                let _ = queue.push(captured(number));
            }
            // All three frames go to the helper threads at once.
            let mut waits = Vec::new();
            while waits.len() < 3 {
                let Some(decoded) = decoder.next(&queue, 10) else {
                    std::thread::park_timeout(Duration::from_millis(20));
                    continue;
                };
                assert!(queue.is_empty());
                waits.push(decoded.waited_us + decoded.decode_us);
                if waits.len() == 1 {
                    std::thread::sleep(PAUSE);
                }
            }
            let least = micros(PAUSE);
            assert!(waits[1] >= least && waits[2] >= least, "{waits:?}");
        });
    }

    /// NFR-PERF-018 "A small frame": the vision thread has the time, so no
    /// helper thread starts.
    #[test]
    fn nfr_perf_018_no_helper_thread_while_the_vision_thread_has_time() {
        let (frames, helpers) = run(20, 8, 10_000_000);
        assert_eq!((frames.len(), helpers), (20, 0));
    }

    /// The vision thread decodes alone again when a frame needs less time.
    #[test]
    fn nfr_perf_018_the_selection_has_two_limits() {
        let permitted = [1, 2, 3, 4, 5, 6, 22].map(helpers_for);
        assert_eq!(permitted, [0, 1, 1, 2, 3, 3, 3]);
        let shared = Shared::new();
        let here = std::thread::current();
        let mut decoder = Decoder::new(&shared, format(1_000), 4, |_| Some(here.clone()));
        decoder.record(790, 6);
        assert_eq!(decoder.helpers(), 0);
        for _ in 0..20 {
            decoder.record(900, 1);
        }
        assert_eq!(decoder.helpers(), 0, "no frame waits too long");
        decoder.record(900, 2);
        assert_eq!(decoder.helpers(), 2, "one processor stays free");
        for _ in 0..40 {
            decoder.record(550, 0);
        }
        assert_eq!(decoder.helpers(), 2);
        for _ in 0..20 {
            decoder.record(450, 0);
        }
        assert_eq!(decoder.helpers(), 0);
        // The system refuses the threads: the vision thread continues alone.
        let mut refused = Decoder::new(&shared, format(1_000), 8, |_| None);
        refused.record(5_000, 6);
        assert_eq!(refused.helpers(), 0);
        // An uncompressed frame needs no decode.
        let grey = Format {
            fourcc: "GREY",
            ..format(1_000)
        };
        let mut grey = Decoder::new(&shared, grey, 8, |_| Some(here.clone()));
        grey.record(5_000, 6);
        assert_eq!(grey.helpers(), 0);
    }
}
