//! The Linux camera adapter (V4L2, docs/14 §8.1) and the camera pipeline
//! (capture, vision worker and preview threads, docs/08 §1).

use super::controls::{ControlInput, ControlKind, ControlSpec};
use super::debug::{DebugItem, DebugOutput};
use super::frame_time::{frame_time, v4l2_stamp};
use super::luma::{decode_luma, decode_luma_into, FrameGeometry};
use super::preview::{downscale_luma, PreviewLimits};
use super::{
    CameraCalibration, CameraCircleObservation, CameraControl, CameraDevice, CameraModeSetting,
    CameraSettingsStore, DetectionSnapshot, FrameSource, LatestLumaFrame, RawFrame, SourceFormat,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use v4l::{
    buffer::Type as BufferType,
    control::{Control, Value as ControlValue},
    frameinterval::FrameIntervalEnum,
    framesize::FrameSizeEnum,
    io::traits::CaptureStream,
    prelude::*,
    v4l2, v4l_sys,
    video::Capture,
    Format, FourCC, Fraction,
};

const NEXT_CTRL: u32 = 0x8000_0000;
const NEXT_COMPOUND: u32 = 0x4000_0000;

/// The device node of a camera id: by its id, or by its stored USB
/// identity after a renumbering (FR-CAP-001, FR-CAP-008).
fn node_path(id: &str, settings: &CameraSettingsStore) -> Result<PathBuf, String> {
    find_node(id, settings).map(|node| node.path)
}

/// The identity of the camera when its node is present.
pub fn presence(
    id: &str,
    settings: &CameraSettingsStore,
) -> Option<oosst_core::devices::identity::DeviceIdentity> {
    find_node(id, settings).ok().map(|node| node.identity)
}

fn find_node(id: &str, settings: &CameraSettingsStore) -> Result<super::nodes::Node, String> {
    super::nodes::check_id(id)?;
    super::nodes::list(&settings.identities())
        .into_iter()
        .find(|node| node.id == id)
        .ok_or_else(|| format!("Camera {id} is no longer connected"))
}

fn open_error(path: &Path, error: std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::PermissionDenied {
        format!(
            "Cannot open {}: permission denied. Add this user to the video group, then sign out and back in.",
            path.display()
        )
    } else {
        format!("Cannot open {}: {error}", path.display())
    }
}

pub fn enumerate(settings: &CameraSettingsStore) -> Vec<CameraDevice> {
    super::nodes::list(&settings.identities())
        .into_iter()
        .map(|node| {
            let path = node.path;
            let id = node.id;
            let name = if node.identity.name.is_empty() {
                id.clone()
            } else {
                node.identity.name.clone()
            };
            let identity = Some(node.identity);
            let usb_speed_mbps = node.speed_mbps;
            match Device::with_path(&path) {
                Ok(device) => match device.query_caps() {
                    Ok(caps) => {
                        let single_planar_capture = caps
                            .capabilities
                            .contains(v4l::capability::Flags::VIDEO_CAPTURE);
                        let has_capture_formats = device
                            .enum_formats()
                            .is_ok_and(|formats| !formats.is_empty());
                        let available = single_planar_capture && has_capture_formats;
                        CameraDevice {
                            id,
                            name,
                            path: path.display().to_string(),
                            bus: Some(caps.bus),
                            driver: Some(caps.driver),
                            available,
                            diagnostic: (!available).then(|| {
                                "This V4L2 node does not expose a supported video-capture stream"
                                    .to_owned()
                            }),
                            identity,
                            usb_speed_mbps,
                        }
                    }
                    Err(error) => CameraDevice {
                        id,
                        name,
                        path: path.display().to_string(),
                        bus: None,
                        driver: None,
                        available: false,
                        diagnostic: Some(error.to_string()),
                        identity,
                        usb_speed_mbps,
                    },
                },
                Err(error) => CameraDevice {
                    id,
                    name,
                    path: path.display().to_string(),
                    bus: None,
                    driver: None,
                    available: false,
                    diagnostic: Some(open_error(&path, error)),
                    identity,
                    usb_speed_mbps,
                },
            }
        })
        .collect()
}

pub fn modes(id: &str, settings: &CameraSettingsStore) -> Result<Value, String> {
    let node = find_node(id, settings)?;
    let path = node.path;
    let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
    let formats = device.enum_formats().map_err(|error| error.to_string())?;
    let formats = formats
        .into_iter()
        .map(|format| {
            let sizes = device
                .enum_framesizes(format.fourcc)
                .unwrap_or_default()
                .into_iter()
                .flat_map(|size| match size.size {
                    FrameSizeEnum::Discrete(discrete) => {
                        vec![(discrete.width, discrete.height)]
                    }
                    FrameSizeEnum::Stepwise(stepwise) => vec![
                        (stepwise.min_width, stepwise.min_height),
                        (stepwise.max_width, stepwise.max_height),
                    ],
                })
                .map(|(width, height)| {
                    let frame_rates = device
                        .enum_frameintervals(format.fourcc, width, height)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|interval| match interval.interval {
                            FrameIntervalEnum::Discrete(fraction) => json!({
                                "interval_numerator": fraction.numerator,
                                "interval_denominator": fraction.denominator,
                                "fps": fraction.denominator as f64 / fraction.numerator.max(1) as f64,
                            }),
                            FrameIntervalEnum::Stepwise(stepwise) => json!({
                                "interval_numerator": stepwise.min.numerator,
                                "interval_denominator": stepwise.min.denominator,
                                "fps": stepwise.min.denominator as f64 / stepwise.min.numerator.max(1) as f64,
                                "range": format!("{} to {} fps", stepwise.max.denominator as f64 / stepwise.max.numerator.max(1) as f64, stepwise.min.denominator as f64 / stepwise.min.numerator.max(1) as f64),
                            }),
                        })
                        .collect::<Vec<_>>();
                    json!({
                        "width": width,
                        "height": height,
                        "frame_rates": frame_rates,
                    })
                })
                .collect::<Vec<_>>();
            json!({
                "fourcc": format.fourcc.str().unwrap_or("????"),
                "description": format.description,
                "sizes": sizes,
            })
        })
        .collect::<Vec<_>>();
    Ok(super::bandwidth::annotate_modes(
        json!({"id": id, "formats": formats}),
        node.speed_mbps,
    ))
}

pub fn set_mode(
    id: &str,
    requested: &CameraModeSetting,
    settings: &CameraSettingsStore,
) -> Result<CameraModeSetting, String> {
    if requested.width == 0
        || requested.height == 0
        || requested.interval_numerator == 0
        || requested.interval_denominator == 0
    {
        return Err("Resolution and frame interval must be positive".to_owned());
    }
    let fourcc_bytes: [u8; 4] = requested
        .fourcc
        .as_bytes()
        .try_into()
        .map_err(|_| "Pixel format must be a four-character code".to_owned())?;
    let fourcc = FourCC::new(&fourcc_bytes);
    let path = node_path(id, settings)?;
    let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
    let supported_sizes = device
        .enum_framesizes(fourcc)
        .map_err(|error| error.to_string())?;
    if !supported_sizes.iter().any(|size| match &size.size {
        FrameSizeEnum::Discrete(discrete) => {
            discrete.width == requested.width && discrete.height == requested.height
        }
        FrameSizeEnum::Stepwise(stepwise) => {
            requested.width >= stepwise.min_width
                && requested.width <= stepwise.max_width
                && requested.height >= stepwise.min_height
                && requested.height <= stepwise.max_height
                && (requested.width - stepwise.min_width).is_multiple_of(stepwise.step_width.max(1))
                && (requested.height - stepwise.min_height)
                    .is_multiple_of(stepwise.step_height.max(1))
        }
    }) {
        return Err("Resolution is not supported for this pixel format".to_owned());
    }
    let supported_intervals = device
        .enum_frameintervals(fourcc, requested.width, requested.height)
        .map_err(|error| error.to_string())?;
    if !supported_intervals
        .iter()
        .any(|interval| match &interval.interval {
            FrameIntervalEnum::Discrete(fraction) => {
                fraction.numerator == requested.interval_numerator
                    && fraction.denominator == requested.interval_denominator
            }
            FrameIntervalEnum::Stepwise(stepwise) => {
                let numerator = requested.interval_numerator as u64;
                let denominator = requested.interval_denominator as u64;
                let value = numerator as f64 / denominator as f64;
                let minimum =
                    stepwise.min.numerator as f64 / stepwise.min.denominator.max(1) as f64;
                let maximum =
                    stepwise.max.numerator as f64 / stepwise.max.denominator.max(1) as f64;
                value >= minimum && value <= maximum
            }
        })
    {
        return Err("Frame rate is not supported for this pixel format and resolution".to_owned());
    }

    let _ = controls(id, settings)?;
    let format = device
        .set_format(&Format::new(requested.width, requested.height, fourcc))
        .map_err(|error| error.to_string())?;
    if format.width != requested.width
        || format.height != requested.height
        || format.fourcc != fourcc
    {
        return Err(format!("Driver selected a different camera mode: {format}"));
    }
    let parameters = device
        .set_params(&v4l::video::capture::Parameters::new(Fraction::new(
            requested.interval_numerator,
            requested.interval_denominator,
        )))
        .map_err(|error| error.to_string())?;
    let actual = CameraModeSetting {
        fourcc: format.fourcc.str().unwrap_or("????").to_owned(),
        width: format.width,
        height: format.height,
        interval_numerator: parameters.interval.numerator,
        interval_denominator: parameters.interval.denominator,
    };
    if settings.mode_for(id).as_ref() != Some(&actual) {
        settings.save_mode(id, actual.clone())?;
    }
    Ok(actual)
}

