//! The counters of the capture loop with a scripted source (FR-CAP-003, A10).

use super::platform::stream_preview;
use super::preview::PreviewLimits;
use super::{CameraSettingsStore, FrameSource, RawFrame, SourceFormat};
use crate::device_link::LinkStatus;
use serde_json::Value;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

const ID: &str = "synthetic-audio-camera";

/// A source that gives one GREY frame for each sequence number, then the
/// loss of the device.
struct Scripted {
    format: SourceFormat,
    sequences: std::vec::IntoIter<u32>,
    /// The time before each frame.
    pause: Duration,
    /// Only a frame number that is a multiple of this number has the pause
    /// before it, so the frames come in groups.
    group: u32,
    /// The numbers of the frames that the driver marks as damaged.
    damaged: Vec<u32>,
    /// Each frame from this number on stops its thread with a panic. On a
    /// computer with a high load, the pipeline can drop some of them.
    fault: Option<u32>,
    /// The end of the script is a panic of the source.
    panics: bool,
    /// The source waits for the pipeline, as the dataset camera.
    lossless: bool,
    /// The bytes of each frame.
    image: Vec<u8>,
    /// The name of the thread that read the last frame.
    reader: std::sync::Arc<std::sync::Mutex<String>>,
}

impl Scripted {
    fn new(width: u32, height: u32, sequences: Vec<u32>, pause: Duration) -> Box<Self> {
        Box::new(Self {
            format: SourceFormat {
                width,
                height,
                stride: width,
                fourcc: "GREY".to_owned(),
                period_us: 10_000,
            },
            sequences: sequences.into_iter(),
            pause,
            group: 1,
            damaged: Vec::new(),
            fault: None,
            panics: false,
            lossless: false,
            image: vec![128; (width * height) as usize],
            reader: std::sync::Arc::default(),
        })
    }
}

impl FrameSource for Scripted {
    fn format(&self) -> &SourceFormat {
        &self.format
    }

    fn next_frame(&mut self) -> Result<RawFrame, String> {
        let first = |sequence: &u32| sequence.is_multiple_of(self.group);
        if self.sequences.as_slice().first().is_none_or(first) {
            std::thread::sleep(self.pause);
        }
        let thread = std::thread::current();
        *self.reader.lock().expect("reader") = thread.name().unwrap_or("").to_owned();
        let sequence = self.sequences.next();
        assert!(sequence.is_some() || !self.panics, "a fault of the source");
        let sequence = sequence.ok_or("end of the script")?;
        let bytes = if self.fault.is_some_and(|first| sequence >= first) {
            super::pipeline::FAULT_FRAME.to_vec()
        } else {
            self.image.clone()
        };
        Ok(RawFrame {
            bytes,
            sequence,
            stamp: None,
            exposure_us: Some(1_000),
            arrived_at: Instant::now(),
            damaged: self.damaged.contains(&sequence),
        })
    }

    fn driver_origin_us(&self, _origin: Instant) -> Option<i64> {
        None
    }

    fn lossless(&self) -> bool {
        self.lossless
    }
}

/// Runs the pipeline to the end of the script and gives its counters.
fn run(source: Box<Scripted>) -> Value {
    run_store(source).performance_for(ID).expect("performance")
}

/// Runs the pipeline to the end of the script and gives its store.
fn run_store(source: Box<Scripted>) -> CameraSettingsStore {
    let settings = CameraSettingsStore::with_test_frames(&[]);
    // The store of the test has a running capture; end it first.
    settings.finish_test_capture(ID);
    settings.set_test_source(source);
    let (frames, _reader) = tokio::sync::mpsc::channel(2);
    let error = stream_preview(ID, &settings, frames, PreviewLimits::default())
        .expect_err("the script ends");
    assert_eq!(error, "end of the script");
    settings
}

fn count(doc: &Value, key: &str) -> u64 {
    doc[key].as_u64().unwrap_or_else(|| panic!("{key}: {doc}"))
}

