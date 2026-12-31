//! The Linux camera adapter (V4L2, docs/14 §8.1): device enumeration,
//! modes, controls, the single-frame preview and the capture stream. The
//! camera pipeline in `platform.rs` uses this adapter.

use super::adapter::{
    buffer_count, lost_timeout, nominal_period_us, reapply_on_open, start_mode, FIRST_FRAME_TIMEOUT,
};
use super::controls::{ControlInput, ControlKind, ControlSpec};
use super::frame_time::v4l2_stamp;
use super::jpeg::{encode_preview_jpeg, preview_quality};
use super::luma::FrameGeometry;
use super::pipeline::session_us;
use super::v4l2_mode::{apply_mode, same_interval};
use super::{
    CameraControl, CameraDevice, CameraModeSetting, CameraSettingsStore, FrameSource, RawFrame,
    SourceFormat,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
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
    FourCC, Fraction,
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
        .ok_or_else(|| format!("Camera {id} is not connected"))
}

/// The system makes the node of a new camera first and sets its access
/// rights a moment later.
const NEW_NODE: Duration = Duration::from_secs(5);

/// True when the node is so new that the system can still change its rights.
fn is_new_node(path: &Path) -> bool {
    std::fs::metadata(path)
        .and_then(|node| node.created().or_else(|_| node.modified()))
        .is_ok_and(|made| made.elapsed().is_ok_and(|age| age < NEW_NODE))
}

fn open_error(path: &Path, error: std::io::Error) -> String {
    let denied = error.kind() == std::io::ErrorKind::PermissionDenied;
    if denied && is_new_node(path) {
        format!(
            "Cannot open {} yet: the system sets the access rights of the new camera.",
            path.display()
        )
    } else if denied {
        format!(
            "Cannot open {}: permission denied. Add this user to the video group, then sign out and back in.",
            path.display()
        )
    } else {
        format!("Cannot open {}: {error}", path.display())
    }
}

/// False for a node that never gives pictures, for example the metadata
/// node that the UVC driver makes beside each camera. It is not a camera, so
/// the camera list leaves it out (FR-CAP-001). `capabilities` are the ones
/// of the node, not of the complete device.
fn gives_pictures(capabilities: v4l::capability::Flags) -> bool {
    use v4l::capability::Flags;
    capabilities.intersects(Flags::VIDEO_CAPTURE | Flags::VIDEO_CAPTURE_MPLANE)
}