pub fn preview_frame(id: &str, settings: &CameraSettingsStore) -> Result<Vec<u8>, String> {
    if let Some(simulator) = super::simulator_for(settings, id)? {
        return crate::sim::camera::preview_jpeg(simulator);
    }
    let selected_mode = match settings.mode_for(id) {
        Some(mode) => mode,
        None => default_mode(id, settings)?,
    };
    let selected_mode = set_mode(id, &selected_mode, settings)?;
    let path = node_path(id, settings)?;
    let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
    let fourcc_bytes: [u8; 4] = selected_mode
        .fourcc
        .as_bytes()
        .try_into()
        .map_err(|_| "Saved pixel format is invalid".to_owned())?;
    let requested = Format::new(
        selected_mode.width,
        selected_mode.height,
        FourCC::new(&fourcc_bytes),
    );
    let format = device
        .set_format(&requested)
        .map_err(|error| format!("Could not select the saved camera mode: {error}"))?;
    if format.fourcc.str().unwrap_or("") != selected_mode.fourcc {
        return Err(format!(
            "Driver selected {} instead of the saved {} mode",
            format.fourcc.str().unwrap_or("unknown format"),
            selected_mode.fourcc
        ));
    }
    let mut stream = MmapStream::with_buffers(&device, BufferType::VideoCapture, 2)
        .map_err(|error| format!("Could not start camera stream: {error}"))?;
    stream.set_timeout(Duration::from_secs(2));
    for attempt in 1..=8 {
        let (buffer, metadata) = stream
            .next()
            .map_err(|error| format!("Could not capture a camera frame: {error}"))?;
        let bytes_used = (metadata.bytesused as usize).min(buffer.len());
        if bytes_used == 0 {
            tracing::warn!(camera = id, attempt, "Retrying empty camera frame");
            continue;
        }
        match encode_preview_jpeg(
            &buffer[..bytes_used],
            &FrameGeometry {
                width: format.width,
                height: format.height,
                stride: format.stride,
                fourcc: &selected_mode.fourcc,
                y16_bits: settings.tracking.app.load().camera.y16_bits,
            },
            preview_quality(settings),
        ) {
            Ok(frame) => return Ok(frame),
            Err(error) if error.starts_with("Camera returned an incomplete") => {
                tracing::warn!(camera = id, attempt, %error, "Retrying incomplete camera frame");
                continue;
            }
            Err(error) => return Err(error),
        }
    }
    Err("Camera did not return a complete frame after eight captures".to_owned())
}

/// The next preview time: `interval` (`preview.max_fps`) after the last
/// one, or after `captured_at` when the capture stalled.
fn advance_preview_deadline(
    deadline: Duration,
    captured_at: Duration,
    interval: Duration,
) -> Duration {
    let next = deadline + interval;
    if next <= captured_at {
        captured_at + interval
    } else {
        next
    }
}

fn push_latest<T>(queue: &crossbeam_queue::ArrayQueue<T>, item: T) -> bool {
    queue.force_push(item).is_some()
}

/// The V4L2 capture stream of one device (memory-mapped buffers).
struct V4l2Source {
    _device: Device,
    stream: MmapStream<'static>,
    /// The exposure read-back, kept current by a poller thread.
    exposure: ExposurePoller,
    format: SourceFormat,
    /// False until the first frame arrives. The first frame can take
    /// longer (camera start), so it has [`FIRST_FRAME_TIMEOUT`].
    streaming: bool,
    /// The bandwidth error text of this mode, made at open (FR-CAP-002).
    bandwidth_message: String,
}

/// `V4L2_CID_EXPOSURE_ABSOLUTE`, in units of 100 µs.
const EXPOSURE_ABSOLUTE: u32 = 0x009a_0902;

/// The interval between two exposure read-backs. Auto exposure changes the
/// exposure slowly.
const EXPOSURE_READ_INTERVAL: Duration = Duration::from_secs(1);

/// The value of [`ExposurePoller`] when the exposure is not known.
const EXPOSURE_UNKNOWN: u32 = u32::MAX;

/// The exposure read-back, µs, of the device with `EXPOSURE_ABSOLUTE` in
/// units of 100 µs. `None` means that the device has no absolute exposure
/// control or that the read failed.
fn read_exposure_us(device: &Device) -> Option<u32> {
    match device.control(EXPOSURE_ABSOLUTE) {
        Ok(Control {
            value: ControlValue::Integer(value),
            ..
        }) => u32::try_from(value.saturating_mul(100))
            .ok()
            .filter(|&exposure_us| exposure_us != EXPOSURE_UNKNOWN),
        _ => None,
    }
}

/// Reads the exposure control on its own thread (FR-CAP-003). A control
/// read is a USB control transfer, so the capture thread must not do it
/// (A4). The capture thread only loads the last value.
struct ExposurePoller {
    exposure_us: std::sync::Arc<std::sync::atomic::AtomicU32>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl ExposurePoller {
    /// Reads the exposure once, then starts the poller on a second handle
    /// of the device node at `path`. Without a second handle, the value
    /// stays at the first read.
    fn start(device: &Device, path: &std::path::Path) -> Self {
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
        use std::sync::Arc;
        let exposure_us = Arc::new(AtomicU32::new(
            read_exposure_us(device).unwrap_or(EXPOSURE_UNKNOWN),
        ));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = match Device::with_path(path) {
            Ok(control_device) => {
                let (value, stop) = (Arc::clone(&exposure_us), Arc::clone(&stop));
                std::thread::Builder::new()
                    .name("camera-exposure".to_owned())
                    .spawn(move || {
                        while !stop.load(Ordering::Relaxed) {
                            std::thread::park_timeout(EXPOSURE_READ_INTERVAL);
                            if stop.load(Ordering::Relaxed) {
                                break;
                            }
                            let read = read_exposure_us(&control_device);
                            value.store(read.unwrap_or(EXPOSURE_UNKNOWN), Ordering::Relaxed);
                        }
                    })
                    .map_err(|error| {
                        tracing::warn!(%error, "Could not start the exposure poller");
                    })
                    .ok()
            }
            Err(error) => {
                tracing::warn!(%error, "Could not open the camera for exposure read-back");
                None
            }
        };
        Self {
            exposure_us,
            stop,
            thread,
        }
    }

    /// The last exposure read-back, µs. It never waits.
    fn exposure_us(&self) -> Option<u32> {
        let value = self.exposure_us.load(std::sync::atomic::Ordering::Relaxed);
        (value != EXPOSURE_UNKNOWN).then_some(value)
    }
}

impl Drop for ExposurePoller {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            if thread.join().is_err() {
                tracing::warn!("The exposure poller stopped with a panic");
            }
        }
    }
}

