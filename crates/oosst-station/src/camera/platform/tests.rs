//! Tests of the camera pipeline.

use super::super::find_target::{detect_target, measured_scale, scale_quality_warning};
use super::super::{adapter::buffer_count, jpeg::preview_quality};
use crate::camera::CameraCircleObservation;
use oosst_core::vision::flags;
use std::sync::atomic::Ordering;

#[test]
fn nfr_acc_003_scale_lock_warns_only_about_a_small_disc() {
    let observation = |radius_px: f64, confidence: f64| CameraCircleObservation {
        image_width: 640,
        image_height: 480,
        center_x_px: 320.0,
        center_y_px: 240.0,
        radius_px,
        confidence,
    };
    assert_eq!(scale_quality_warning(&observation(50.0, 0.9), 0.5), None);
    assert_eq!(
        scale_quality_warning(&observation(20.0, 0.9), 0.5).as_deref(),
        Some("Detected black disc is 40 px; at least 60 px is recommended")
    );
    assert_eq!(
        scale_quality_warning(&observation(169.5, 0.9), 0.5),
        None,
        "more pixels are better: no upper limit"
    );
    assert!(scale_quality_warning(&observation(50.0, 0.4), 0.5)
        .is_some_and(|warning| warning.contains("confidence 0.40")));
    // The gate is the setting, not a fixed value.
    assert_eq!(scale_quality_warning(&observation(50.0, 0.4), 0.3), None);
}

/// FR-CAL-004: seen on 2026-12-24 with the simulated camera beside the
/// target: a spot of 5.9 px with the confidence 0.00 replaced a good
/// scale of 1.7 px/mm with 0.198 px/mm.
#[test]
fn fr_cal_004_an_uncertain_disc_does_not_lock_the_scale() {
    let observation = |radius_px: f64, confidence: f64| CameraCircleObservation {
        image_width: 640,
        image_height: 480,
        center_x_px: 320.0,
        center_y_px: 240.0,
        radius_px,
        confidence,
    };
    let lock =
        |radius_px, confidence| measured_scale(&observation(radius_px, confidence), "t", 59.5, 0.5);
    let error = lock(5.89, 0.0).expect_err("a spot");
    assert!(error.starts_with("The scale did not change"), "{error}");
    assert!(
        error.contains("confidence 0.00, the limit is 0.50"),
        "{error}"
    );
    assert!(lock(50.575, 0.49).is_err());
    let locked = lock(50.575, 0.5).expect("at the limit");
    assert!((locked.px_per_nominal_mm - 1.7).abs() < 1e-9);
    assert_eq!(locked.quality_warning, None);
    // A small disc is certain: it locks with the warning.
    assert!(lock(20.0, 0.9).expect("small").quality_warning.is_some());
}

/// A calibration from before `robust-detection` can hold the warning of
/// the former upper limit. The station removes it and keeps the others.
#[test]
fn nfr_acc_003_the_former_warning_about_a_large_disc_goes_away() {
    let calibration = |radius_px: f64, warning: &str| super::super::CameraCalibration {
        target_id: "issf_10m_air_pistol".to_owned(),
        px_per_nominal_mm: 5.7,
        image_width: 640,
        image_height: 480,
        zero_x_mm: 0.0,
        zero_y_mm: 0.0,
        quality_warning: Some(warning.to_owned()),
        radius_px: Some(radius_px),
        saved_unix_ms: None,
    };
    let former = "px; 60-250 px is recommended";
    let mut settings = super::super::CameraSettings::default();
    settings.calibrations.extend([
        ("large".to_owned(), calibration(169.5, former)),
        ("small".to_owned(), calibration(20.0, former)),
        (
            "weak".to_owned(),
            calibration(169.5, "Detection confidence"),
        ),
    ]);
    settings.drop_former_size_warnings();
    let warning = |key: &str| settings.calibrations[key].quality_warning.is_some();
    assert_eq!(
        (warning("large"), warning("small"), warning("weak")),
        (false, true, true)
    );
}

#[test]
fn fr_live_002_trace_settings_persist_and_reject_invalid_updates() {
    let mut store = settings_with_frame(std::time::Instant::now());
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    store.path = std::env::temp_dir().join(format!(
        "oosst-trace-settings-{}-{unique}.json",
        std::process::id()
    ));
    store
        .save_trace_settings(oosst_core::trace::TraceSettings {
            outside_hold_ms: 2000,
        })
        .expect("save");
    let before = std::fs::read(&store.path).expect("saved settings");
    let restored: super::super::CameraSettings = serde_json::from_slice(&before).expect("reload");
    assert_eq!(restored.trace.outside_hold_ms, 2000);
    assert!(store
        .save_trace_settings(oosst_core::trace::TraceSettings {
            outside_hold_ms: 99
        })
        .is_err());
    assert_eq!(
        std::fs::read(&store.path).expect("unchanged settings"),
        before
    );
    assert_eq!(store.snapshot().trace.outside_hold_ms, 2000);
    let legacy: super::super::CameraSettings =
        serde_json::from_str("{\"schema_version\":1}").expect("legacy defaults");
    assert_eq!(legacy.trace.outside_hold_ms, 1500);
    std::fs::remove_file(&store.path).expect("cleanup");
}

fn settings_folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("oosst-camera-{name}-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&folder).expect("folder");
    folder
}

