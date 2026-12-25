//! Tests of the Media Foundation adapter on Windows (windows-support task
//! 2.1). The first test needs no camera. The ignored tests need a camera:
//! run them with `cargo test -p oosst-station media_foundation --
//! --include-ignored` on a Windows computer with a UVC camera.

use super::*;
use crate::camera::frame_time::{frame_time, FrameTimeSource};
use crate::camera::nodes::check_id;
use crate::camera::platform::session_us;
use crate::camera::RawFrame;
use std::time::{Duration, Instant};

/// A store that saves nothing to disk.
fn store() -> CameraSettingsStore {
    CameraSettingsStore::with_test_frames(&[])
}

/// The first camera of the list.
fn first_camera(settings: &CameraSettingsStore) -> CameraDevice {
    enumerate(settings)
        .expect("camera list")
        .into_iter()
        .next()
        .expect("this test needs a camera")
}

#[test]
fn fr_cap_001_enumerate_and_presence_work_without_a_camera() {
    let settings = store();
    let cameras = enumerate(&settings).expect("camera list");
    for camera in &cameras {
        assert!(check_id(&camera.id).is_ok(), "{}", camera.id);
        assert!(camera.available);
        // The interface list of the configuration manager has each camera
        // of Media Foundation, with the same id.
        assert!(
            presence(&camera.id, &settings).is_some(),
            "{} ({}) is not in the interface list",
            camera.id,
            camera.path
        );
    }
    let missing = "usb-ffff_ffff-none-index0";
    assert!(presence(missing, &settings).is_none());
    assert!(presence("../video0", &settings).is_none());
    assert_eq!(
        modes(missing, &settings).err().as_deref(),
        Some("Camera usb-ffff_ffff-none-index0 is not connected")
    );
    assert!(controls(missing, &settings, true).is_err());
    assert!(open_source(missing, &settings).is_err());
}

#[test]
#[ignore = "needs a camera"]
fn fr_cap_003_fr_cap_004_camera_frames_have_rising_times_and_the_mode_format() {
    let settings = store();
    let camera = first_camera(&settings);
    let report = modes(&camera.id, &settings).expect("modes");
    let mut source = open(&camera.id, &settings).expect("open");
    let format = source.format().clone();
    let formats: Vec<&str> = report["formats"]
        .as_array()
        .expect("formats")
        .iter()
        .filter_map(|format| format["fourcc"].as_str())
        .collect();
    assert!(formats.contains(&format.fourcc.as_str()), "{formats:?}");
    let origin = Instant::now();
    let driver_origin = source.driver_origin_us(origin);
    assert!(driver_origin.is_some(), "QPC clock");
    let frames: Vec<RawFrame> = (0..30)
        .map(|_| source.next_frame().expect("frame"))
        .collect();
    let elapsed = origin.elapsed();
    let times: Vec<_> = frames
        .iter()
        .map(|frame| {
            frame_time(
                frame.stamp,
                frame.exposure_us,
                driver_origin,
                session_us(origin, frame.arrived_at),
            )
        })
        .collect();
    for pair in times.windows(2) {
        assert!(pair[1].t_us > pair[0].t_us, "{pair:?}");
    }
    for pair in frames.windows(2) {
        assert!(pair[1].sequence > pair[0].sequence);
    }
    assert!(frames.iter().all(|frame| !frame.bytes.is_empty()));
    let geometry = super::super::luma::FrameGeometry {
        width: format.width,
        height: format.height,
        stride: format.stride,
        fourcc: &format.fourcc,
        y16_bits: 10,
    };
    let luma = super::super::luma::decode_luma(&frames[29].bytes, &geometry).expect("luma");
    assert_eq!(luma.len(), (format.width * format.height) as usize);
    let count = |wanted| times.iter().filter(|time| time.source == wanted).count();
    eprintln!(
        "camera {} ({}): {} {}x{} period {} µs, 30 frames in {} ms, sequence {}..={}, \
         times: {} mid-exposure, {} uncorrected, {} arrival, exposure {:?} µs, \
         device stamp of frame 30 {:?}, latency {} µs",
        camera.name,
        camera.id,
        format.fourcc,
        format.width,
        format.height,
        format.period_us,
        elapsed.as_millis(),
        frames[0].sequence,
        frames[29].sequence,
        count(FrameTimeSource::MidExposure),
        count(FrameTimeSource::Uncorrected),
        count(FrameTimeSource::Arrival),
        frames[29].exposure_us,
        frames[29].stamp,
        session_us(origin, frames[29].arrived_at) - times[29].t_us,
    );
}