/// FR-CAP-003 "Gaps of the driver": each missing sequence number is one
/// driver gap. A repeated number, a step back (a restart of the driver) and
/// the wrap of the 32-bit counter are no gaps.
#[test]
fn fr_cap_003_missing_sequence_numbers_are_driver_gaps() {
    let pause = Duration::from_millis(5);
    let doc = run(Scripted::new(
        32,
        32,
        vec![7, 8, 10, 11, 15, 15, 2, 3],
        pause,
    ));
    assert_eq!(count(&doc, "driver_gaps"), 1 + 3);
    assert_eq!(count(&doc, "captured"), 8);
    let wrap = vec![u32::MAX - 1, u32::MAX, 0, 1, 3];
    let doc = run(Scripted::new(32, 32, wrap, pause));
    assert_eq!(count(&doc, "driver_gaps"), 1);
}

/// FR-CAP-003 "A vision thread that is too slow", A4, A10: the capture
/// thread does not wait, and each frame is processed or counted as a drop.
#[test]
fn fr_cap_003_each_frame_is_processed_or_counted_as_a_pipeline_drop() {
    let frames = 400;
    let doc = run(Scripted::new(
        1280,
        960,
        (0..frames).collect(),
        Duration::ZERO,
    ));
    let (captured, processed, drops) = (
        count(&doc, "captured"),
        count(&doc, "processed"),
        count(&doc, "pipeline_drops"),
    );
    assert_eq!(captured, u64::from(frames));
    assert!(drops > 0, "{doc}");
    assert_eq!(processed + drops, captured, "{doc}");
    assert_eq!(count(&doc, "driver_gaps"), 0);
}

/// FR-CAP-016 "A slow computer": the diagnostics tell the part of the frames
/// that the vision thread did not process, and the warning ends when the
/// capture ends.
#[test]
fn fr_cap_016_the_diagnostics_tell_that_the_computer_is_too_slow() {
    let counters = super::PipelineCounters::default();
    let overload = || counters.snapshot(95.0)["overload"].clone();
    let mut meter = super::read_loop::Overload::new(ID);
    let scale = |calibrated: bool| {
        let hints = oosst_core::vision::ScaleHints {
            px_per_mm: calibrated.then_some(2.0),
            ..Default::default()
        };
        counters
            .tracker_scale
            .store(Some(std::sync::Arc::new(hints)));
    };
    // The search without a calibrated scale needs more time than a session.
    scale(false);
    for i in -1_000..0 {
        meter.push(&counters, i * 10_000, i % 2 == 0);
    }
    assert!(overload().is_null(), "no measurement without a scale");
    scale(true);
    // 100 fps, and the queue is full for 4 of 10 frames.
    for i in 0..500 {
        meter.push(&counters, i * 10_000, i % 10 < 4);
    }
    assert!(overload().is_null(), "the measurement needs 5 s");
    meter.push(&counters, 5_000_000, false);
    let warning = serde_json::json!({"frames": 500, "dropped": 200, "pct": 40.0, "warn": true});
    assert_eq!(overload(), warning);
    // A lower rate: the computer processes each frame.
    for i in 501..=1_000 {
        meter.push(&counters, i * 10_000, false);
    }
    assert_eq!(overload()["warn"], false);
    counters.elapsed_us.store(1, Ordering::Release);
    assert!(overload().is_null());
    // The user starts a new calibration.
    counters.elapsed_us.store(0, Ordering::Release);
    assert!(!overload().is_null());
    scale(false);
    meter.push(&counters, 10_010_000, false);
    assert!(overload().is_null());
}

/// FR-CAP-004 "Damaged frames", A10: a frame that the driver marks as
/// damaged is counted and not processed.
#[test]
fn fr_cap_004_a_frame_that_the_driver_marks_as_damaged_is_counted_and_not_processed() {
    // 40 ms between the frames: on a loaded host a full queue dropped a
    // damaged frame before the vision thread could count it.
    let mut source = Scripted::new(32, 32, (0..10).collect(), Duration::from_millis(40));
    source.damaged = vec![3, 7];
    let doc = run(source);
    assert_eq!(count(&doc, "captured"), 10);
    assert_eq!(count(&doc, "decode_errors"), 2);
    assert_eq!(count(&doc, "processed"), 8);
    assert_eq!(count(&doc, "driver_gaps"), 0);
}