/// The CLOCK_MONOTONIC time now, µs. V4L2 buffer timestamps with
/// `V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC` use this clock.
#[allow(clippy::useless_conversion)] // `time_t` and `c_long` are i32 on some targets.
fn monotonic_now_us() -> Option<i64> {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `now` is a valid, writable timespec for the whole call.
    let result = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) };
    (result == 0).then(|| i64::from(now.tv_sec) * 1_000_000 + i64::from(now.tv_nsec) / 1_000)
}

/// The station instant at `t_us` on the session clock that starts at
/// `origin` (A7).
fn session_instant(origin: std::time::Instant, t_us: i64) -> std::time::Instant {
    let offset = Duration::from_micros(t_us.unsigned_abs());
    if t_us >= 0 {
        origin + offset
    } else {
        origin.checked_sub(offset).unwrap_or(origin)
    }
}

/// The time from `origin` to `at` on the session clock, µs.
fn session_us(origin: std::time::Instant, at: std::time::Instant) -> i64 {
    i64::try_from(at.saturating_duration_since(origin).as_micros()).unwrap_or(i64::MAX)
}

/// The longest wait for the first frame after the stream starts.
const FIRST_FRAME_TIMEOUT: Duration = Duration::from_secs(2);

/// The longest wait for a frame after the first frame: four frame
/// periods, from 300 ms to 800 ms. A stall longer than this is a lost
/// camera, so the station detects a disconnect within 1 s (NFR-REL-003).
pub(super) fn lost_timeout(period_us: i64) -> Duration {
    Duration::from_micros((period_us.max(1) as u64).saturating_mul(4))
        .clamp(Duration::from_millis(300), Duration::from_millis(800))
}

/// The error text of a failed frame wait (FR-CAP-002, FR-CAP-008).
fn capture_error(error: &std::io::Error, timeout: Duration, bandwidth_message: &str) -> String {
    match error.raw_os_error() {
        Some(libc::ENOSPC) => bandwidth_message.to_owned(),
        Some(libc::ENODEV) | Some(libc::ENXIO) => {
            "Camera disconnected: the device node is gone".to_owned()
        }
        _ if error.kind() == std::io::ErrorKind::TimedOut => {
            format!("Camera lost: no frame for {} ms", timeout.as_millis())
        }
        _ => format!("Camera capture stopped: {error}"),
    }
}

impl FrameSource for V4l2Source {
    fn format(&self) -> &SourceFormat {
        &self.format
    }

    fn next_frame(&mut self) -> Result<RawFrame, String> {
        let timeout = if self.streaming {
            lost_timeout(self.format.period_us)
        } else {
            FIRST_FRAME_TIMEOUT
        };
        let frame = self
            .stream
            .next()
            .map(|(buffer, metadata)| {
                let arrived_at = std::time::Instant::now();
                let bytes_used = (metadata.bytesused as usize).min(buffer.len());
                RawFrame {
                    bytes: buffer[..bytes_used].to_vec(),
                    sequence: metadata.sequence,
                    stamp: v4l2_stamp(
                        metadata.flags.bits(),
                        metadata.timestamp.sec,
                        metadata.timestamp.usec,
                    ),
                    exposure_us: None,
                    arrived_at,
                }
            })
            .map_err(|error| capture_error(&error, timeout, &self.bandwidth_message))?;
        if !self.streaming {
            self.streaming = true;
            self.stream.set_timeout(lost_timeout(self.format.period_us));
        }
        let mut frame = frame;
        frame.exposure_us = self.exposure.exposure_us();
        Ok(frame)
    }

    fn driver_origin_us(&self, origin: std::time::Instant) -> Option<i64> {
        let now = std::time::Instant::now();
        let monotonic_us = monotonic_now_us()?;
        Some(monotonic_us - session_us(origin, now))
    }
}

/// The start mode of a camera without a saved mode: a mode that the
/// device reports, chosen with the `camera.*` schema keys (FR-CAP-002, A3).
fn default_mode(id: &str, settings: &CameraSettingsStore) -> Result<CameraModeSetting, String> {
    let report = modes(id, settings)?;
    super::mode_choice::choose(&report, &settings.tracking.app.load().camera)
        .ok_or_else(|| "The camera reports no capture mode".to_owned())
}

/// Opens the device in its saved mode: the simulator camera in
/// simulator mode, else the V4L2 node.
fn open_source(id: &str, settings: &CameraSettingsStore) -> Result<Box<dyn FrameSource>, String> {
    if let Some(simulator) = super::simulator_for(settings, id)? {
        let mode = settings.mode_for(id).unwrap_or_else(|| simulator.mode());
        let source = crate::sim::camera::open(simulator, &mode)?;
        // The device forgets its values when it loses power (FR-CAP-007);
        // `camera.reapply_on_open` false keeps the device values.
        if reapply_on_open(settings) {
            simulator.set_reapply_errors(super::devices::reapply_simulated(simulator, settings));
        }
        return Ok(source);
    }
    let selected_mode = match settings.mode_for(id) {
        Some(mode) => mode,
        None => default_mode(id, settings)?,
    };
    let selected_mode = set_mode(id, &selected_mode, settings)?;
    let node = find_node(id, settings)?;
    if let Err(error) = settings.refresh_identity(id, &node.identity) {
        tracing::warn!(camera = id, %error, "Could not store the camera identity");
    }
    let bandwidth_message = super::bandwidth::insufficient_message(
        &selected_mode,
        &modes(id, settings).unwrap_or(Value::Null),
        node.speed_mbps,
    );
    let path = node.path;
    let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
    let fourcc_bytes: [u8; 4] = selected_mode
        .fourcc
        .as_bytes()
        .try_into()
        .map_err(|_| "Saved pixel format is invalid".to_owned())?;
    let format = device
        .set_format(&Format::new(
            selected_mode.width,
            selected_mode.height,
            FourCC::new(&fourcc_bytes),
        ))
        .map_err(|error| format!("Could not open the saved camera mode: {error}"))?;
    let mut stream =
        MmapStream::with_buffers(&device, BufferType::VideoCapture, buffer_count(settings))
            .map_err(|error| format!("Could not start camera stream: {error}"))?;
    stream.set_timeout(FIRST_FRAME_TIMEOUT);
    let exposure = ExposurePoller::start(&device, &path);
    Ok(Box::new(V4l2Source {
        _device: device,
        exposure,
        stream,
        streaming: false,
        bandwidth_message,
        format: SourceFormat {
            width: format.width,
            height: format.height,
            stride: format.stride,
            fourcc: selected_mode.fourcc.clone(),
            period_us: nominal_period_us(&selected_mode),
        },
    }))
}

enum PreviewFrame {
    Jpeg(Vec<u8>),
    Luma(std::sync::Arc<LatestLumaFrame>),
}

pub fn stream_preview(
    id: &str,
    settings: &CameraSettingsStore,
    frames: tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    limits: PreviewLimits,
) -> Result<(), String> {
    stream_pipeline(id, settings, frames, false, None, limits)
}

pub fn ensure_session_capture(
    id: String,
    settings: std::sync::Arc<CameraSettingsStore>,
) -> Result<(), String> {
    if let Some(counters) = settings
        .performance
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&id)
        .cloned()
    {
        if counters.elapsed_us.load(Ordering::Acquire) == 0 {
            counters.session_capture.store(true, Ordering::Release);
            return Ok(());
        }
    }
    let (ready, result) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let (sender, receiver) = tokio::sync::mpsc::channel(2);
        drop(receiver);
        if let Err(error) = stream_pipeline(
            &id,
            &settings,
            sender,
            true,
            Some(&ready),
            PreviewLimits::default(),
        ) {
            let _ = ready.try_send(Err(error.clone()));
            tracing::warn!(camera=id, %error, "Session camera capture failed");
        }
    });
    result
        .recv_timeout(Duration::from_secs(5))
        .map_err(|error| error.to_string())?
}