#[test]
fn nfr_rel_009_damaged_camera_settings_do_not_stop_the_next_save() {
    // A power cut can leave an empty file or a file with zeros.
    for damaged in [&b""[..], &[0; 64], b"{\"schema_version\":1,"] {
        let folder = settings_folder("damaged");
        let path = folder.join("station-settings.v1.json");
        std::fs::write(&path, damaged).expect("damaged file");
        let store = super::super::CameraSettingsStore::load_from(path.clone());
        assert!(store.load_error().is_some());
        assert_eq!(std::fs::read(&path).expect("file"), damaged);
        for outside_hold_ms in [2000, 2500] {
            store
                .save_trace_settings(oosst_core::trace::TraceSettings { outside_hold_ms })
                .expect("save");
        }
        let restored = super::super::CameraSettingsStore::load_from(path);
        assert_eq!(restored.load_error(), None);
        assert_eq!(restored.snapshot().trace.outside_hold_ms, 2500);
        let copy = folder.join("station-settings.v1.damaged.json");
        assert_eq!(std::fs::read(copy).expect("copy"), damaged);
        std::fs::remove_dir_all(folder).expect("cleanup");
    }
}

/// A4: the vision thread reads the settings while the disk is slow. A
/// named pipe without a reader stands for a disk that does not answer.
#[cfg(target_os = "linux")]
#[test]
fn nfr_rel_009_a_slow_save_does_not_stop_a_reader() {
    use std::sync::mpsc::channel;
    use std::time::Duration;
    let folder = settings_folder("slow");
    let path = folder.join("station-settings.v1.json");
    let pipe = path.with_extension("json.tmp");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.expect("mkfifo").success());
    let store = std::sync::Arc::new(super::super::CameraSettingsStore::load_from(path));
    let former = store.snapshot().trace.outside_hold_ms;
    let (saved, save_result) = channel();
    let writer = std::sync::Arc::clone(&store);
    let thread = std::thread::Builder::new().name("settings-save".to_owned());
    thread
        .spawn(move || {
            let trace = oosst_core::trace::TraceSettings {
                outside_hold_ms: 2000,
            };
            let _ = saved.send(writer.save_trace_settings(trace));
        })
        .expect("thread");
    // The save now waits for the pipe.
    assert!(save_result
        .recv_timeout(Duration::from_millis(300))
        .is_err());
    let (read, value) = channel();
    let reader = std::sync::Arc::clone(&store);
    let thread = std::thread::Builder::new().name("settings-read".to_owned());
    thread
        .spawn(move || {
            let _ = read.send(reader.snapshot().trace.outside_hold_ms);
        })
        .expect("thread");
    let value = value.recv_timeout(Duration::from_secs(5));
    // A reader of the pipe ends the wait. The system cannot sync a
    // pipe, so the save fails and nothing changes.
    std::fs::read(&pipe).expect("pipe");
    let result = save_result.recv_timeout(Duration::from_secs(5));
    assert_eq!(value, Ok(former));
    assert!(result.expect("the save ends").is_err());
    assert_eq!(store.snapshot().trace.outside_hold_ms, former);
    std::fs::remove_dir_all(folder).expect("cleanup");
}

/// NFR-REL-009 "Equal settings": a save without a change does not write
/// the file. Each write waits for the disk and wears an SD card.
#[cfg(unix)]
#[test]
fn nfr_rel_009_equal_settings_are_not_written_again() {
    use std::os::unix::fs::MetadataExt;
    let folder = settings_folder("equal");
    let path = folder.join("station-settings.v1.json");
    let store = super::super::CameraSettingsStore::load_from(path.clone());
    let save = |outside_hold_ms| {
        let trace = oosst_core::trace::TraceSettings { outside_hold_ms };
        store.save_trace_settings(trace).expect("save");
        std::fs::metadata(&path).expect("file").ino()
    };
    let first = save(2000);
    assert_eq!(save(2000), first, "an equal value writes nothing");
    assert_ne!(save(1500), first, "a change replaces the file");
    std::fs::remove_file(&path).expect("remove");
    save(1500);
    std::fs::remove_dir_all(folder).expect("cleanup");
}