/// FR-CAP-003 "Frame numbers of the station", A10: the history keeps one
/// sample for each frame when the driver repeats a number and starts again.
#[test]
fn fr_cap_003_a_driver_that_starts_its_numbers_again_loses_no_sample() {
    let numbers = vec![500, 501, 501, 0, 1, 2, 3];
    let store = run_store(Scripted::new(32, 32, numbers, Duration::from_millis(5)));
    let doc = store.performance_for(ID).expect("performance");
    assert_eq!(count(&doc, "processed"), 7);
    assert_eq!(count(&doc, "driver_gaps"), 0);
    assert_eq!(count(&doc, "driver_sequence_anomalies"), 2);
    let performance = store.performance.read().expect("performance");
    let mut seqs: Vec<u64> = performance[ID]
        .history
        .iter()
        .filter_map(|slot| slot.load_full())
        .map(|sample| sample.sample.seq)
        .collect();
    seqs.sort_unstable();
    assert_eq!(seqs, (500..507).collect::<Vec<_>>());
}

/// FR-CAP-008 "Fault of the camera pipeline": a panic of the vision thread or
/// of the capture thread ends the capture with an error, and the next start
/// of the capture works.
#[test]
fn fr_cap_008_a_fault_of_the_pipeline_is_a_lost_camera_that_starts_again() {
    let settings = CameraSettingsStore::with_test_frames(&[]);
    settings.finish_test_capture(ID);
    let start = |source: Box<Scripted>| {
        settings.set_test_source(source);
        let (frames, _reader) = tokio::sync::mpsc::channel(2);
        let error = stream_preview(ID, &settings, frames, PreviewLimits::default())
            .expect_err("the capture ends");
        let doc = settings.performance_for(ID).expect("performance");
        (error, doc)
    };
    let pause = Duration::from_millis(5);
    // The fault ends the capture after the report of the panic. A busy Windows
    // computer needed 0.75 s for this report, so the frames are 20 ms apart.
    let between = Duration::from_millis(20);
    let mut vision = Scripted::new(32, 32, (0..1_000).collect(), between);
    vision.fault = Some(3);
    let mut capture = Scripted::new(32, 32, (0..5).collect(), pause);
    capture.panics = true;
    for source in [vision, capture] {
        let (error, doc) = start(source);
        assert_eq!(error, "The camera pipeline stopped after an internal error");
        assert_eq!(doc["running"], false, "{doc}");
        assert_eq!(doc["error"], error.as_str(), "{doc}");
        assert_eq!(settings.link.status(), LinkStatus::Lost);
        assert!(count(&doc, "captured") < 100, "{doc}");
        let ended = count(&doc, "processed") + count(&doc, "pipeline_drops");
        assert_eq!(ended, count(&doc, "captured"), "{doc}");
    }
    let (error, doc) = start(Scripted::new(32, 32, (0..5).collect(), pause));
    assert_eq!(error, "end of the script");
    assert_eq!(count(&doc, "processed"), 5);
}

/// FR-DET-009 "End of the capture": no frame comes after the last frame, so
/// the station classifies its sample without the look-ahead.
#[test]
fn fr_det_009_the_last_frame_of_a_capture_is_classified() {
    let (width, height) = (320_i32, 240_i32);
    let mut source = Scripted::new(320, 240, (0..12).collect(), Duration::from_millis(10));
    source.image = (0..width * height)
        .map(|index| {
            let (x, y) = (index % width - 160, index / width - 120);
            if x * x + y * y < 50 * 50 {
                30
            } else {
                200
            }
        })
        .collect();
    let store = run_store(source);
    let performance = store.performance.read().expect("performance");
    let last = performance[ID].history[11].load_full().expect("sample");
    assert_eq!(last.sample.seq, 11);
    assert!(last.sample.is_valid());
    assert!(performance[ID].held.load_full().is_none());
}

/// A source of MJPEG frames whose decode takes longer than the frame
/// period of its format. Five frames come at once, so frames wait. The
/// frame queue has space for six.
fn slow_decode(sequences: Vec<u32>) -> Box<Scripted> {
    let (width, height) = (640_u16, 480_u16);
    let pause = Duration::from_millis(80);
    let mut source = Scripted::new(u32::from(width), u32::from(height), sequences, pause);
    let plane: Vec<u8> = (0..640_u32 * 480)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect();
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, 90)
        .encode(&plane, width, height, jpeg_encoder::ColorType::Luma)
        .expect("JPEG");
    source.image = jpeg;
    source.format.fourcc = "MJPG".to_owned();
    source.format.period_us = 100;
    source.group = 5;
    source
}