pub fn enumerate(settings: &CameraSettingsStore) -> Result<Vec<CameraDevice>, String> {
    Ok(super::nodes::list(&settings.identities())
        .into_iter()
        .filter_map(|node| {
            let path = node.path;
            let id = node.id;
            let name = if node.identity.name.is_empty() {
                id.clone()
            } else {
                oosst_core::devices::identity::camera_display_name(&node.identity.name).to_owned()
            };
            let identity = Some(node.identity);
            let usb_speed_mbps = node.speed_mbps;
            Some(match Device::with_path(&path) {
                Ok(device) => match device.query_caps() {
                    Ok(caps) if !gives_pictures(caps.capabilities) => return None,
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
            })
        })
        .collect())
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

/// Checks a mode, sets it on the device and stores it (FR-CAP-002).
pub fn set_mode(
    id: &str,
    requested: &CameraModeSetting,
    settings: &CameraSettingsStore,
) -> Result<CameraModeSetting, String> {
    let actual = check_mode(id, requested, settings)?;
    settings.save_mode(id, actual.clone())?;
    Ok(actual)
}

/// Checks a mode and sets it on the device. Gives the mode that the driver
/// applied.
fn check_mode(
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
    let supported_sizes =
        device
            .enum_framesizes(fourcc)
            .map_err(|error| match error.raw_os_error() {
                // The driver answers `EINVAL` for a format that it does not have.
                Some(libc::EINVAL) => {
                    format!(
                        "The camera does not have the pixel format {}",
                        requested.fourcc
                    )
                }
                _ => error.to_string(),
            })?;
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

    // A camera with a control that it cannot read still gives pictures: the
    // failure goes to the log, and the control list shows it (FR-CAP-007).
    match reapply(&device, id, settings) {
        Ok(errors) => {
            for (control, error) in &errors {
                tracing::warn!(camera = id, control, %error, "Could not re-apply a camera control");
            }
            settings.set_reapply_errors(id, errors);
        }
        Err(error) => {
            tracing::warn!(camera = id, %error, "Could not read the camera controls");
        }
    }
    let applied = apply_mode(
        &device,
        requested.width,
        requested.height,
        fourcc,
        Fraction::new(requested.interval_numerator, requested.interval_denominator),
    )
    .map_err(|error| error.to_string())?;
    let format = applied.format;
    if format.width != requested.width
        || format.height != requested.height
        || format.fourcc != fourcc
    {
        return Err(format!("Driver selected a different camera mode: {format}"));
    }
    let actual = CameraModeSetting {
        fourcc: format.fourcc.str().unwrap_or("????").to_owned(),
        width: format.width,
        height: format.height,
        interval_numerator: applied.interval.numerator,
        interval_denominator: applied.interval.denominator,
    };
    Ok(actual)
}

pub fn preview_frame(id: &str, settings: &CameraSettingsStore) -> Result<Vec<u8>, String> {
    let selected_mode = start_mode(id, settings)?;
    let selected_mode = check_mode(id, &selected_mode, settings)?;
    settings.note_open_mode(id, &selected_mode)?;
    let path = node_path(id, settings)?;
    let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
    let fourcc_bytes: [u8; 4] = selected_mode
        .fourcc
        .as_bytes()
        .try_into()
        .map_err(|_| "Saved pixel format is invalid".to_owned())?;
    let format = apply_mode(
        &device,
        selected_mode.width,
        selected_mode.height,
        FourCC::new(&fourcc_bytes),
        Fraction::new(
            selected_mode.interval_numerator,
            selected_mode.interval_denominator,
        ),
    )
    .map_err(|error| format!("Could not select the saved camera mode: {error}"))?
    .format;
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
        if bytes_used == 0 || metadata.flags.contains(v4l::buffer::Flags::ERROR) {
            tracing::warn!(
                camera = id,
                attempt,
                "Retrying empty or damaged camera frame"
            );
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
        let first = read_exposure_us(device);
        let control_device = Device::with_path(path)
            .map_err(|error| {
                tracing::warn!(%error, "Could not open the camera for exposure read-back");
            })
            .ok();
        let read = control_device.map(|device| move || read_exposure_us(&device));
        Self::poll(first, EXPOSURE_READ_INTERVAL, read)
    }

    /// Calls `read` on its own thread, one time in each `interval`. The
    /// value is `first` until the first call.
    fn poll(
        first: Option<u32>,
        interval: Duration,
        read: Option<impl FnMut() -> Option<u32> + Send + 'static>,
    ) -> Self {
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
        use std::sync::Arc;
        let exposure_us = Arc::new(AtomicU32::new(first.unwrap_or(EXPOSURE_UNKNOWN)));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = read.and_then(|mut read| {
            let (value, stop) = (Arc::clone(&exposure_us), Arc::clone(&stop));
            std::thread::Builder::new()
                .name("camera-exposure".to_owned())
                .spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        std::thread::park_timeout(interval);
                        if stop.load(Ordering::Relaxed) {
                            break;
                        }
                        value.store(read().unwrap_or(EXPOSURE_UNKNOWN), Ordering::Relaxed);
                    }
                })
                .map_err(|error| {
                    tracing::warn!(%error, "Could not start the exposure poller");
                })
                .ok()
        });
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
                    damaged: metadata.flags.contains(v4l::buffer::Flags::ERROR),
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

/// Opens the V4L2 node of the device in its saved mode.
pub(super) fn open_source(
    id: &str,
    settings: &CameraSettingsStore,
) -> Result<Box<dyn FrameSource>, String> {
    let selected_mode = start_mode(id, settings)?;
    let selected_mode = check_mode(id, &selected_mode, settings)?;
    settings.note_open_mode(id, &selected_mode)?;
    let node = find_node(id, settings)?;
    if let Err(error) = settings.refresh_identity(id, &node.identity) {
        tracing::warn!(camera = id, %error, "Could not store the camera identity");
    }
    let modes = modes(id, settings).unwrap_or(Value::Null);
    let bandwidth_message =
        super::bandwidth::insufficient_message(&selected_mode, &modes, node.speed_mbps);
    settings.note_mode_limits(
        id,
        super::bandwidth::OpenMode::new(&selected_mode, &modes, node.speed_mbps),
    );
    let path = node.path;
    let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
    let fourcc_bytes: [u8; 4] = selected_mode
        .fourcc
        .as_bytes()
        .try_into()
        .map_err(|_| "Saved pixel format is invalid".to_owned())?;
    let requested_interval = Fraction::new(
        selected_mode.interval_numerator,
        selected_mode.interval_denominator,
    );
    let applied = apply_mode(
        &device,
        selected_mode.width,
        selected_mode.height,
        FourCC::new(&fourcc_bytes),
        requested_interval,
    )
    .map_err(|error| format!("Could not open the saved camera mode: {error}"))?;
    let format = applied.format;
    if !same_interval(applied.interval, requested_interval) {
        tracing::warn!(
            camera = id,
            requested = %requested_interval,
            applied = %applied.interval,
            "The driver applied another frame interval than the saved camera mode"
        );
    }
    let opened_mode = CameraModeSetting {
        interval_numerator: applied.interval.numerator,
        interval_denominator: applied.interval.denominator,
        ..selected_mode.clone()
    };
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
            period_us: nominal_period_us(&opened_mode),
        },
    }))
}

