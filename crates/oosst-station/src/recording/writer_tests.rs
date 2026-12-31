//! Tests of the raw recording (FR-DATA-009).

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
        while let Some((position, value)) = tap.samples.pop() {
            assert_eq!(position, values.len() as u64);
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
        let folder = std::env::temp_dir().join(format!("oosst-record-{}", uuid::Uuid::now_v7()));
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
                while !stop.load(Ordering::Relaxed) && started.elapsed() < Duration::from_secs(6) {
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
    let origin = Instant::now();
    for seq in 0..10 {
        tap.push_frame(origin, record(seq));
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
    let frames = crate::dataset_io::read_frames(&folder.join("frames.raw.zst")).expect("frames");
    assert_eq!(frames.len(), 10);
    // The frame times move to the session clock.
    assert_eq!(frames[9].t_us, record(9).t_us + 1_000);
    let (audio, rate) = crate::dataset_io::read_flac(&folder.join("audio.flac")).expect("audio");
    assert_eq!((audio.len(), rate), (4800, 48_000));
    let read: Manifest = serde_json::from_str(
        &std::fs::read_to_string(folder.join("manifest.json")).expect("manifest"),
    )
    .expect("parse");
    assert_eq!(read, manifest);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Writes the content of `tap` into a dataset and reads its audio.
fn written(tap: &RecorderTap) -> (Manifest, Vec<f32>, Vec<FrameRecord>) {
    let folder = std::env::temp_dir().join(format!("oosst-record-{}", uuid::Uuid::now_v7()));
    let info = RecordingInfo::default();
    let manifest = write_dataset(tap, &folder, Duration::ZERO, &info, |us| us, |_| 0);
    let audio = crate::dataset_io::read_flac(&folder.join("audio.flac"));
    let frames = crate::dataset_io::read_frames(&folder.join("frames.raw.zst"));
    let _ = std::fs::remove_dir_all(&folder);
    let frames = frames.expect("frames");
    (manifest.expect("dataset"), audio.expect("audio").0, frames)
}

/// FR-DATA-009 "Recording of an input that loses samples": the later
/// samples keep their places, and the dataset is not complete.
#[test]
fn fr_data_009_lost_samples_are_silence_and_the_later_sounds_keep_their_times() {
    let tap = RecorderTap::default();
    tap.push_frame(Instant::now(), record(0));
    for index in (100..200).chain(260..300) {
        tap.push_sample(0.5, index, 48_000, |index| index as i64);
    }
    let (manifest, audio, _) = written(&tap);
    assert_eq!(audio.len(), 200);
    assert!(audio[..100].iter().all(|&value| value > 0.4));
    assert!(audio[100..160].iter().all(|&value| value == 0.0));
    assert!(audio[160..].iter().all(|&value| value > 0.4));
    assert_eq!(
        (manifest.audio_start_us, manifest.dropped_audio_periods),
        (100, 60)
    );
    assert!(!manifest.complete);
}

/// FR-DATA-009: samples that the full queue lost are also silence.
#[test]
fn fr_data_009_samples_of_a_full_queue_do_not_move_the_audio() {
    let tap = RecorderTap::default();
    tap.push_frame(Instant::now(), record(0));
    for index in 0..(SAMPLE_QUEUE as u64 + 10) {
        tap.push_sample(0.5, index, 48_000, |index| index as i64);
    }
    let (manifest, audio, _) = written(&tap);
    assert_eq!(audio.len(), SAMPLE_QUEUE + 10);
    assert!(audio[..10].iter().all(|&value| value == 0.0));
    assert!(audio[10] > 0.4);
    assert_eq!(
        (manifest.audio_start_us, manifest.dropped_audio_periods),
        (0, 10)
    );
}

/// FR-DATA-009 "Recording of an input that comes back": the sample indexes
/// start at 0 again and have no place in the first stream.
#[test]
fn fr_data_009_an_audio_input_that_opens_again_does_not_change_the_audio() {
    let tap = RecorderTap::default();
    tap.push_frame(Instant::now(), record(0));
    for index in 50..4_850 {
        tap.push_sample(0.5, index, 48_000, |index| index as i64);
    }
    for index in 0..9_000 {
        tap.push_sample(-0.5, index, 48_000, |index| index as i64 + 1_000_000);
    }
    let (manifest, audio, _) = written(&tap);
    assert_eq!(audio.len(), 4_800);
    assert!(audio.iter().all(|&value| value > 0.4));
    assert_eq!(
        (manifest.audio_start_us, manifest.dropped_audio_periods),
        (50, 9_000)
    );
    assert!(!manifest.complete);
}

/// FR-DATA-009 "Recording of an input that comes back": the frame times
/// count from the new start of the camera, and the dataset has one clock.
#[test]
fn fr_data_009_a_camera_that_opens_again_keeps_the_clock_of_the_dataset() {
    let tap = RecorderTap::default();
    let origin = Instant::now();
    tap.push_frame(origin, record(1));
    tap.push_frame(origin + Duration::from_millis(500), record(2));
    let (_, _, frames) = written(&tap);
    let times: Vec<_> = frames.iter().map(|frame| frame.t_us).collect();
    assert_eq!(times, [10_000, 520_000]);
}