/// FR-DATA-009, A4, A10: a lossless source (a replay) and a slow vision
/// thread lose no frame. A live source drops the oldest frame and
/// counts it. A lossless source drops only when the capture stops.
#[test]
fn fr_data_009_lossless_source_waits_and_live_source_drops_the_oldest() {
    let queue = crossbeam_queue::ArrayQueue::new(3);
    let received = std::thread::scope(|scope| {
        let consumer = scope.spawn(|| {
            let mut got = Vec::new();
            while got.len() < 50 {
                match queue.pop() {
                    Some(frame) => {
                        got.push(frame);
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                    None => std::thread::yield_now(),
                }
            }
            got
        });
        let dropped = (0..50)
            .filter(|&frame| crate::camera::read_loop::hand_over(&queue, frame, true, || false))
            .count();
        assert_eq!(dropped, 0);
        consumer.join().expect("consumer")
    });
    assert_eq!(received, (0..50).collect::<Vec<_>>());
    let live = crossbeam_queue::ArrayQueue::new(3);
    let dropped = (0..10)
        .filter(|&frame| crate::camera::read_loop::hand_over(&live, frame, false, || false))
        .count();
    assert_eq!(dropped, 7);
    assert_eq!(
        std::iter::from_fn(|| live.pop()).collect::<Vec<_>>(),
        vec![7, 8, 9]
    );
    let full = crossbeam_queue::ArrayQueue::new(1);
    full.push(0).expect("space");
    assert!(crate::camera::read_loop::hand_over(&full, 1, true, || true));
}

/// FR-TRK-001, A4, A10: at 250 fps and a 20 ms input loop, every
/// sample reaches the actor in order, rejected ones without an aim
/// point. When the loop falls behind by more than the history ring,
/// the overwritten samples are counted.
#[test]
fn fr_trk_001_camera_samples_are_forwarded_at_250_fps_and_overruns_counted() {
    let store = super::super::CameraSettingsStore::with_test_frames(&[]);
    let (id, target) = ("synthetic-audio-camera", "issf_10m_air_pistol");
    let counters = store
        .performance
        .read()
        .expect("performance")
        .get(id)
        .expect("pipeline")
        .clone();
    let start = std::time::Instant::now();
    let write = |seq: u64| {
        let mut sample = super::super::valid_test_sample(seq, 48.0, 48.0, 20.0);
        if seq % 5 == 4 {
            sample.flags = flags::REJECTED | flags::REJ_JUMP;
        }
        counters.keep_released(super::super::TimedDetection {
            at: start + std::time::Duration::from_micros(seq * 4_000),
            vision_end: start + std::time::Duration::from_micros(seq * 4_000),
            sample,
            interpolated_join: seq.is_multiple_of(5) && seq > 0,
            width: 96,
            height: 96,
        });
    };
    let (mut last, mut forwarded) = (None, Vec::new());
    for seq in 0..250 {
        write(seq);
        if seq % 5 == 4 {
            let aims = store.live_aims_since(id, target, last, None);
            last = aims.latest;
            forwarded.extend(aims.samples);
        }
    }
    let seqs: Vec<u64> = forwarded.iter().map(|s| s.sample.seq).collect();
    assert_eq!(seqs, (0..250).collect::<Vec<_>>());
    for sample in &forwarded {
        let rejected = sample.sample.seq % 5 == 4;
        assert_eq!(sample.aim.is_none(), rejected);
        assert_eq!(sample.sample.flags & flags::REJ_JUMP != 0, rejected);
        assert_eq!(
            sample.interpolated_join,
            sample.sample.seq.is_multiple_of(5) && sample.sample.seq > 0
        );
    }
    assert_eq!(counters.forward_overruns.load(Ordering::Relaxed), 0);
    for seq in 250..850 {
        write(seq);
    }
    let aims = store.live_aims_since(id, target, last, None);
    assert_eq!(aims.samples.len(), 512);
    assert_eq!(counters.forward_overruns.load(Ordering::Relaxed), 600 - 512);
}

/// FR-TRK-007 "Late samples": large frames need 60 ms for their decode,
/// and three decode threads release their samples in groups. The camera
/// gives each frame, so the target is not lost.
#[test]
fn fr_trk_007_late_samples_are_no_stall_and_a_silent_camera_is_one() {
    let store = super::super::CameraSettingsStore::with_test_frames(&[]);
    let (id, target) = ("synthetic-audio-camera", "issf_10m_air_pistol");
    let counters = store.performance.read().expect("performance")[id].clone();
    let ms = std::time::Duration::from_millis;
    let start = std::time::Instant::now();
    let release = |seq: u64, released_ms: u64| {
        counters.keep_released(super::super::TimedDetection {
            at: start + ms(seq * 8),
            vision_end: start + ms(released_ms),
            sample: super::super::valid_test_sample(seq, 48.0, 48.0, 20.0),
            interpolated_join: false,
            width: 96,
            height: 96,
        });
    };
    let stalled = |now_ms: u64| {
        let aims = store.live_aims_since(id, target, None, None);
        assert_eq!(aims.gap_break.as_millis(), 116, "auto at 30 fps");
        store.stalled(&aims, None, start + ms(now_ms))
    };
    assert!(stalled(0), "no sample yet");
    // The newest frame is 192 ms old at its release.
    release(1, 200);
    assert!(!stalled(201));
    // The camera gives frames, and the next group comes after 150 ms.
    store.note_test_read(id, start + ms(345));
    assert!(!stalled(350));
    release(4, 350);
    assert!(!stalled(351));
    // The camera is silent for longer than the gap break.
    assert!(!stalled(462));
    assert!(stalled(468));
    // Frames without a sample for more than 1 s: the pipeline does not
    // work.
    store.note_test_read(id, start + ms(1_350));
    assert!(!stalled(1_350));
    store.note_test_read(id, start + ms(1_351));
    assert!(stalled(1_351));
}

/// FR-DATA-009 "Replay on a loaded computer", A15: the first poll of a
/// session uses each sample of a replay, also when the replay is late.
/// With a live source, it uses only the samples of the last gap-break
/// interval.
#[test]
fn fr_data_009_a_late_replay_keeps_its_first_samples() {
    let (id, target) = ("synthetic-audio-camera", "issf_10m_air_pistol");
    let first_poll = |lossless: bool| {
        let store = super::super::CameraSettingsStore::with_test_frames(&[]);
        let counters = store.start_performance(id);
        counters.lossless.store(lossless, Ordering::Release);
        let late = std::time::Instant::now() - std::time::Duration::from_secs(5);
        for seq in 0..10 {
            counters.keep_released(super::super::TimedDetection {
                at: late,
                vision_end: late,
                sample: super::super::valid_test_sample(seq, 48.0, 48.0, 20.0),
                interpolated_join: false,
                width: 96,
                height: 96,
            });
        }
        store.live_aims_since(id, target, None, None).samples.len()
    };
    assert_eq!(first_poll(true), 10);
    assert_eq!(first_poll(false), 0);
}

/// FR-CAP-003 "Frame numbers of the station": a repeated driver number,
/// a step back and the wrap of the 32-bit counter give a larger frame
/// number, and only a jump forward counts missing frames.
#[test]
fn fr_cap_003_frame_numbers_always_increase() {
    let numbers = |driver: &[u32]| {
        let mut numbers = crate::camera::read_loop::FrameNumbers::default();
        driver
            .iter()
            .map(|&driver| numbers.next(driver))
            .map(|frame| (frame.number, frame.missing))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        numbers(&[7, 8, 10, 10, 2, 3]),
        [
            (7, Some(0)),
            (8, Some(0)),
            (10, Some(1)),
            (11, None),
            (12, None),
            (13, Some(0))
        ]
    );
    let max = u64::from(u32::MAX);
    assert_eq!(
        numbers(&[u32::MAX, 0, 2]),
        [(max, Some(0)), (max + 1, Some(0)), (max + 3, Some(1))]
    );
}

/// FR-TRK-001, FR-CAP-008: after a new start of the capture, the reader
/// gets each sample of the new run, also when the new frame numbers are
/// near the last number of the former run.
#[test]
fn fr_trk_001_a_new_capture_run_loses_no_sample() {
    let store = super::super::CameraSettingsStore::with_test_frames(&[]);
    let (id, target) = ("synthetic-audio-camera", "issf_10m_air_pistol");
    let mut last = None;
    for seqs in [0..100_u64, 95..105, 0..3] {
        let counters = store.start_performance(id);
        for seq in seqs.clone() {
            let at = std::time::Instant::now();
            counters.keep_released(super::super::TimedDetection {
                at,
                vision_end: at,
                sample: super::super::valid_test_sample(seq, 48.0, 48.0, 20.0),
                interpolated_join: false,
                width: 96,
                height: 96,
            });
        }
        let aims = store.live_aims_since(id, target, last, None);
        last = aims.latest;
        let got: Vec<u64> = aims.samples.iter().map(|s| s.sample.seq).collect();
        assert_eq!(got, seqs.collect::<Vec<_>>());
        assert!(store
            .live_aims_since(id, target, last, None)
            .samples
            .is_empty());
    }
}

#[test]
fn fr_shot_008_uses_bracketing_camera_history_and_rejects_lost_target() {
    let started = std::time::Instant::now() - std::time::Duration::from_secs(1);
    let settings = settings_with_frame(std::time::Instant::now());
    settings
        .settings
        .write()
        .expect("settings")
        .calibrations
        .insert(
            "not-a-connected-camera|test".to_owned(),
            super::super::CameraCalibration {
                target_id: "test".to_owned(),
                px_per_nominal_mm: 1.0,
                image_width: 96,
                image_height: 96,
                zero_x_mm: 0.0,
                zero_y_mm: 0.0,
                quality_warning: None,
                radius_px: None,
                saved_unix_ms: None,
            },
        );
    let counters = settings
        .performance
        .read()
        .expect("performance")
        .get("not-a-connected-camera")
        .expect("pipeline")
        .clone();
    for index in 0..41 {
        counters.keep_released(super::super::TimedDetection {
            at: started + std::time::Duration::from_millis(index as u64 * 10),
            vision_end: started + std::time::Duration::from_millis(index as u64 * 10),
            sample: super::super::valid_test_sample(
                index as u64,
                47.5 + index as f64 - 30.0,
                47.5,
                20.0,
            ),
            interpolated_join: false,
            width: 96,
            height: 96,
        });
    }
    let at = |ms: u64| started + std::time::Duration::from_millis(ms);
    let trigger = |ms: u64| settings.aim_at("not-a-connected-camera", "test", at(ms));
    let aim = trigger(305).expect("interpolated");
    assert!((aim.aim.x_mm + 0.5).abs() < 0.001);
    assert!(!aim.pos_approx);
    // FR-SHOT-008: the bracketing frames 30 and 31, halfway.
    let interp = aim.interp.expect("interpolation record");
    assert_eq!((interp.seq_a, interp.seq_b, interp.weight), (30, 31, 0.5));
    // FR-CAL-013: a zero change after the shot and before its decision
    // is in the position, and the result has this zero.
    assert_eq!((aim.zero.x_mm, aim.zero.y_mm), (0.0, 0.0));
    let set_zero = |x_mm: f64| {
        let mut store = settings.settings.write().expect("settings");
        let calibration = store.calibrations.values_mut().next();
        calibration.expect("calibration").zero_x_mm = x_mm;
    };
    set_zero(4.0);
    let later = trigger(305).expect("interpolated");
    assert_eq!(later.zero.x_mm, 4.0);
    assert!((later.aim.x_mm - aim.aim.x_mm - 4.0).abs() < 1e-9);
    set_zero(0.0);
    let rejected = |index: usize| {
        let mut sample = super::super::valid_test_sample(index as u64, 0.0, 0.0, 20.0);
        sample.flags = 0;
        let detection = super::super::TimedDetection {
            at: at(index as u64 * 10),
            vision_end: at(index as u64 * 10),
            sample,
            interpolated_join: false,
            width: 96,
            height: 96,
        };
        let slot = counters.slot(index as u64);
        slot.store(Some(std::sync::Arc::new(detection)));
    };
    // Isolated rejected frames are gaps within `gap_break` (docs/09
    // §7), not failures: the shot still interpolates.
    for index in [12, 20, 25, 31] {
        rejected(index);
    }
    let aim = trigger(305).expect("bridged rejected frames");
    assert!((aim.aim.x_mm + 0.5).abs() < 0.001);
    // A gap longer than `gap_break` (auto 116 ms at 30 fps) inside the
    // 300 ms before the trigger fails the G4 aiming context.
    for index in 5..20 {
        rejected(index);
    }
    assert!(trigger(305)
        .expect_err("G4")
        .contains("continuous tracking"));
    let valid_until = |last: usize| {
        for (index, slot) in counters.history.iter().enumerate().take(41) {
            if index <= last {
                slot.store(Some(std::sync::Arc::new(super::super::TimedDetection {
                    at: at(index as u64 * 10),
                    vision_end: at(index as u64 * 10),
                    sample: super::super::valid_test_sample(index as u64, 47.5, 47.5, 20.0),
                    interpolated_join: false,
                    width: 96,
                    height: 96,
                })));
            } else {
                rejected(index);
            }
        }
    };
    // Target lost at the trigger: the last valid sample is 145 ms
    // before it, beyond interp_max (83 ms at 30 fps).
    valid_until(25);
    assert!(trigger(395).expect_err("lost").contains("not visible"));
    // One-sided edge within interp_max: nearest sample, `pos_approx`.
    valid_until(33);
    let edge = trigger(360).expect("edge");
    assert!(edge.pos_approx);
    assert!(edge.aim.x_mm.abs() < 0.001);
    let interp = edge.interp.expect("interpolation record");
    assert_eq!((interp.seq_a, interp.seq_b, interp.weight), (33, 33, 0.0));
}
fn settings_with_frame(arrived_at: std::time::Instant) -> super::super::CameraSettingsStore {
    let settings = super::super::CameraSettingsStore {
        preview_slots: crate::camera::preview::Slots::default(),
        tracking: super::super::TrackingInputs::default(),
        link: crate::device_link::DeviceLink::default(),
        capture_starts: std::sync::Mutex::default(),
        path: std::path::PathBuf::new(),
        persist: true,
        simulator: None,
        settings: std::sync::RwLock::new(super::super::CameraSettings::default()),
        equipment: std::sync::RwLock::new(None),
        load_error: None,
        save: std::sync::Mutex::default(),
        damaged: crate::stored_file::Damaged::default(),
        performance: std::sync::RwLock::new(std::collections::BTreeMap::new()),
        versions: arc_swap::ArcSwap::default(),
        version_turn: tokio::sync::Mutex::default(),
        recorder: arc_swap::ArcSwapOption::empty(),
        images: std::sync::Arc::default(),
        replay_vision_delay_us: std::sync::atomic::AtomicU64::new(0),
        fallback_modes: std::sync::RwLock::default(),
        reapply_errors: std::sync::RwLock::default(),
        open_modes: std::sync::RwLock::default(),
        test_source: std::sync::Mutex::new(None),
    };
    let mut luma = vec![220; 96 * 96];
    for row in 0..96 {
        for column in 0..96 {
            let dx = column as i32 - 48;
            let dy = row as i32 - 48;
            if dx * dx + dy * dy <= 400 {
                luma[row * 96 + column] = 24;
            }
        }
    }
    settings
        .start_performance("not-a-connected-camera")
        .latest_frame
        .store(Some(std::sync::Arc::new(super::super::LatestLumaFrame {
            luma,
            mjpeg: None,
            width: 96,
            height: 96,
            arrived_at,
            at: arrived_at,
            disc: None,
        })));
    settings
}

/// A6, A10: a reader gets each sample after its position once, in
/// sequence order. A frame without a sample is no loss. A sample that
/// the vision thread overwrote before the read is counted.
#[test]
fn fr_trk_001_released_samples_are_read_from_the_position_of_the_reader() {
    let counters = super::super::PipelineCounters::default();
    let keep = |seq: u64| {
        let at = std::time::Instant::now();
        counters.keep_released(super::super::TimedDetection {
            at,
            vision_end: at,
            sample: super::super::valid_test_sample(seq, 48.0, 48.0, 20.0),
            interpolated_join: false,
            width: 96,
            height: 96,
        });
    };
    let read = |after: Option<u64>| {
        let released = counters.released_since(after);
        let seqs: Vec<u64> = released.samples.iter().map(|s| s.sample.seq).collect();
        (seqs, released.newest, released.overwritten)
    };
    assert_eq!(read(None), (vec![], None, 0));
    [0, 1, 4, 5].into_iter().for_each(keep);
    assert_eq!(read(None), (vec![0, 1, 4, 5], Some(5), 0));
    assert_eq!(read(Some(0)), (vec![1, 4, 5], Some(5), 0));
    assert_eq!(read(Some(5)), (vec![], Some(5), 0));
    // The ring holds 512 samples: 6 to 87 are gone, and the slots of the
    // frames 2 and 3 do not count as a loss.
    (6..600).for_each(keep);
    let (seqs, newest, overwritten) = read(Some(5));
    assert_eq!((seqs.len(), seqs[0], newest), (512, 88, Some(599)));
    assert_eq!(overwritten, 82);
    // The vision thread writes the sample 598 + 512 during the read.
    let at = std::time::Instant::now();
    let newer = super::super::TimedDetection {
        at,
        vision_end: at,
        sample: super::super::valid_test_sample(598 + 512, 48.0, 48.0, 20.0),
        interpolated_join: false,
        width: 96,
        height: 96,
    };
    let slot = counters.slot(598);
    slot.store(Some(std::sync::Arc::new(newer)));
    assert_eq!(read(Some(597)), (vec![599], Some(599), 1));
}

/// A10 (`drop-count-restart`): a new start of the pipeline sets
/// `pipeline_drops` to zero, but the count since the station start
/// keeps the drops of the earlier starts.
#[test]
fn nfr_rel_002_pipeline_drops_since_station_start_survive_a_restart() {
    use std::sync::atomic::Ordering;
    let settings = settings_with_frame(std::time::Instant::now());
    let id = "not-a-connected-camera";
    let drops = |count: u64| {
        settings.performance.read().expect("performance")[id]
            .pipeline_drops
            .fetch_add(count, Ordering::Relaxed);
    };
    let counts = || {
        let doc = settings.performance_for(id).expect("performance");
        (
            doc["pipeline_drops"].as_u64(),
            doc["pipeline_drops_since_station_start"].as_u64(),
        )
    };
    drops(4);
    assert_eq!(counts(), (Some(4), Some(4)));
    settings.start_performance(id);
    assert_eq!(counts(), (Some(0), Some(4)));
    drops(1);
    settings.start_performance(id);
    drops(2);
    assert_eq!(counts(), (Some(2), Some(7)));
    // Another camera has its own count.
    settings.start_performance("another-camera");
    assert_eq!(
        settings
            .performance_for("another-camera")
            .expect("performance")["pipeline_drops_since_station_start"],
        0
    );
}

#[test]
fn fr_det_001_find_target_reuses_live_luma_without_opening_device() {
    let settings = settings_with_frame(std::time::Instant::now());
    let circle = detect_target("not-a-connected-camera", &settings)
        .expect("cached detection without device access")
        .expect("disk");
    assert!((circle.center_x_px - 48.0).abs() < 0.1);
    assert!((circle.radius_px - 20.0).abs() < 1.0);
    // With D1 alone and a fixed threshold below the disk level the
    // probe finds nothing: it uses the configured detector settings.
    // (The default cascade would fall back to D3, which needs no
    // threshold.)
    // A new frame: on a busy computer, the first probe can take longer
    // than the age limit of a frame.
    let settings = settings_with_frame(std::time::Instant::now());
    let fixed = oosst_core::settings::Settings::default()
        .apply_patch(
            &serde_json::json!({"detector": {"fusion": "single", "primary": "D1"}, "d1": {"threshold_mode": "fixed", "threshold": 20}}),
        )
        .expect("valid settings");
    settings.tracking.app.store(std::sync::Arc::new(fixed));
    assert!(detect_target("not-a-connected-camera", &settings)
        .expect("configured threshold applied")
        .is_none());
}

#[test]
fn fr_set_004_fr_det_014_detection_snapshot_reports_the_chosen_methods_and_their_cost() {
    let mut luma = vec![220u8; 96 * 96];
    for row in 0..96i32 {
        for column in 0..96i32 {
            if (column - 48).pow(2) + (row - 48).pow(2) <= 400 {
                luma[(row * 96 + column) as usize] = 24;
            }
        }
    }
    let frame = oosst_core::vision::LumaFrame::packed(96, 96, &luma).expect("frame");
    let app = oosst_core::settings::Settings::default()
        .apply_patch(&serde_json::json!({"detector": {"cascade_refine": false}}))
        .expect("valid settings");
    let detector = crate::camera::vision_loop::build_detector(&app);
    for _ in 0..4 {
        let out = detector.run(
            &frame,
            &frame.full_roi(),
            &oosst_core::vision::Hints::default(),
        );
        assert!(out.fused.is_some());
    }
    let json = super::super::DetectionSnapshot::of(&detector).to_json();
    assert_eq!(json["detector"]["cascade_refine"], false);
    assert_eq!(
        (json["calls"].as_u64(), json["fused"].as_u64()),
        (Some(4), Some(4))
    );
    let methods = &json["methods"];
    assert_eq!(methods["D1"]["runs"], 4);
    assert_eq!(methods["D1"]["used"], 4);
    assert!(methods["D1"]["mean_us"].as_f64().expect("timed") > 0.0);
    // D2 is switched off; D3 is not needed when D1 finds the disk.
    assert_eq!(
        (
            methods["D2"]["runs"].as_u64(),
            methods["D3"]["runs"].as_u64()
        ),
        (Some(0), Some(0))
    );
    assert_eq!(methods["D2"]["available"], true);
    // The live result of each method; D2 and D3 did not run.
    let last = &methods["D1"]["last"];
    assert_eq!(last["calls_ago"], 0);
    for (key, expected) in [("u", 48.0), ("v", 48.0), ("r", 20.0)] {
        let value = last["result"][key].as_f64().expect("result");
        assert!((value - expected).abs() < 0.5, "{key} {value}");
    }
    let confidence = last["result"]["confidence"].as_f64().expect("result");
    assert!(confidence > 0.0 && confidence <= 1.0);
    assert!(methods["D2"]["last"].is_null() && methods["D3"]["last"].is_null());
    // Only a change of the detection settings restarts the counters.
    let trace_only = app
        .apply_patch(&serde_json::json!({"trace": {"gap_break_ms": 80}}))
        .expect("valid settings");
    assert!(crate::camera::vision_loop::same_detection(
        &app,
        &trace_only
    ));
    assert!(!crate::camera::vision_loop::same_detection(
        &app,
        &oosst_core::settings::Settings::default()
    ));
}

#[test]
fn fr_set_004_fr_det_013_d2_and_d3_parameters_reach_the_station_detector() {
    // D2: the edge points of the refinement follow `d2.rays`.
    let edge_count = |patch: serde_json::Value| {
        let app = oosst_core::settings::Settings::default()
            .apply_patch(&patch)
            .expect("valid settings");
        let mut pixels = vec![220u8; 96 * 96];
        for row in 0..96i32 {
            for column in 0..96i32 {
                if (column - 48).pow(2) + (row - 48).pow(2) <= 400 {
                    pixels[(row * 96 + column) as usize] = 24;
                }
            }
        }
        let luma = oosst_core::vision::LumaFrame::packed(96, 96, &pixels).expect("frame");
        let detector = crate::camera::vision_loop::build_detector(&app);
        detector.request_debug(oosst_core::vision::debug::DebugRequest {
            edges: true,
            ..Default::default()
        });
        assert!(detector
            .run(
                &luma,
                &luma.full_roi(),
                &oosst_core::vision::Hints::default()
            )
            .fused
            .is_some());
        let debug = detector.take_debug().expect("debug frame");
        debug.calls[0]
            .per_method
            .iter()
            .find(|method| method.method == oosst_core::vision::Method::D2)
            .map_or(0, |method| method.detail.edges.len())
    };
    assert!(edge_count(serde_json::json!({})) > 24);
    let few = edge_count(serde_json::json!({"d2": {"rays": 24}}));
    assert!((12..=24).contains(&few), "{few} edge points");

    // D3: the dark-interior contrast check follows `d3.min_contrast`.
    let d3_only = |patch: serde_json::Value| {
        let mut doc = serde_json::json!({"detector": {"fusion": "single", "primary": "D3"}});
        doc.as_object_mut()
            .expect("object")
            .extend(patch.as_object().expect("object").clone());
        std::sync::Arc::new(
            oosst_core::settings::Settings::default()
                .apply_patch(&doc)
                .expect("valid settings"),
        )
    };
    // Each probe gets a new frame: on a loaded host the first probe can
    // take so long that its frame is too old for the second one.
    let settings = settings_with_frame(std::time::Instant::now());
    settings.tracking.app.store(d3_only(serde_json::json!({})));
    assert!(detect_target("not-a-connected-camera", &settings)
        .expect("probe")
        .is_some());
    // The disk is 196 levels darker than its surround: a minimum
    // contrast of 255 rejects it.
    let settings = settings_with_frame(std::time::Instant::now());
    settings
        .tracking
        .app
        .store(d3_only(serde_json::json!({"d3": {"min_contrast": 255}})));
    assert!(detect_target("not-a-connected-camera", &settings)
        .expect("probe")
        .is_none());
}

#[test]
fn fr_det_001_find_target_rejects_stale_live_frames_without_reopening() {
    let settings =
        settings_with_frame(std::time::Instant::now() - std::time::Duration::from_secs(1));
    let error = detect_target("not-a-connected-camera", &settings)
        .err()
        .expect("stale frame rejected");
    assert!(error.contains("falling behind"));
}

/// FR-CAL-004 "Target check with a slow camera": in weak light a camera with
/// automatic exposure can deliver 5 fps. Its newest frame is then up to
/// 200 ms old, and the station is not late.
#[test]
fn fr_cal_004_find_target_works_at_a_low_delivered_rate() {
    let arrived = std::time::Instant::now() - std::time::Duration::from_millis(220);
    let settings = settings_with_frame(arrived);
    let id = "not-a-connected-camera";
    let find = |delivered_fps: f64| {
        settings.performance.read().expect("performance")[id]
            .delivered_fps_bits
            .store(delivered_fps.to_bits(), Ordering::Relaxed);
        settings.active_frame_for(id).map(|frame| frame.is_some())
    };
    assert_eq!(find(5.0), Ok(true));
    assert!(find(30.0).expect_err("late").contains("falling behind"));
    assert!(find(f64::NAN).expect_err("late").contains("falling behind"));
}

/// FR-CAL-004 "Target check with a slow camera": a very low measured rate
/// does not make an old frame acceptable. The limit is at most 1 s.
#[test]
fn fr_cal_004_find_target_refuses_an_old_frame_at_each_rate() {
    let arrived = std::time::Instant::now() - std::time::Duration::from_millis(1_500);
    let settings = settings_with_frame(arrived);
    let id = "not-a-connected-camera";
    for delivered_fps in [0.0, 0.01, 1.0, 5.0] {
        settings.performance.read().expect("performance")[id]
            .delivered_fps_bits
            .store(f64::to_bits(delivered_fps), Ordering::Relaxed);
        let error = settings.active_frame_for(id).err().expect("old frame");
        assert!(error.contains("falling behind"), "{delivered_fps} fps");
    }
}

use super::super::jpeg::{encode_limited_jpeg, encode_luma_jpeg};
use super::super::luma::decode_luma;
use crate::camera::luma::FrameGeometry;
use crate::camera::{
    pipeline::{push_latest, session_instant, session_us},
    preview::PreviewLimits,
    preview_loop::advance_preview_deadline,
};
use std::time::Duration;

/// The interval of the schema default `preview.max_fps` 25.
const FORTY_MS: Duration = Duration::from_millis(40);

fn geometry(width: u32, height: u32, stride: u32, fourcc: &str) -> FrameGeometry<'_> {
    FrameGeometry {
        width,
        height,
        stride,
        fourcc,
        y16_bits: oosst_core::vision::luma::Y16_DEFAULT_BITS,
    }
}