/// A host with one processor has no helper thread.
fn assert_helpers(doc: &serde_json::Value) {
    let more = std::thread::available_parallelism().is_ok_and(|number| number.get() > 1);
    assert_eq!(count(doc, "decode_helpers") > 0, more, "{doc}");
}

/// NFR-PERF-018 "Capture with helper threads", A10: each frame has one
/// sample or one count, also the last frames of the capture.
#[test]
fn nfr_perf_018_a_capture_with_helper_threads_counts_each_frame() {
    let mut source = slow_decode((0..40).collect());
    source.damaged = vec![5, 20, 21];
    let store = run_store(source);
    let doc = store.performance_for(ID).expect("performance");
    assert_helpers(&doc);
    assert_eq!(count(&doc, "captured"), 40);
    let (drops, bad) = (count(&doc, "pipeline_drops"), count(&doc, "decode_errors"));
    assert_eq!(count(&doc, "processed") + drops + bad, 40, "{doc}");
    if drops == 0 {
        assert_eq!(bad, 3, "{doc}");
    }
}

/// NFR-PERF-018 "Fault of a helper thread" (FR-CAP-008): the capture ends
/// with an error, each frame is counted, and the next capture works.
#[test]
fn nfr_perf_018_fr_cap_008_a_fault_of_a_helper_thread_ends_the_capture() {
    let settings = CameraSettingsStore::with_test_frames(&[]);
    settings.finish_test_capture(ID);
    let start = |source: Box<Scripted>| {
        settings.set_test_source(source);
        let (frames, _reader) = tokio::sync::mpsc::channel(2);
        let error = stream_preview(ID, &settings, frames, PreviewLimits::default())
            .expect_err("the capture ends");
        (error, settings.performance_for(ID).expect("performance"))
    };
    let mut source = slow_decode((0..1_000).collect());
    source.fault = Some(12);
    let (error, doc) = start(source);
    assert_eq!(error, "The camera pipeline stopped after an internal error");
    assert_helpers(&doc);
    let ended = count(&doc, "processed") + count(&doc, "pipeline_drops");
    assert_eq!(ended, count(&doc, "captured"), "{doc}");
    let (error, _) = start(slow_decode((0..5).collect()));
    assert_eq!(error, "end of the script");
}

/// NFR-PERF-018 "1920×1080 on a Raspberry Pi 4": colour MJPEG frames of a
/// target with sensor noise for 20 s. `OOSST_DECODE_MODE` gives another
/// mode, for example `1280x720@120`. `OOSST_DECODE_NOISE` gives the noise of
/// the sensor in bits (4) and restart markers, so 6 makes frames of 1 MB as
/// a camera with a high gain sends them. `OOSST_DECODE_TARGET=0` gives an
/// image without a target, so each frame has a full-frame search
/// (FR-DET-015).
#[test]
#[ignore = "a load test for a Raspberry Pi 4: run with --release"]
fn nfr_perf_018_large_frames_lose_no_frame() {
    let mode = std::env::var("OOSST_DECODE_MODE").unwrap_or_else(|_| "1920x1080@60".to_owned());
    let numbers: Vec<u32> = mode
        .split(['x', '@'])
        .map(|part| part.parse().expect("WIDTHxHEIGHT@FPS"))
        .collect();
    let [width, height, fps] = numbers[..] else {
        panic!("{mode}");
    };
    let noise_bits = std::env::var("OOSST_DECODE_NOISE").ok();
    let restart = noise_bits.is_some();
    let noise_bits: u32 = noise_bits.map_or(4, |bits| bits.parse().expect("bits"));
    let target = std::env::var("OOSST_DECODE_TARGET").map_or(true, |value| value != "0");
    let mut noise = 1_u32;
    let rgb: Vec<u8> = (0..width * height)
        .flat_map(|i| {
            let x = f64::from(i % width) - f64::from(width) / 2.0;
            let y = f64::from(i / width) - f64::from(height) / 2.0;
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let radius = f64::from(height) / 5.0;
            let dark = target && x * x + y * y < radius * radius;
            let value = if dark { 30 } else { 180 } + (noise >> (32 - noise_bits)) as u8;
            [value; 3]
        })
        .collect();
    let mut jpeg = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut jpeg, 85);
    encoder.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_2_2);
    let size = (width as u16, height as u16);
    if restart {
        encoder.set_quality(90);
        encoder.set_restart_interval(size.0.div_ceil(16));
    }
    encoder
        .encode(&rgb, size.0, size.1, jpeg_encoder::ColorType::Rgb)
        .expect("JPEG");
    let frames = fps * 20;
    let mut source = Scripted::new(width, height, (0..frames).collect(), Duration::ZERO);
    source.pause = Duration::from_secs(1) / fps - Duration::from_micros(80);
    source.format.fourcc = "MJPG".to_owned();
    source.format.period_us = 1_000_000 / i64::from(fps);
    let bytes = jpeg.len();
    source.image = jpeg;
    let doc = run(source);
    println!(
        "{mode}, {bytes} bytes: {} helper threads {:.1} of {:.1} fps, \
         {} drops, frame time {} us, largest wait {} us",
        doc["decode_helpers"],
        doc["processing_fps"].as_f64().unwrap_or(0.0),
        doc["capture_fps"].as_f64().unwrap_or(0.0),
        doc["pipeline_drops"],
        doc["processing_mean_us"],
        doc["max_queue_wait_us"],
    );
    assert_eq!(count(&doc, "pipeline_drops"), 0, "{doc}");
    assert_eq!(count(&doc, "processed"), u64::from(frames), "{doc}");
}