/// The configured detector fusion (docs/08 §5; default cascade: D1
/// detects, D2 refines, D3 when D1 finds nothing). Each method is timed
/// with the monotonic clock for the performance endpoint (FR-SET-004).
fn build_detector(
    app: &oosst_core::settings::Settings,
) -> oosst_core::vision::fusion::FusedDetector {
    let base = std::time::Instant::now();
    oosst_core::vision::fusion::FusedDetector::new(
        app.detector.clone(),
        vec![
            Box::new(oosst_core::vision::live_d1::LiveD1::new(
                app.d1.clone(),
                None,
            )),
            Box::new(oosst_core::vision::d2::D2::from_settings(app)),
            Box::new(oosst_core::vision::d3::D3::from_settings(app)),
        ],
    )
    .with_clock(Box::new(move || {
        u64::try_from(base.elapsed().as_micros()).unwrap_or(u64::MAX)
    }))
}

/// Whether two settings documents configure the same detectors, so
/// detector work counters stay comparable across a rebuild.
fn same_detection(
    left: &oosst_core::settings::Settings,
    right: &oosst_core::settings::Settings,
) -> bool {
    left.detector == right.detector
        && left.d1 == right.d1
        && left.d2 == right.d2
        && left.d3 == right.d3
}

/// Nominal frame period of a camera mode, µs (1/30 s when the driver
/// reports a degenerate interval).
fn nominal_period_us(mode: &CameraModeSetting) -> i64 {
    let period = 1_000_000.0 * f64::from(mode.interval_numerator)
        / f64::from(mode.interval_denominator.max(1));
    if period.is_finite() && period >= 1.0 {
        period.round() as i64
    } else {
        33_333
    }
}

/// Tracker configuration from the app settings and, during a camera
/// session, the session target's calibration: the current version, else
/// the camera calibration (docs/10 §4.2).
fn tracker_config(
    settings: &CameraSettingsStore,
    device_id: &str,
    app: &oosst_core::settings::Settings,
    target_id: Option<&String>,
    period_us: i64,
    size: (u32, u32),
    measure_radius: bool,
) -> oosst_core::vision::TrackerConfig {
    // The scale lock measures the radius, so it does not hold it
    // (FR-CAL-004).
    let scale = settings.tracker_scale(
        device_id,
        target_id.map(String::as_str),
        size,
        measure_radius,
    );
    oosst_core::vision::TrackerConfig::from_settings(app, period_us, scale)
        .or_else(|error| {
            tracing::warn!(?error, "invalid tracking settings; using defaults");
            oosst_core::vision::TrackerConfig::from_settings(
                &oosst_core::settings::Settings::default(),
                period_us,
                scale,
            )
        })
        // Invariant: default settings with a positive period are valid
        // (nominal_period_us never returns < 1).
        .expect("default tracker configuration")
}