/// Writes the stored control values in the defined order when
/// `camera.reapply_on_open` is true (FR-CAP-007). Gives the errors by
/// control id.
fn reapply(
    device: &Device,
    id: &str,
    settings: &CameraSettingsStore,
) -> Result<BTreeMap<String, String>, String> {
    let mut reapply_errors = BTreeMap::new();
    let saved_controls = settings.saved_controls(id);
    if saved_controls.is_empty() || !reapply_on_open(settings) {
        return Ok(reapply_errors);
    }
    let specs = raw_controls(device)?;
    let order = super::controls::reapply_order(&specs, &saved_controls);
    for (control_id, saved_value) in order {
        // Each write can change the flags of other controls (an auto mode
        // makes its manual value active), so read the descriptions again.
        let result = raw_controls(device)
            .and_then(|controls| {
                controls
                    .into_iter()
                    .find(|control| control.id.to_string() == *control_id)
                    .ok_or_else(|| "Saved camera control no longer exists".to_owned())
            })
            .and_then(|control| apply_control(device, &control, saved_value));
        if let Some(error) = super::controls::reapply_error(saved_value, result) {
            reapply_errors.insert(control_id.clone(), error);
        }
    }
    Ok(reapply_errors)
}

/// The controls of the camera (FR-CAP-005). With `write`, the stored values
/// are applied again first; without it, the read does not change the camera.
pub fn controls(
    id: &str,
    settings: &CameraSettingsStore,
    write: bool,
) -> Result<Vec<CameraControl>, String> {
    let path = node_path(id, settings)?;
    let device = Device::with_path(&path).map_err(|error| open_error(&path, error))?;
    let saved_controls = settings.saved_controls(id);
    if write {
        settings.set_reapply_errors(id, reapply(&device, id, settings)?);
    }
    let mut reapply_errors = settings.reapply_errors(id);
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
            Ok(()) if super::controls::is_control_class(query.type_) => {}
            Ok(()) => {
                let name = query
                    .name
                    .iter()
                    .take_while(|byte| **byte != 0)
                    // `c_char` is `i8` on x86-64 and `u8` on aarch64; the
                    // byte keeps its bits on both (NFR-PORT-006).
                    .map(|byte| byte.to_ne_bytes()[0])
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
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;
    use std::time::Instant;

    /// FR-CAP-001: the metadata node of a UVC camera is not a camera.
    #[test]
    fn fr_cap_001_a_metadata_node_is_not_a_camera() {
        use v4l::capability::Flags;
        let streaming = Flags::STREAMING | Flags::EXT_PIX_FORMAT;
        assert!(gives_pictures(streaming | Flags::VIDEO_CAPTURE));
        // A multi-planar camera stays in the list with its diagnostic.
        assert!(gives_pictures(streaming | Flags::VIDEO_CAPTURE_MPLANE));
        assert!(!gives_pictures(streaming | Flags::META_CAPTURE));
        assert!(!gives_pictures(streaming | Flags::VIDEO_OUTPUT));
    }

    /// FR-CAP-008: a new node without rights waits for the system, and only
    /// an old node needs the group.
    #[test]
    fn fr_cap_008_a_new_node_without_rights_does_not_name_the_group() {
        let denied = || std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let folder = std::env::temp_dir().join(format!("oosst-node-{}", uuid::Uuid::now_v7()));
        std::fs::write(&folder, "").expect("new node");
        let text = open_error(&folder, denied());
        assert!(text.contains(" yet: the system sets"), "{text}");
        std::fs::remove_file(&folder).expect("delete");
        // The computer made this node at its start.
        let text = open_error(Path::new("/dev/null"), denied());
        assert!(text.contains("Add this user to the video group"), "{text}");
    }

    /// FR-CAP-003 "Exposure read rate": the exposure is read one time in
    /// each interval, and not for each frame.
    #[test]
    fn fr_cap_003_the_exposure_is_read_once_per_interval() {
        assert_eq!(EXPOSURE_READ_INTERVAL, Duration::from_secs(1));
        let reads = Arc::new(AtomicU32::new(0));
        let counter = Arc::clone(&reads);
        let interval = Duration::from_millis(40);
        let started = Instant::now();
        let poller = ExposurePoller::poll(
            Some(2_000),
            interval,
            Some(move || match counter.fetch_add(1, Ordering::Relaxed) {
                0 => Some(3_000),
                _ => None,
            }),
        );
        // The capture thread asks for each frame; it never waits for a read.
        assert_eq!(poller.exposure_us(), Some(2_000));
        while reads.load(Ordering::Relaxed) == 0 {
            poller.exposure_us();
        }
        assert!(started.elapsed() >= interval);
        while reads.load(Ordering::Relaxed) < 3 {
            poller.exposure_us();
        }
        let elapsed = started.elapsed();
        let most = elapsed.as_millis() / interval.as_millis();
        assert!(
            u128::from(reads.load(Ordering::Relaxed)) <= most,
            "{elapsed:?}"
        );
        // A failed read gives an unknown exposure and not the old value.
        assert_eq!(poller.exposure_us(), None);
        // The stop does not wait for the end of the interval.
        let long = ExposurePoller::poll(None, Duration::from_secs(60), Some(|| None));
        let stopping = Instant::now();
        drop(long);
        assert!(stopping.elapsed() < Duration::from_secs(5));
    }
}