/// NFR-PERF-011 "A session joins a preview": the capture of a preview client
/// runs on a `cam-capture` thread, which has the raised priority, and not on
/// the thread of the client. So the priority is right when a session joins.
#[test]
fn nfr_perf_011_the_capture_of_a_preview_has_its_own_thread() {
    let source = Scripted::new(32, 32, vec![1, 2, 3], Duration::ZERO);
    let reader = std::sync::Arc::clone(&source.reader);
    let doc = run(source);
    assert_eq!(count(&doc, "captured"), 3);
    assert_eq!(*reader.lock().expect("reader"), "cam-capture");
}

/// FR-CAP-008 "Two cameras", A4: a camera with a slow open does not hold
/// another camera, and no second open of the slow camera waits behind it.
#[test]
fn fr_cap_008_a_slow_open_does_not_hold_another_camera() {
    let settings = std::sync::Arc::new(CameraSettingsStore::with_test_frames(&[]));
    settings.finish_test_capture(ID);
    let slow = settings.capture_start("slow");
    let _opening = slow.lock().expect("lock");
    let call = Instant::now();
    super::ensure_session_capture("slow".to_owned(), std::sync::Arc::clone(&settings))
        .expect("the open runs");
    assert!(call.elapsed() < Duration::from_secs(1));
    assert!(settings.performance_for("slow").is_none());

    settings.set_test_source(Scripted::new(32, 32, vec![1, 2, 3], Duration::ZERO));
    let (frames, _reader) = tokio::sync::mpsc::channel(2);
    let error = stream_preview(ID, &settings, frames, PreviewLimits::default())
        .expect_err("the script ends");
    assert_eq!(error, "end of the script");
    let doc = settings.performance_for(ID).expect("performance");
    assert_eq!(count(&doc, "captured"), 3);
}

/// Runs a capture of the test camera in its own thread. The drop of the
/// receiver ends it, as a preview client that leaves.
fn capture(
    settings: &std::sync::Arc<CameraSettingsStore>,
    source: Box<Scripted>,
) -> (
    tokio::sync::mpsc::Receiver<Result<Vec<u8>, String>>,
    std::thread::JoinHandle<()>,
) {
    settings.set_test_source(source);
    let (frames, reader) = tokio::sync::mpsc::channel(2);
    let store = std::sync::Arc::clone(settings);
    let thread = std::thread::Builder::new()
        .name("test-capture".to_owned())
        .spawn(move || {
            let _ = stream_preview(ID, &store, frames, PreviewLimits::default());
        })
        .expect("thread");
    let started = Instant::now();
    while settings
        .performance_for(ID)
        .is_none_or(|doc| doc["running"] == false || doc["captured"].as_u64() < Some(2))
    {
        assert!(started.elapsed() < Duration::from_secs(10), "no frame");
        std::thread::sleep(Duration::from_millis(2));
    }
    (reader, thread)
}