#[test]
fn fr_cap_003_full_rate_queue_drops_oldest_without_waiting() {
    let queue = crossbeam_queue::ArrayQueue::new(3);
    for sequence in 0..100 {
        assert_eq!(push_latest(&queue, sequence), sequence >= 3);
    }
    assert_eq!(queue.pop(), Some(97));
    assert_eq!(queue.pop(), Some(98));
    assert_eq!(queue.pop(), Some(99));
    assert_eq!(queue.pop(), None);
}

/// FR-CAP-003: after a delay of the capture, the driver delivers all its
/// buffers at once, and the camera then delivers the next frame. The
/// queue keeps them all for each value of `camera.buffer_count`.
#[test]
fn fr_cap_003_frame_queue_holds_a_burst_of_the_driver() {
    for buffers in 2..=8 {
        let queue =
            crossbeam_queue::ArrayQueue::new(crate::camera::pipeline::frame_queue_len(buffers));
        for sequence in 0..=buffers {
            assert!(!push_latest(&queue, sequence), "{buffers}: {sequence}");
        }
        assert_eq!(queue.pop(), Some(0), "{buffers}");
    }
}

#[test]
fn fr_cap_004_extracts_packed_luma_without_jpeg_roundtrip() {
    let yuyv = [12, 128, 34, 128, 0, 0, 56, 128, 78, 128, 0, 0];
    let uyvy = [128, 12, 128, 34, 0, 0, 128, 56, 128, 78, 0, 0];
    for (bytes, fourcc) in [(&yuyv, "YUYV"), (&uyvy, "UYVY")] {
        assert_eq!(
            decode_luma(bytes, &geometry(2, 2, 6, fourcc)).expect("luma"),
            [12, 34, 56, 78]
        );
        assert!(decode_luma(&bytes[..8], &geometry(2, 2, 6, fourcc)).is_err());
    }
}

