//! The capture stream of the Linux camera adapter (FR-CAP-003, FR-CAP-008).

use super::exposure::ExposurePoller;
use super::modes::{check_mode, modes};
use super::{find_node, open_error};
use crate::camera::adapter::{
    buffer_count, lost_timeout, nominal_period_us, start_mode, FIRST_FRAME_TIMEOUT,
};
use crate::camera::bandwidth::{insufficient_message, OpenMode};
use crate::camera::frame_time::v4l2_stamp;
use crate::camera::pipeline::session_us;
use crate::camera::v4l2_mode::{apply_mode, same_interval};
use crate::camera::{CameraModeSetting, CameraSettingsStore, FrameSource, RawFrame, SourceFormat};
use serde_json::Value;
use std::time::Duration;
use v4l::{buffer::Type as BufferType, io::traits::CaptureStream, prelude::*, FourCC, Fraction};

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
pub(in crate::camera) fn open_source(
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
    let bandwidth_message = insufficient_message(&selected_mode, &modes, node.speed_mbps);
    settings.note_mode_limits(id, OpenMode::new(&selected_mode, &modes, node.speed_mbps));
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