/// FR-CAP-008 "Change of the selected camera": the camera link shows the
/// camera that is selected now, not the camera that was selected when its
/// capture started.
#[test]
fn fr_cap_008_the_link_shows_the_camera_that_is_selected_now() {
    let store = || {
        let settings = CameraSettingsStore::with_test_frames(&[]);
        settings.finish_test_capture(ID);
        std::sync::Arc::new(settings)
    };
    let endless = || Scripted::new(32, 32, (0..100_000).collect(), Duration::from_millis(5));
    let link = |settings: &CameraSettingsStore| {
        let link = settings.link.snapshot();
        (link.status, link.device_id)
    };
    let of = |status, id: &str| (status, Some(id.to_owned()));

    // Another camera becomes the selected one while the first one runs. The
    // end of the first capture does not change the link of the new camera.
    let settings = store();
    let (reader, thread) = capture(&settings, endless());
    assert_eq!(link(&settings), of(LinkStatus::Connected, ID));
    settings.save_device("other", None).expect("selection");
    assert_eq!(settings.link.status(), LinkStatus::Idle);
    settings.link.connected("other");
    drop(reader);
    thread.join().expect("capture");
    assert_eq!(link(&settings), of(LinkStatus::Connected, "other"));

    // A running preview of another camera: the selection of this camera
    // shows it, and its loss shows too.
    let settings = store();
    settings.save_device("other", None).expect("selection");
    let short = Scripted::new(32, 32, (0..40).collect(), Duration::from_millis(10));
    let (_reader, thread) = capture(&settings, short);
    assert_eq!(settings.link.status(), LinkStatus::Idle);
    settings.save_device(ID, None).expect("selection");
    assert_eq!(link(&settings), of(LinkStatus::Connected, ID));
    thread.join().expect("capture");
    assert_eq!(link(&settings), of(LinkStatus::Lost, ID));
}

/// FR-CAP-002, NFR-PERF-011: a preview client that comes while a mode change
/// stops the capture of a session does not start the capture. Its thread has
/// no raised priority, so it waits for the thread of the session.
#[test]
fn fr_cap_002_a_new_preview_waits_for_the_session_after_a_mode_change() {
    let settings = CameraSettingsStore::with_test_frames(&[]);
    let counters = std::sync::Arc::clone(&settings.performance.read().expect("performance")[ID]);
    counters.session_capture.store(true, Ordering::Release);
    counters.reopen.store(true, Ordering::Release);
    settings.finish_test_capture(ID);
    let pause = Duration::from_millis(5);
    settings.set_test_source(Scripted::new(32, 32, (0..1_000).collect(), pause));
    let (frames, reader) = tokio::sync::mpsc::channel(2);
    std::thread::scope(|scope| {
        let client =
            scope.spawn(|| stream_preview(ID, &settings, frames, PreviewLimits::default()));
        std::thread::sleep(Duration::from_millis(300));
        let doc = settings.performance_for(ID).expect("performance");
        // The client leaves.
        drop(reader);
        assert_eq!(client.join().expect("client"), Ok(()));
        assert_eq!(doc["running"], false, "{doc}");
    });
}