#[test]
fn fr_set_001_preview_jpeg_quality_follows_the_setting() {
    // A noisy 64×64 image: a lower quality gives a smaller file.
    let luma: Vec<u8> = (0..64 * 64_u32)
        .map(|i| ((i.wrapping_mul(2_654_435_761) >> 24) & 0xFF) as u8)
        .collect();
    let low = encode_luma_jpeg(&luma, 64, 64, 30).expect("low");
    let high = encode_luma_jpeg(&luma, 64, 64, 95).expect("high");
    assert!(low.len() < high.len(), "{} vs {}", low.len(), high.len());
    let store =
        super::super::CameraSettingsStore::with_audio_test_history(std::time::Instant::now());
    assert_eq!(preview_quality(&store), 70, "schema default");
    let mut settings = oosst_core::settings::Settings::default();
    settings.preview.jpeg_quality = 40;
    store.tracking.app.store(std::sync::Arc::new(settings));
    assert_eq!(preview_quality(&store), 40);
    // `camera.buffer_count` sets the V4L2 buffers of the next open.
    assert_eq!(buffer_count(&store), 4, "schema default");
    let mut settings = oosst_core::settings::Settings::default();
    settings.camera.buffer_count = 6;
    store.tracking.app.store(std::sync::Arc::new(settings));
    assert_eq!(buffer_count(&store), 6);
}