fn stream_pipeline(
    id: &str,
    settings: &CameraSettingsStore,
    frames: tokio::sync::mpsc::Sender<Result<Vec<u8>, String>>,
    session_capture: bool,
    ready: Option<&std::sync::mpsc::SyncSender<Result<(), String>>>,
    limits: PreviewLimits,
) -> Result<(), String> {
    let starting = settings
        .capture_start
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let existing = settings
        .performance
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(id)
        .cloned();
    if let Some(counters) =
        existing.filter(|counters| counters.elapsed_us.load(Ordering::Acquire) == 0)
    {
        if session_capture {
            counters.session_capture.store(true, Ordering::Release);
            if let Some(ready) = ready {
                let _ = ready.send(Ok(()));
            }
            return Ok(());
        }
        drop(starting);
        while !frames.is_closed() && counters.elapsed_us.load(Ordering::Acquire) == 0 {
            if let Some(frame) = counters.latest_frame.load_full() {
                if frame.arrived_at.elapsed() <= Duration::from_millis(100) {
                    let jpeg = encode_limited_jpeg(
                        &frame.luma,
                        frame.width,
                        frame.height,
                        preview_quality(settings),
                        limits,
                    )?;
                    // A client that shares the running capture counts in
                    // `preview_sent` too, so diagnostics show each preview
                    // frame (FR-COACH-002).
                    if frames.try_send(Ok(jpeg)).is_ok() {
                        counters.preview_sent.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            std::thread::park_timeout(limits.interval());
        }
        // The capture that this client shared stopped (its owner left)
        // while this client still reads: this client starts the capture.
        if !frames.is_closed() {
            return stream_pipeline(id, settings, frames, false, None, limits);
        }
        return Ok(());
    }
    let mut source = open_source(id, settings)?;
    let format = source.format().clone();
    let started_at = std::time::Instant::now();
    // The session clock of the frames starts at `started_at` (A7).
    let driver_origin_us = source.driver_origin_us(started_at);
    let running = AtomicBool::new(true);
    let counters = settings.start_performance(id);
    counters
        .session_capture
        .store(session_capture, Ordering::Release);
    counters
        .period_us
        .store(format.period_us, Ordering::Relaxed);
    // The link state follows the selected camera only (FR-CAP-008).
    let selected = settings.snapshot().selected_device_id.as_deref() == Some(id);
    drop(starting);
    if let Some(ready) = ready {
        let _ = ready.send(Ok(()));
    }
    let captured = crossbeam_queue::ArrayQueue::<RawFrame>::new(3);
    let preview = crossbeam_queue::ArrayQueue::<PreviewFrame>::new(1);
    let debug = crossbeam_queue::ArrayQueue::<DebugItem>::new(super::debug::QUEUE_FRAMES);
    let demand = &settings.tracking.debug;
    let result = std::thread::scope(|scope| {
        let running = &running;
        let counters = counters.as_ref();
        let captured = &captured;
        let preview = &preview;
        let debug = &debug;
        let fourcc = &format.fourcc;
        let period_us = format.period_us;
        scope.spawn(move || {
            let mut app = settings.tracking.app.load_full();
            let mut target = settings.tracking.target_id.load_full();
            let measure_radius = &settings.tracking.measure_radius;
            let mut measuring = measure_radius.load(Ordering::Acquire);
            // A new calibration version rebuilds the configuration
            // (FR-CAL-015). Only the `Arc` is compared (A4).
            let mut versions = settings.calibration_versions();
            let mut tracker = oosst_core::vision::Tracker::new(tracker_config(
                settings,
                id,
                &app,
                target.as_deref(),
                period_us,
                (format.width, format.height),
                measuring,
            ));
            // The scale hints are visible in diagnostics (docs/10 §4.2).
            let mut scale = tracker.config().scale;
            counters
                .tracker_scale
                .store(Some(std::sync::Arc::new(scale)));
            let mut detector = build_detector(&app);
            // The luma buffer of the next frame. It is the buffer of an
            // earlier frame when no reader holds that frame (A4).
            let mut spare_luma = Vec::new();
            // Frame means for the flicker check (FR-PAR-011). The report is
            // made every 25 frames; the mean uses every 8th pixel (A4).
            let mut flicker = oosst_core::vision::flicker::FlickerDetector::default();
            let mut flicker_frames = 0_u32;
            while running.load(Ordering::Acquire) || !captured.is_empty() {
                let Some(frame) = captured.pop() else {
                    std::thread::park_timeout(Duration::from_millis(1));
                    continue;
                };
                let processing_started_at = std::time::Instant::now();
                let (now_app, now_target, now_measuring, now_versions) = (
                    settings.tracking.app.load_full(),
                    settings.tracking.target_id.load_full(),
                    measure_radius.load(Ordering::Acquire),
                    settings.calibration_versions(),
                );
                if !std::sync::Arc::ptr_eq(&now_app, &app)
                    || now_target != target
                    || now_measuring != measuring
                    || !std::sync::Arc::ptr_eq(&now_versions, &versions)
                {
                    if !std::sync::Arc::ptr_eq(&now_app, &app) {
                        let kept = same_detection(&now_app, &app).then(|| detector.stats());
                        detector = build_detector(&now_app);
                        // Counters restart when the detection settings
                        // change, so they show the new choice's cost.
                        if let Some(stats) = kept {
                            detector.restore_stats(stats);
                        }
                    }
                    (app, target, measuring, versions) =
                        (now_app, now_target, now_measuring, now_versions);
                    tracker.set_config(tracker_config(
                        settings,
                        id,
                        &app,
                        target.as_deref(),
                        period_us,
                        (format.width, format.height),
                        measuring,
                    ));
                    if tracker.config().scale != scale {
                        scale = tracker.config().scale;
                        counters
                            .tracker_scale
                            .store(Some(std::sync::Arc::new(scale)));
                    }
                }
                let mut luma = std::mem::take(&mut spare_luma);
                let geometry = FrameGeometry {
                    width: format.width,
                    height: format.height,
                    stride: format.stride,
                    fourcc,
                    y16_bits: app.camera.y16_bits,
                };
                if decode_luma_into(&frame.bytes, &geometry, &mut luma).is_err() {
                    counters.decode_errors.fetch_add(1, Ordering::Relaxed);
                    spare_luma = luma;
                    continue;
                }
                let Some(luma_frame) =
                    oosst_core::vision::LumaFrame::packed(format.width, format.height, &luma)
                else {
                    counters.decode_errors.fetch_add(1, Ordering::Relaxed);
                    spare_luma = luma;
                    continue;
                };
                let sequence = u64::from(frame.sequence);
                // Mid-exposure driver time, else the arrival time with the
                // fallback counted (FR-CAP-003).
                let time = frame_time(
                    frame.stamp,
                    frame.exposure_us,
                    driver_origin_us,
                    session_us(started_at, frame.arrived_at),
                );
                counters.count_frame_time(&time);
                // `record-raw` (FR-DATA-009): a copy of the frame as captured
                // goes to the bounded recorder queue; it never waits (A4).
                if let Some(tap) = settings.recorder.load().as_ref() {
                    if let Some(pixel) = oosst_core::dataset::FrameFormat::from_fourcc(fourcc) {
                        tap.push_frame(
                            started_at,
                            oosst_core::dataset::FrameRecord {
                                t_us: time.t_us,
                                seq: sequence,
                                width: format.width,
                                height: format.height,
                                format: pixel,
                                exposure_us: frame.exposure_us.unwrap_or(0),
                                bytes: frame.bytes.clone(),
                            },
                        );
                    }
                }
                if let Some(mean) = oosst_core::vision::flicker::subsampled_mean(
                    &luma,
                    format.width as usize,
                    format.height as usize,
                    8,
                ) {
                    flicker.push(time.t_us, mean);
                    flicker_frames = flicker_frames.wrapping_add(1);
                    if flicker_frames.is_multiple_of(25) {
                        let report = flicker.report(app.ui.footer.flicker_warn_pct);
                        counters.flicker.store(report.map(std::sync::Arc::new));
                    }
                }
                // One atomic read; no debug work without a client mode
                // (FR-DET-012, A4).
                let debug_request = demand.request();
                if let Some(request) = debug_request {
                    detector.request_debug(request);
                }
                let released = tracker.process(&luma_frame, time.t_us, sequence, &detector, None);
                // Image quality of the held circle in this frame (FR-CAL-003),
                // with the flicker report every 25 frames.
                if flicker_frames.is_multiple_of(25) {
                    if let Some(held) = released.held {
                        let quality = oosst_core::vision::quality::image_quality(
                            &luma_frame,
                            f64::from(held.u_px),
                            f64::from(held.v_px),
                            f64::from(held.r_px),
                            frame.exposure_us.map(f64::from),
                        );
                        counters
                            .image_quality
                            .store(Some(std::sync::Arc::new(quality)));
                    }
                }
                if let Some(frame) = debug_request.and_then(|_| detector.take_debug()) {
                    counters.debug.frames.fetch_add(1, Ordering::Relaxed);
                    let item = DebugItem {
                        seq: sequence,
                        t_us: time.t_us,
                        width: format.width,
                        height: format.height,
                        frame,
                    };
                    if push_latest(debug, item) {
                        counters.debug.dropped.fetch_add(1, Ordering::Relaxed);
                    }
                }
                counters.processing_us.fetch_add(
                    processing_started_at.elapsed().as_micros() as u64,
                    Ordering::Relaxed,
                );
                counters.processed.fetch_add(1, Ordering::Relaxed);
                // Released samples lag one frame (spike look-ahead). The
                // sample time is the frame time of its own frame.
                counters.record_released(
                    &released,
                    |t_us| session_instant(started_at, t_us),
                    (format.width, format.height),
                );
                counters
                    .tracker
                    .store(Some(std::sync::Arc::new(*tracker.counters())));
                counters
                    .detection
                    .store(Some(std::sync::Arc::new(DetectionSnapshot::of(&detector))));
                counters
                    .last_driver_timestamp_us
                    .store(frame.stamp.map_or(0, |stamp| stamp.t_us), Ordering::Relaxed);
                let latest = std::sync::Arc::new(LatestLumaFrame {
                    luma,
                    width: format.width,
                    height: format.height,
                    arrived_at: frame.arrived_at,
                });
                // An MJPEG frame goes to the preview as the camera sent it
                // when it is not wider than the client limit.
                let preview_frame = if fourcc == "MJPG" && format.width <= limits.max_width {
                    PreviewFrame::Jpeg(frame.bytes)
                } else {
                    PreviewFrame::Luma(std::sync::Arc::clone(&latest))
                };
                if push_latest(preview, preview_frame) {
                    counters.preview_superseded.fetch_add(1, Ordering::Relaxed);
                }
                // Push the preview first: it releases the preview's
                // reference to the earlier frame, so its buffer is free
                // for the next frame more often.
                if let Some(previous) = counters.latest_frame.swap(Some(latest)) {
                    if let Ok(previous) = std::sync::Arc::try_unwrap(previous) {
                        spare_luma = previous.luma;
                    }
                }
            }
        });
        let preview_sender = frames.clone();
        // The preview thread also sends the debug data (FR-DET-012). It
        // runs while a preview client or a debug client is present.
        scope.spawn(move || {
            let mut next_preview_at = Duration::ZERO;
            let mut debug_output = DebugOutput::default();
            while running.load(Ordering::Acquire) {
                let open = !preview_sender.is_closed();
                if !open && demand.request().is_none() && debug.is_empty() {
                    std::thread::park_timeout(Duration::from_millis(40));
                    continue;
                }
                debug_output.collect(debug, &counters.debug);
                let now = started_at.elapsed();
                let ready = (open && !preview.is_empty()) || debug_output.has_pending();
                if now < next_preview_at || !ready {
                    std::thread::park_timeout(Duration::from_millis(1));
                    continue;
                }
                debug_output.publish(now, demand, &counters.debug, |item| {
                    settings.calibrated_centres(id, item.width, item.height)
                });
                next_preview_at = advance_preview_deadline(next_preview_at, now, limits.interval());
                let Some(frame) = preview.pop().filter(|_| open) else {
                    continue;
                };
                let jpeg = match frame {
                    PreviewFrame::Jpeg(bytes) => Ok(bytes),
                    PreviewFrame::Luma(frame) => encode_limited_jpeg(
                        &frame.luma,
                        frame.width,
                        frame.height,
                        preview_quality(settings),
                        limits,
                    ),
                };
                match jpeg {
                    Ok(jpeg) => {
                        if preview_sender.try_send(Ok(jpeg)).is_ok() {
                            counters.preview_sent.fetch_add(1, Ordering::Relaxed);
                        } else {
                            counters.backpressure_drops.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    Err(_) => {
                        counters.preview_errors.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        });
        let mut previous_sequence: Option<u32> = None;
        let mut rate = oosst_core::devices::rate::RateMeter::default();
        let mut last_arrival: Option<std::time::Instant> = None;
        let capture_result = loop {
            if frames.is_closed() && !counters.session_capture.load(Ordering::Acquire) {
                break Ok(());
            }
            let frame = match source.next_frame() {
                Ok(frame) => frame,
                Err(error) => break Err(error),
            };
            if last_arrival.is_none() && selected {
                settings.link.connected(id);
            }
            last_arrival = Some(frame.arrived_at);
            // Delivered rate over the last 2 s (FR-CAP-012); no allocation.
            rate.push(
                i64::try_from(
                    frame
                        .arrived_at
                        .saturating_duration_since(started_at)
                        .as_micros(),
                )
                .unwrap_or(i64::MAX),
            );
            counters
                .delivered_fps_bits
                .store(rate.fps().unwrap_or(f64::NAN).to_bits(), Ordering::Relaxed);
            if let Some(previous) = previous_sequence {
                let distance = frame.sequence.wrapping_sub(previous);
                if distance > 1 && distance < u32::MAX / 2 {
                    counters
                        .driver_gaps
                        .fetch_add(u64::from(distance - 1), Ordering::Relaxed);
                }
            }
            previous_sequence = Some(frame.sequence);
            counters.captured.fetch_add(1, Ordering::Relaxed);
            if push_latest(captured, frame) {
                counters.pipeline_drops.fetch_add(1, Ordering::Relaxed);
            }
        };
        running.store(false, Ordering::Release);
        match &capture_result {
            Err(error) => {
                counters
                    .error
                    .store(Some(std::sync::Arc::new(error.clone())));
                if selected {
                    settings.link.lost(id, error, last_arrival);
                }
            }
            Ok(()) if selected => settings.link.idle(),
            Ok(()) => {}
        }
        capture_result
    });
    // Close the device before the end mark: a preview client that shared
    // this capture then opens the device again (see the shared branch).
    drop(source);
    let elapsed_s = started_at.elapsed().as_secs_f64();
    counters
        .elapsed_us
        .store(started_at.elapsed().as_micros() as u64, Ordering::Release);
    let processed = counters.processed.load(Ordering::Relaxed);
    tracing::info!(
        camera = id,
        capture_fps = counters.captured.load(Ordering::Relaxed) as f64 / elapsed_s,
        processing_fps = processed as f64 / elapsed_s,
        preview_fps = counters.preview_sent.load(Ordering::Relaxed) as f64 / elapsed_s,
        processing_mean_us = counters.processing_us.load(Ordering::Relaxed) / processed.max(1),
        driver_gaps = counters.driver_gaps.load(Ordering::Relaxed),
        pipeline_drops = counters.pipeline_drops.load(Ordering::Relaxed),
        decode_errors = counters.decode_errors.load(Ordering::Relaxed),
        preview_superseded = counters.preview_superseded.load(Ordering::Relaxed),
        backpressure_drops = counters.backpressure_drops.load(Ordering::Relaxed),
        "Camera pipeline stopped"
    );
    result
}

/// Full-frame search with the configured detector cascade (the same
/// detectors and settings as live tracking, so the radius recorded at
/// scale lock matches what the tracker measures).
pub fn detect_target(
    id: &str,
    settings: &CameraSettingsStore,
) -> Result<Option<CameraCircleObservation>, String> {
    let frame = match settings.active_frame_for(id)? {
        Some(frame) => frame,
        None => {
            let jpeg = preview_frame(id, settings)?;
            let luma = image::load_from_memory(&jpeg)
                .map_err(|error| format!("Could not decode camera frame: {error}"))?
                .into_luma8();
            std::sync::Arc::new(LatestLumaFrame {
                width: luma.width(),
                height: luma.height(),
                luma: luma.into_raw(),
                arrived_at: std::time::Instant::now(),
            })
        }
    };
    let luma = oosst_core::vision::LumaFrame::packed(frame.width, frame.height, &frame.luma)
        .ok_or("Camera frame has an unexpected size")?;
    let app = settings.tracking.app.load_full();
    let found = oosst_core::vision::Detector::detect(
        &build_detector(&app),
        &luma,
        &luma.full_roi(),
        &oosst_core::vision::Hints::default(),
    );
    Ok(found.first().map(|circle| CameraCircleObservation {
        image_width: frame.width,
        image_height: frame.height,
        center_x_px: circle.u,
        center_y_px: circle.v,
        radius_px: circle.r,
        confidence: circle.confidence,
    }))
}

pub fn lock_scale(
    id: &str,
    target_id: &str,
    black_diameter_mm: f64,
    settings: &CameraSettingsStore,
) -> Result<CameraCalibration, String> {
    if !black_diameter_mm.is_finite() || black_diameter_mm <= 0.0 {
        return Err("Target black diameter must be positive".to_owned());
    }
    let observation = detect_target(id, settings)?.ok_or_else(|| {
        "No dark circular target found; adjust lighting, focus or the detection threshold"
            .to_owned()
    })?;
    let px_per_nominal_mm =
        oosst_core::scale_from_black_diameter(observation.radius_px, black_diameter_mm)
            .map_err(|error| format!("Scale lock failed: {error:?}"))?;
    let calibration = CameraCalibration {
        target_id: target_id.to_owned(),
        px_per_nominal_mm,
        image_width: observation.image_width,
        image_height: observation.image_height,
        zero_x_mm: 0.0,
        zero_y_mm: 0.0,
        quality_warning: scale_quality_warning(&observation),
        radius_px: Some(observation.radius_px),
        saved_unix_ms: Some(super::unix_ms_now()),
    };
    settings.save_calibration(id, calibration.clone())?;
    Ok(calibration)
}

pub fn set_zero(
    id: &str,
    target_id: &str,
    zero_x_mm: f64,
    zero_y_mm: f64,
    settings: &CameraSettingsStore,
) -> Result<CameraCalibration, String> {
    settings.save_zero(id, target_id, zero_x_mm, zero_y_mm)
}

pub fn capture_aim(
    id: &str,
    target_id: &str,
    settings: &CameraSettingsStore,
) -> Result<oosst_core::AimPosition, String> {
    let calibration = settings.aim_calibration(id, target_id).map_err(|error| {
        match settings.calibration_for(id, target_id) {
            Some(_) => error,
            None => "Lock the camera scale for this target first".to_owned(),
        }
    })?;
    let observation =
        detect_target(id, settings)?.ok_or_else(|| "No dark target circle detected".to_owned())?;
    let min_confidence = settings.tracking.app.load().gate.min_confidence;
    if observation.image_width != calibration.camera.image_width
        || observation.image_height != calibration.camera.image_height
    {
        return Err("Camera mode changed; lock the scale again".to_owned());
    }
    if observation.confidence < min_confidence {
        return Err(format!(
            "Target confidence {:.2} is below the {min_confidence:.2} tracking gate",
            observation.confidence
        ));
    }
    calibration
        .transform
        .raw_to_aim(observation.center_x_px, observation.center_y_px)
        .map_err(|error| format!("Camera calibration failed: {error:?}"))
}

fn scale_quality_warning(observation: &CameraCircleObservation) -> Option<String> {
    let diameter_px = observation.radius_px * 2.0;
    if observation.confidence < 0.5 {
        Some(format!(
            "Detection confidence {:.2} is below the 0.50 tracking gate",
            observation.confidence
        ))
    } else if !oosst_core::vision::quality::in_setup_range(diameter_px) {
        let (low, high) = oosst_core::vision::quality::SETUP_RANGE_PX;
        Some(format!(
            "Detected black disk is {diameter_px:.0} px; {low:.0}-{high:.0} px is recommended"
        ))
    } else {
        None
    }
}

fn encode_preview_jpeg(
    frame: &[u8],
    geometry: &FrameGeometry<'_>,
    quality: u8,
) -> Result<Vec<u8>, String> {
    if geometry.fourcc == "MJPG" {
        return Ok(frame.to_vec());
    }
    let luma = decode_luma(frame, geometry)?;
    encode_luma_jpeg(&luma, geometry.width, geometry.height, quality)
}

/// The driver buffers of the capture stream (`camera.buffer_count`, applied
/// at the next open).
fn buffer_count(settings: &CameraSettingsStore) -> u32 {
    settings.tracking.app.load().camera.buffer_count
}

/// `camera.reapply_on_open` (FR-CAP-007): write the stored control values
/// when the device opens.
fn reapply_on_open(settings: &CameraSettingsStore) -> bool {
    settings.tracking.app.load().camera.reapply_on_open
}

/// The JPEG quality of the preview (`preview.jpeg_quality`, apply `live`).
fn preview_quality(settings: &CameraSettingsStore) -> u8 {
    u8::try_from(settings.tracking.app.load().preview.jpeg_quality).unwrap_or(70)
}

/// A preview JPEG of a luma frame, reduced to the client width limit
/// (`preview.max_width`).
fn encode_limited_jpeg(
    luma: &[u8],
    width: u32,
    height: u32,
    quality: u8,
    limits: PreviewLimits,
) -> Result<Vec<u8>, String> {
    let factor = limits.factor(width);
    if factor == 1 {
        return encode_luma_jpeg(luma, width, height, quality);
    }
    let (small, small_w, small_h) = downscale_luma(luma, width, height, factor);
    encode_luma_jpeg(&small, small_w, small_h, quality)
}

fn encode_luma_jpeg(luma: &[u8], width: u32, height: u32, quality: u8) -> Result<Vec<u8>, String> {
    let width = u16::try_from(width).map_err(|_| "Preview width exceeds JPEG limits")?;
    let height = u16::try_from(height).map_err(|_| "Preview height exceeds JPEG limits")?;
    let mut output = Vec::new();
    jpeg_encoder::Encoder::new(&mut output, quality)
        .encode(luma, width, height, jpeg_encoder::ColorType::Luma)
        .map_err(|error| format!("Could not encode camera preview: {error}"))?;
    Ok(output)
}

pub fn controls(id: &str, settings: &CameraSettingsStore) -> Result<Vec<CameraControl>, String> {
    let path = node_path(id, settings)?;
    let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
    let saved_controls = settings.saved_controls(id);
    let specs = raw_controls(&device)?;
    let mut reapply_errors = BTreeMap::new();
    let order = if reapply_on_open(settings) {
        super::controls::reapply_order(&specs, &saved_controls)
    } else {
        Vec::new()
    };
    for (control_id, saved_value) in order {
        // Each write can change the flags of other controls (an auto mode
        // makes its manual value active), so read the descriptions again.
        let result = raw_controls(&device)
            .and_then(|controls| {
                controls
                    .into_iter()
                    .find(|control| control.id.to_string() == *control_id)
                    .ok_or_else(|| "Saved camera control no longer exists".to_owned())
            })
            .and_then(|control| apply_control(&device, &control, saved_value));
        if let Err(error) = result {
            reapply_errors.insert(control_id.clone(), error);
        }
    }
    let specs = raw_controls(&device)?;
    Ok(specs
        .iter()
        .map(|spec| {
            let current = if spec.kind.has_value() {
                device
                    .control(spec.id)
                    .map(|control| control_value_json(control.value))
                    .unwrap_or(Value::Null)
            } else {
                Value::Null
            };
            let key = spec.id.to_string();
            super::controls::describe(
                spec,
                &specs,
                current,
                saved_controls.get(&key).cloned(),
                reapply_errors.remove(&key),
            )
        })
        .collect())
}

pub fn set_control(
    id: &str,
    control_id: &str,
    value: &Value,
    settings: &CameraSettingsStore,
) -> Result<Value, String> {
    let control_id_key = control_id.to_owned();
    let control_id = control_id
        .parse::<u32>()
        .map_err(|_| "Invalid control identifier".to_owned())?;
    let path = node_path(id, settings)?;
    let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
    let description = raw_controls(&device)?
        .into_iter()
        .find(|description| description.id == control_id)
        .ok_or_else(|| "Control is not supported by this camera".to_owned())?;
    let read_back = apply_control(&device, &description, value)?;
    // A button has no value to store or re-apply.
    if description.kind.has_value() {
        settings.save_control(id, &control_id_key, read_back.clone())?;
    }
    Ok(read_back)
}

/// Writes one control and reads it back (FR-CAP-006).
fn apply_control(
    device: &Device,
    description: &ControlSpec,
    value: &Value,
) -> Result<Value, String> {
    let requested_value = match super::controls::validate(description, value)? {
        ControlInput::Integer(number) => ControlValue::Integer(number),
        ControlInput::Boolean(state) => ControlValue::Boolean(state),
        ControlInput::Press => ControlValue::None,
    };
    device
        .set_control(Control {
            id: description.id,
            value: requested_value,
        })
        .map_err(|error| error.to_string())?;
    if !description.kind.has_value() {
        return Ok(Value::Null);
    }
    device
        .control(description.id)
        .map(|control| control_value_json(control.value))
        .map_err(|error| error.to_string())
}

fn raw_controls(device: &Device) -> Result<Vec<ControlSpec>, String> {
    // The ioctl fills this ABI struct; its result is checked before reading its fields.
    let mut query: v4l_sys::v4l2_query_ext_ctrl = unsafe { std::mem::zeroed() };
    let mut controls = Vec::new();
    loop {
        query.id |= NEXT_CTRL | NEXT_COMPOUND;
        let result = unsafe {
            v4l2::ioctl(
                device.handle().fd(),
                v4l2::vidioc::VIDIOC_QUERY_EXT_CTRL,
                &mut query as *mut _ as *mut std::ffi::c_void,
            )
        };
        match result {
            Ok(()) => {
                let name = query
                    .name
                    .iter()
                    .take_while(|byte| **byte != 0)
                    .map(|byte| *byte as u8)
                    .collect::<Vec<_>>();
                let menu = if query.type_ == 3 || query.type_ == 9 {
                    Some(menu_items(
                        device,
                        query.id,
                        query.minimum,
                        query.maximum,
                        query.type_,
                    ))
                } else {
                    None
                };
                controls.push(ControlSpec {
                    id: query.id,
                    kind: ControlKind::from_v4l2(query.type_),
                    name: String::from_utf8_lossy(&name).into_owned(),
                    minimum: query.minimum,
                    maximum: query.maximum,
                    step: query.step,
                    default: query.default_value,
                    flags: query.flags,
                    menu,
                });
            }
            Err(error) if error.raw_os_error() == Some(libc::EINVAL) => break,
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(controls)
}

fn menu_items(
    device: &Device,
    control_id: u32,
    minimum: i64,
    maximum: i64,
    kind: u32,
) -> Vec<String> {
    (minimum..=maximum)
        .filter_map(|index| {
            let mut item: v4l_sys::v4l2_querymenu = unsafe { std::mem::zeroed() };
            item.id = control_id;
            item.index = u32::try_from(index).ok()?;
            // The ioctl fills this ABI struct; its result is checked before reading its fields.
            let result = unsafe {
                v4l2::ioctl(
                    device.handle().fd(),
                    v4l2::vidioc::VIDIOC_QUERYMENU,
                    &mut item as *mut _ as *mut std::ffi::c_void,
                )
            };
            if result.is_err() {
                return None;
            }
            if kind == 9 {
                // Integer-menu controls return the menu value in this union field.
                let value = unsafe { item.__bindgen_anon_1.value };
                Some(format!("{index}: {value}"))
            } else {
                // Menu controls return the label in this union field.
                let name = unsafe { item.__bindgen_anon_1.name };
                let label = name
                    .iter()
                    .take_while(|byte| **byte != 0)
                    .copied()
                    .collect::<Vec<_>>();
                Some(format!("{index}: {}", String::from_utf8_lossy(&label)))
            }
        })
        .collect()
}

fn control_value_json(value: ControlValue) -> Value {
    match value {
        ControlValue::Boolean(value) => json!(value),
        ControlValue::Integer(value) => json!(value),
        ControlValue::String(value) => json!(value),
        ControlValue::None => Value::Null,
        ControlValue::CompoundU8(value) => json!(value),
        ControlValue::CompoundU16(value) => json!(value),
        ControlValue::CompoundU32(value) => json!(value),
        ControlValue::CompoundPtr(value) => json!(value),
    }
}

#[cfg(test)]
mod tests {
    use super::{scale_quality_warning, CameraCircleObservation};
    use oosst_core::vision::flags;
    use std::sync::atomic::Ordering;

    #[test]
    fn nfr_acc_003_scale_lock_warns_outside_the_setup_range() {
        let observation = |radius_px: f64, confidence: f64| CameraCircleObservation {
            image_width: 640,
            image_height: 480,
            center_x_px: 320.0,
            center_y_px: 240.0,
            radius_px,
            confidence,
        };
        assert_eq!(scale_quality_warning(&observation(50.0, 0.9)), None);
        assert_eq!(
            scale_quality_warning(&observation(20.0, 0.9)).as_deref(),
            Some("Detected black disk is 40 px; 60-250 px is recommended")
        );
        assert_eq!(
            scale_quality_warning(&observation(130.0, 0.9)).as_deref(),
            Some("Detected black disk is 260 px; 60-250 px is recommended")
        );
        assert!(scale_quality_warning(&observation(50.0, 0.4))
            .is_some_and(|warning| warning.contains("confidence 0.40")));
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
        let restored: super::super::CameraSettings =
            serde_json::from_slice(&before).expect("reload");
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
            counters.history[seq as usize % counters.history.len()].store(Some(
                std::sync::Arc::new(super::super::TimedDetection {
                    at: start + std::time::Duration::from_micros(seq * 4_000),
                    sample,
                    interpolated_join: seq.is_multiple_of(5) && seq > 0,
                    width: 96,
                    height: 96,
                }),
            ));
        };
        let (mut last, mut forwarded) = (None, Vec::new());
        for seq in 0..250 {
            write(seq);
            if seq % 5 == 4 {
                let aims = store.live_aims_since(id, target, last);
                last = aims.latest_seq;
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
        let aims = store.live_aims_since(id, target, last);
        assert_eq!(aims.samples.len(), 512);
        assert_eq!(counters.forward_overruns.load(Ordering::Relaxed), 600 - 512);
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
                super::CameraCalibration {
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
            counters.history[index].store(Some(std::sync::Arc::new(
                super::super::TimedDetection {
                    at: started + std::time::Duration::from_millis(index as u64 * 10),
                    sample: super::super::valid_test_sample(
                        index as u64,
                        47.5 + index as f64 - 30.0,
                        47.5,
                        20.0,
                    ),
                    interpolated_join: false,
                    width: 96,
                    height: 96,
                },
            )));
        }
        let at = |ms: u64| started + std::time::Duration::from_millis(ms);
        let trigger = |ms: u64| settings.aim_at("not-a-connected-camera", "test", at(ms));
        let aim = trigger(305).expect("interpolated");
        assert!((aim.aim.x_mm + 0.5).abs() < 0.001);
        assert!(!aim.pos_approx);
        // FR-SHOT-008: the bracketing frames 30 and 31, halfway.
        let interp = aim.interp.expect("interpolation record");
        assert_eq!((interp.seq_a, interp.seq_b, interp.weight), (30, 31, 0.5));
        let rejected = |index: usize| {
            let mut sample = super::super::valid_test_sample(index as u64, 0.0, 0.0, 20.0);
            sample.flags = 0;
            counters.history[index].store(Some(std::sync::Arc::new(
                super::super::TimedDetection {
                    at: at(index as u64 * 10),
                    sample,
                    interpolated_join: false,
                    width: 96,
                    height: 96,
                },
            )));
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
            for index in 0..41 {
                if index <= last {
                    counters.history[index].store(Some(std::sync::Arc::new(
                        super::super::TimedDetection {
                            at: at(index as u64 * 10),
                            sample: super::super::valid_test_sample(index as u64, 47.5, 47.5, 20.0),
                            interpolated_join: false,
                            width: 96,
                            height: 96,
                        },
                    )));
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
    fn settings_with_frame(arrived_at: std::time::Instant) -> super::CameraSettingsStore {
        let settings = super::CameraSettingsStore {
            tracking: super::super::TrackingInputs::default(),
            link: crate::device_link::DeviceLink::default(),
            capture_start: std::sync::Mutex::new(()),
            path: std::path::PathBuf::new(),
            persist: true,
            simulator: None,
            settings: std::sync::RwLock::new(super::super::CameraSettings::default()),
            equipment: std::sync::RwLock::new(None),
            load_error: None,
            performance: std::sync::RwLock::new(std::collections::BTreeMap::new()),
            versions: arc_swap::ArcSwap::default(),
            recorder: arc_swap::ArcSwapOption::empty(),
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
            .store(Some(std::sync::Arc::new(super::LatestLumaFrame {
                luma,
                width: 96,
                height: 96,
                arrived_at,
            })));
        settings
    }

    #[test]
    fn fr_det_001_find_target_reuses_live_luma_without_opening_device() {
        let settings = settings_with_frame(std::time::Instant::now());
        let circle = super::detect_target("not-a-connected-camera", &settings)
            .expect("cached detection without device access")
            .expect("disk");
        assert!((circle.center_x_px - 48.0).abs() < 0.1);
        assert!((circle.radius_px - 20.0).abs() < 1.0);
        // With D1 alone and a fixed threshold below the disk level the
        // probe finds nothing: it uses the configured detector settings.
        // (The default cascade would fall back to D3, which needs no
        // threshold.)
        let fixed = oosst_core::settings::Settings::default()
            .apply_patch(
                &serde_json::json!({"detector": {"fusion": "single", "primary": "D1"}, "d1": {"threshold_mode": "fixed", "threshold": 20}}),
            )
            .expect("valid settings");
        settings.tracking.app.store(std::sync::Arc::new(fixed));
        assert!(super::detect_target("not-a-connected-camera", &settings)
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
        let detector = super::build_detector(&app);
        for _ in 0..4 {
            let out = detector.run(
                &frame,
                &frame.full_roi(),
                &oosst_core::vision::Hints::default(),
            );
            assert!(out.fused.is_some());
        }
        let json = super::DetectionSnapshot::of(&detector).to_json();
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
        assert_eq!(methods["D4"]["available"], false);
        // Only a change of the detection settings restarts the counters.
        let trace_only = app
            .apply_patch(&serde_json::json!({"trace": {"gap_break_ms": 80}}))
            .expect("valid settings");
        assert!(super::same_detection(&app, &trace_only));
        assert!(!super::same_detection(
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
            let detector = super::build_detector(&app);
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
        let settings = settings_with_frame(std::time::Instant::now());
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
        settings.tracking.app.store(d3_only(serde_json::json!({})));
        assert!(super::detect_target("not-a-connected-camera", &settings)
            .expect("probe")
            .is_some());
        // The disk is 196 levels darker than its surround: a minimum
        // contrast of 255 rejects it.
        settings
            .tracking
            .app
            .store(d3_only(serde_json::json!({"d3": {"min_contrast": 255}})));
        assert!(super::detect_target("not-a-connected-camera", &settings)
            .expect("probe")
            .is_none());
    }

    #[test]
    fn fr_det_001_find_target_rejects_stale_live_frames_without_reopening() {
        let settings =
            settings_with_frame(std::time::Instant::now() - std::time::Duration::from_secs(1));
        let error = super::detect_target("not-a-connected-camera", &settings)
            .err()
            .expect("stale frame rejected");
        assert!(error.contains("falling behind"));
    }

    use super::{advance_preview_deadline, decode_luma, encode_luma_jpeg, push_latest};
    use super::{encode_limited_jpeg, session_instant, session_us, FrameGeometry, PreviewLimits};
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
        assert_eq!(super::preview_quality(&store), 70, "schema default");
        let mut settings = oosst_core::settings::Settings::default();
        settings.preview.jpeg_quality = 40;
        store.tracking.app.store(std::sync::Arc::new(settings));
        assert_eq!(super::preview_quality(&store), 40);
        // `camera.buffer_count` sets the V4L2 buffers of the next open.
        assert_eq!(super::buffer_count(&store), 4, "schema default");
        let mut settings = oosst_core::settings::Settings::default();
        settings.camera.buffer_count = 6;
        store.tracking.app.store(std::sync::Arc::new(settings));
        assert_eq!(super::buffer_count(&store), 6);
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
}