#[test]
#[ignore = "needs a camera"]
fn fr_cap_005_fr_cap_006_controls_are_listed_written_and_read_back() {
    let settings = store();
    let camera = first_camera(&settings);
    let list = controls(&camera.id, &settings, true).expect("controls");
    assert!(!list.is_empty());
    for control in &list {
        eprintln!(
            "{} {} {} {}..={} step {} default {} current {} {:?}",
            control.id,
            control.name,
            control.kind,
            control.minimum,
            control.maximum,
            control.step,
            control.default,
            control.current,
            control.disabled_reason,
        );
    }
    // A writable integer control: brightness, else the first one.
    let writable = |control: &&CameraControl| {
        control.kind == "int"
            && control.disabled_reason.is_none()
            && control.maximum > control.minimum
    };
    let control = list
        .iter()
        .filter(writable)
        .find(|control| control.name == "Brightness")
        .or_else(|| list.iter().find(writable))
        .expect("a writable integer control");
    let original = control.current.clone();
    let step = i64::try_from(control.step).unwrap_or(1).max(1);
    let now = original.as_i64().expect("integer value");
    let wanted = if now + step <= control.maximum {
        now + step
    } else {
        now - step
    };
    let read_back = set_control(
        &camera.id,
        &control.id,
        &serde_json::json!(wanted),
        &settings,
    )
    .expect("write");
    assert_eq!(read_back, serde_json::json!(wanted), "{}", control.name);
    let again = controls(&camera.id, &settings, true).expect("controls");
    let stored = again
        .iter()
        .find(|item| item.id == control.id)
        .expect("control");
    assert_eq!(stored.current, serde_json::json!(wanted));
    assert_eq!(stored.saved_value, Some(serde_json::json!(wanted)));
    assert_eq!(stored.reapply_error, None);
    eprintln!("{} {}: {original} -> {read_back}", control.id, control.name);
    set_control(&camera.id, &control.id, &original, &settings).expect("restore");
    // A value out of the range is refused before the write (FR-CAP-006).
    let refused = set_control(
        &camera.id,
        &control.id,
        &serde_json::json!(control.maximum + step),
        &settings,
    );
    assert!(refused.is_err());
}

#[test]
#[ignore = "needs a camera"]
fn fr_cap_008_stalled_stream_ends_with_the_loss() {
    let settings = store();
    let camera = first_camera(&settings);
    let mut source = open(&camera.id, &settings).expect("open");
    for _ in 0..3 {
        source.next_frame().expect("frame");
    }
    // A paused source sends no frame: the stream must end within 1 s
    // (docs/21 Q-CAP-3), with the loss or with the error of the source.
    let stall = source.stall_handle();
    let stalled_at = std::thread::Builder::new()
        .name("test-stall".to_owned())
        .spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            let at = Instant::now();
            stall();
            at
        })
        .expect("stall thread");
    let error = loop {
        if let Err(error) = source.next_frame() {
            break error;
        }
    };
    let ended_at = Instant::now();
    let stalled_at = stalled_at.join().expect("stall thread");
    assert!(
        error.starts_with("Camera lost") || error.starts_with("Camera capture stopped"),
        "{error}"
    );
    let delay = ended_at.saturating_duration_since(stalled_at);
    assert!(delay < Duration::from_secs(1), "{delay:?}");
    eprintln!(
        "the stream ended {} ms after the pause: {error}",
        delay.as_millis()
    );
    drop(source);
    // The camera opens again after the loss.
    let mut again = open(&camera.id, &settings).expect("reopen");
    again.next_frame().expect("frame after the reopen");
}

#[test]
#[ignore = "needs a camera and an unplug during the test"]
fn fr_cap_008_unplugged_camera_ends_the_stream() {
    let settings = store();
    let camera = first_camera(&settings);
    let mut source = open(&camera.id, &settings).expect("open");
    let started = Instant::now();
    let mut last = Instant::now();
    let mut count = 0_u32;
    eprintln!("unplug the camera now");
    let error = loop {
        match source.next_frame() {
            Ok(_) => {
                count += 1;
                last = Instant::now();
                assert!(started.elapsed() < Duration::from_secs(60), "no unplug");
            }
            Err(error) => break error,
        }
    };
    let lost_after = last.elapsed();
    drop(source);
    eprintln!(
        "{count} frames, then after {} ms without a frame: {error}",
        lost_after.as_millis()
    );
    assert!(lost_after < Duration::from_secs(1), "NFR-REL-003");
    // The device watcher reads the presence every 500 ms. Windows removes
    // the interface a short time after the loss.
    let gone = wait_for(|| presence(&camera.id, &settings).is_none());
    eprintln!(
        "the interface list lost the camera {} ms after the loss",
        gone.as_millis()
    );
    eprintln!("connect the camera again now");
    let back = wait_for(|| presence(&camera.id, &settings).is_some());
    eprintln!("the camera is back after {} ms", back.as_millis());
    assert!(enumerate(&settings)
        .expect("camera list")
        .iter()
        .any(|item| item.id == camera.id));
    let mut again = open(&camera.id, &settings).expect("open after the reconnect");
    again.next_frame().expect("frame after the reconnect");
}

/// Waits up to 60 s for a condition; the time it took.
fn wait_for(condition: impl Fn() -> bool) -> Duration {
    let started = Instant::now();
    while !condition() {
        assert!(started.elapsed() < Duration::from_secs(60), "timeout");
        std::thread::sleep(Duration::from_millis(100));
    }
    started.elapsed()
}