#[test]
fn fr_cap_004_decodes_mjpeg_and_checks_frame_dimensions() {
    let jpeg = encode_luma_jpeg(&[64; 64], 8, 8, 70).expect("JPEG");
    let luma = decode_luma(&jpeg, &geometry(8, 8, 0, "MJPG")).expect("decoded luma");
    assert_eq!(luma.len(), 64);
    assert!(luma.iter().all(|value| value.abs_diff(64) <= 2));
    assert!(decode_luma(&jpeg, &geometry(16, 8, 0, "MJPG")).is_err());
    assert!(decode_luma(&jpeg[..10], &geometry(8, 8, 0, "MJPG")).is_err());
}

#[test]
fn fr_cap_003_session_instants_and_times_round_trip() {
    let origin = std::time::Instant::now();
    let later = session_instant(origin, 1_500);
    assert_eq!(session_us(origin, later), 1_500);
    assert_eq!(session_us(later, origin), 0);
    assert_eq!(session_instant(later, -1_500), origin);
}

#[test]
fn fr_cap_003_preview_cadence_does_not_halve_nearby_capture_rates() {
    for capture_fps in [30_u64, 100] {
        let mut deadline = Duration::ZERO;
        let mut previews = 0;
        for frame_index in 0..capture_fps * 10 {
            let captured_at = Duration::from_micros(frame_index * 1_000_000 / capture_fps);
            if captured_at >= deadline {
                previews += 1;
                deadline = advance_preview_deadline(deadline, captured_at, FORTY_MS);
            }
        }
        assert_eq!(previews, 250, "capture rate {capture_fps}");
    }
}