/// FR-COACH-002 "Preview of an MJPEG camera": a client that shares the running
/// capture gets each MJPEG frame at most once and as the camera sent it. A
/// client with a smaller width limit gets a smaller JPEG.
#[test]
fn fr_coach_002_a_shared_preview_sends_the_mjpeg_frame_of_the_camera() {
    let (width, height) = (320_u32, 240_u32);
    let settings = std::sync::Arc::new(CameraSettingsStore::with_test_frames(&[]));
    settings.finish_test_capture(ID);
    let mut source = Scripted::new(
        width,
        height,
        (0..1_000).collect(),
        Duration::from_millis(60),
    );
    source.format.fourcc = "MJPG".to_owned();
    let luma: Vec<u8> = (0..width * height).map(|i| (i % width) as u8).collect();
    let jpeg = super::jpeg::encode_luma_jpeg(&luma, width, height, 90).expect("jpeg");
    source.image = jpeg.clone();
    settings.set_test_source(source);
    super::ensure_session_capture(ID.to_owned(), std::sync::Arc::clone(&settings))
        .expect("session capture");

    let preview = |max_width: u32, count: usize| {
        let (frames, mut reader) = tokio::sync::mpsc::channel(64);
        let store = std::sync::Arc::clone(&settings);
        let limits = PreviewLimits {
            max_width,
            ..PreviewLimits::default()
        };
        let before = count_captured(&settings);
        let client = std::thread::Builder::new()
            .name("test-preview".to_owned())
            .spawn(move || stream_preview(ID, &store, frames, limits))
            .expect("thread");
        let got: Vec<Vec<u8>> = (0..count)
            .map_while(|_| reader.blocking_recv())
            .map(|frame| frame.expect("jpeg"))
            .collect();
        let captured = count_captured(&settings) - before;
        drop(reader);
        client.join().expect("client").expect("end of the client");
        assert_eq!(got.len(), count);
        (got, captured)
    };
    let (full, captured) = preview(width, 8);
    assert!(full.iter().all(|frame| *frame == jpeg));
    assert!(captured >= 7, "8 frames of {captured}");
    let (small, _) = preview(width / 2, 1);
    let small = image::load_from_memory(&small[0]).expect("image");
    assert_eq!((small.width(), small.height()), (width / 2, height / 2));

    // A client that does not read misses frames of the preview. They have
    // their own counter, because the camera lost no frame (A10).
    let (frames, reader) = tokio::sync::mpsc::channel(1);
    let store = std::sync::Arc::clone(&settings);
    let slow = std::thread::Builder::new()
        .name("test-slow".to_owned())
        .spawn(move || stream_preview(ID, &store, frames, PreviewLimits::default()))
        .expect("thread");
    let doc = || settings.performance_for(ID).expect("performance");
    let started = Instant::now();
    while count(&doc(), "preview_skipped") < 3 {
        assert!(started.elapsed() < Duration::from_secs(10), "{}", doc());
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(reader);
    slow.join().expect("client").expect("end of the client");
    let doc = doc();
    let drops = ["pipeline_drops", "backpressure_drops", "preview_errors"];
    assert_eq!(drops.map(|key| count(&doc, key)), [0; 3], "{doc}");
    settings.stop_other_session_captures("no camera");
}

fn count_captured(settings: &CameraSettingsStore) -> u64 {
    count(
        &settings.performance_for(ID).expect("performance"),
        "captured",
    )
}

/// FR-DATA-009 "Replay with a slow input loop": the input loop of a replay
/// can wait longer than the history ring holds, for example for a slow
/// disk. The vision thread then waits, and the session gets each sample.
#[test]
fn fr_data_009_a_replay_waits_for_the_input_loop() {
    const FRAMES: u32 = 1_500;
    let settings = CameraSettingsStore::with_test_frames(&[]);
    settings.finish_test_capture(ID);
    let settings = std::sync::Arc::new(settings);
    let mut source = Scripted::new(32, 32, (0..FRAMES).collect(), Duration::ZERO);
    source.lossless = true;
    settings.set_test_source(source);
    super::ensure_session_capture(ID.to_owned(), std::sync::Arc::clone(&settings))
        .expect("the capture starts");
    let counters = std::sync::Arc::clone(&settings.performance.read().expect("performance")[ID]);
    let released = || counters.released_end.load(Ordering::Acquire);
    let (mut last, mut numbers) = (None, Vec::new());
    let started = Instant::now();
    while numbers.len() < FRAMES as usize && started.elapsed() < Duration::from_secs(30) {
        // The input loop reads only when the vision thread stands still.
        let mut end = 0;
        while end == 0 || end != released() {
            end = released();
            std::thread::sleep(Duration::from_millis(30));
        }
        let aims = settings.live_aims_since(ID, "issf_10m_air_pistol", last, None);
        last = aims.latest;
        numbers.extend(aims.samples.iter().map(|sample| sample.sample.seq));
    }
    assert_eq!(counters.forward_overruns.load(Ordering::Relaxed), 0);
    assert_eq!(numbers, (0..u64::from(FRAMES)).collect::<Vec<_>>());
}

/// FR-DATA-009: when the session ends, nobody reads the samples, and a
/// preview of the same capture goes on.
#[test]
fn fr_data_009_only_a_session_makes_the_vision_thread_wait() {
    let counters = super::PipelineCounters::default();
    counters.released_end.store(256, Ordering::Release);
    assert!(!counters.reader_is_late());
    counters.session_capture.store(true, Ordering::Release);
    assert!(counters.reader_is_late());
    counters.forwarded_end.store(1, Ordering::Release);
    assert!(!counters.reader_is_late());
}