#[test]
fn fr_set_001_preview_cadence_follows_the_client_max_fps() {
    let limits = PreviewLimits {
        max_fps: 10,
        max_width: 640,
    };
    let mut deadline = Duration::ZERO;
    let mut previews = 0;
    for frame_index in 0..1000_u64 {
        let captured_at = Duration::from_micros(frame_index * 10_000);
        if captured_at >= deadline {
            previews += 1;
            deadline = advance_preview_deadline(deadline, captured_at, limits.interval());
        }
    }
    assert_eq!(previews, 100, "10 s at 100 fps capture, 10 fps preview");
}

#[test]
fn fr_set_001_preview_jpeg_respects_the_client_max_width() {
    let luma = vec![128_u8; 1280 * 960];
    let size = |jpeg: &[u8]| {
        let image = image::load_from_memory(jpeg).expect("jpeg");
        (image.width(), image.height())
    };
    let wide = PreviewLimits {
        max_fps: 25,
        max_width: 1920,
    };
    let narrow = PreviewLimits {
        max_fps: 25,
        max_width: 640,
    };
    let full = encode_limited_jpeg(&luma, 1280, 960, 70, wide).expect("full");
    assert_eq!(size(&full), (1280, 960));
    let small = encode_limited_jpeg(&luma, 1280, 960, 70, narrow).expect("small");
    assert_eq!(size(&small), (640, 480));
}

#[test]
fn fr_cap_003_preview_cadence_resets_after_capture_stall() {
    let deadline = advance_preview_deadline(Duration::ZERO, Duration::from_secs(5), FORTY_MS);
    assert_eq!(deadline, Duration::from_millis(5040));
}
