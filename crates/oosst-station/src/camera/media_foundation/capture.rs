//! The capture stream of the Media Foundation adapter (FR-CAP-002 to
//! FR-CAP-004, FR-CAP-008, windows-support design 3).
//!
//! The pipeline thread (T1, docs/14 §3) opens the source, waits in
//! `next_frame` for the next sample of the asynchronous reader with the
//! loss timeout of docs/21 Q-CAP-3, and drops the source. One helper
//! thread per source reads the exposure every second: a control read is a
//! USB transfer, so T1 does not do it (A4).

use super::com::{error_text, qpc_now_us, CapturePriority, Session};
use super::devices::Device;
use super::ks::{read_exposure_us, KsDevice};
use super::reader::{capture_reader, event_error, native_types, select, Delivery, VIDEO_STREAM};
use crate::camera::adapter::{lost_timeout, FIRST_FRAME_TIMEOUT};
use crate::camera::mf_model::mf_stamp;
use crate::camera::mf_stream::{FrameIntervals, FrameTimes, NativeType};
use crate::camera::pipeline::session_us;
use crate::camera::{CameraModeSetting, FrameSource, RawFrame, SourceFormat};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Media::DirectShow::IAMCameraControl;
use windows::Win32::Media::MediaFoundation::{
    IMFSample, IMFSourceReader, MFSampleExtension_DeviceTimestamp,
    MFSampleExtension_FrameCorruption, MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED,
    MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR,
    MF_SOURCE_READERF_NATIVEMEDIATYPECHANGED, MF_SOURCE_READERF_STREAMTICK,
};

/// The exposure value when the exposure is not known.
const EXPOSURE_UNKNOWN: u32 = u32::MAX;
/// The interval between two exposure read-backs, as on Linux.
const EXPOSURE_READ_INTERVAL: Duration = Duration::from_secs(1);

/// The camera control interface for the exposure thread.
struct SendCamera(IAMCameraControl);

// SAFETY: the KS control interfaces of a Media Foundation capture source
// are free-threaded objects of the multithreaded apartment. The exposure
// thread enters that apartment before it uses the interface.
unsafe impl Send for SendCamera {}

/// Reads the exposure on its own thread (FR-CAP-003). T1 only loads the
/// last value. The drop stops and joins the thread.
struct ExposurePoller {
    exposure_us: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl ExposurePoller {
    fn start(first: Option<u32>, camera: Option<IAMCameraControl>) -> Self {
        let exposure_us = Arc::new(AtomicU32::new(first.unwrap_or(EXPOSURE_UNKNOWN)));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = camera.and_then(|camera| {
            let (value, stop) = (Arc::clone(&exposure_us), Arc::clone(&stop));
            let camera = SendCamera(camera);
            std::thread::Builder::new()
                .name("camera-exposure".to_owned())
                .spawn(move || {
                    let apartment = super::com::Apartment::enter();
                    if let Err(error) = &apartment {
                        tracing::warn!(%error, "The camera exposure thread has no COM apartment");
                    }
                    // Declared after the apartment, so the interface is
                    // released first.
                    let camera = camera;
                    while !stop.load(Ordering::Acquire) {
                        std::thread::park_timeout(EXPOSURE_READ_INTERVAL);
                        if stop.load(Ordering::Acquire) {
                            break;
                        }
                        let read = read_exposure_us(&camera.0).unwrap_or(EXPOSURE_UNKNOWN);
                        value.store(read, Ordering::Relaxed);
                    }
                })
                .map_err(|error| tracing::warn!(%error, "Could not start the exposure poller"))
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
        let value = self.exposure_us.load(Ordering::Relaxed);
        (value != EXPOSURE_UNKNOWN).then_some(value)
    }
}

impl Drop for ExposurePoller {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            if thread.join().is_err() {
                tracing::warn!("The exposure poller stopped with a panic");
            }
        }
    }
}

/// The capture stream of one device.
pub struct MfSource {
    // The field order is the drop order: the exposure thread stops, the
    // reader, the queued samples and the source are released, the thread
    // gets its priority back, then Media Foundation and COM stop.
    exposure: ExposurePoller,
    reader: IMFSourceReader,
    deliveries: Receiver<Delivery>,
    _device: Device,
    _priority: Option<CapturePriority>,
    _session: Session,
    /// The deliveries that the full channel refused (A10).
    undelivered: Arc<AtomicU64>,
    base: Instant,
    format: SourceFormat,
    /// True while the reader has a sample request.
    pending: bool,
    /// False until the first frame arrives (it has [`FIRST_FRAME_TIMEOUT`]).
    streaming: bool,
    /// The sequence number of the last frame.
    sequence: u32,
    /// The times of the last frame.
    last_times: Option<FrameTimes>,
    /// The recent frame intervals of the time-gap rule (FR-CAP-003).
    intervals: FrameIntervals,
}

// SAFETY: the reader, the source and the samples are free-threaded Media
// Foundation objects of the multithreaded apartment. The pipeline opens,
// reads and drops the source on one thread (`platform::stream_pipeline`),
// so the COM apartment and the thread priority are released on the thread
// that set them; the guards check the thread.
unsafe impl Send for MfSource {}

/// Opens the device in a mode and starts the exposure thread. The stream
/// starts at the first `next_frame`. Implements FR-CAP-002, FR-CAP-003
/// (windows-support design 3). Also gives the native types of the camera.
///
/// The parameters drop in the reverse order on an error: the control
/// interfaces and the device are released before COM stops.
pub fn open(
    session: Session,
    device: Device,
    ks: KsDevice,
    mode: &CameraModeSetting,
) -> Result<(MfSource, Vec<NativeType>), String> {
    let (reader, deliveries, undelivered) = capture_reader(&device)?;
    let types = native_types(&reader)?;
    let format = select(&reader, &types, mode)?;
    let exposure = ExposurePoller::start(ks.exposure_us(), ks.camera_control());
    let source = MfSource {
        exposure,
        reader,
        deliveries,
        _device: device,
        _priority: CapturePriority::raise(),
        _session: session,
        undelivered,
        base: Instant::now(),
        format,
        pending: false,
        streaming: false,
        sequence: 0,
        last_times: None,
        intervals: FrameIntervals::default(),
    };
    let natives = types.into_iter().map(|(native, _)| native).collect();
    Ok((source, natives))
}

/// The bytes of a sample in one contiguous buffer.
fn sample_bytes(sample: &IMFSample) -> Result<Vec<u8>, String> {
    let fail = |error: windows::core::Error| error_text("Could not read the camera frame", &error);
    // SAFETY: plain call; a sample with one buffer gives that buffer.
    let buffer = unsafe { sample.ConvertToContiguousBuffer() }.map_err(fail)?;
    let mut data: *mut u8 = std::ptr::null_mut();
    let mut length = 0_u32;
    // SAFETY: the out pointers point to local values.
    unsafe { buffer.Lock(&mut data, None, Some(&mut length)) }.map_err(fail)?;
    let bytes = if data.is_null() {
        Vec::new()
    } else {
        // SAFETY: `Lock` gives `length` valid bytes at `data` until
        // `Unlock`; the copy ends before `Unlock`.
        unsafe { std::slice::from_raw_parts(data, length as usize) }.to_vec()
    };
    // SAFETY: the buffer is locked once above.
    unsafe { buffer.Unlock() }.map_err(fail)?;
    Ok(bytes)
}

impl MfSource {
    /// Puts one sample request into the reader, if it has none. The call
    /// returns at once; the callback delivers the result.
    fn request(&mut self) -> Result<(), String> {
        if !self.pending {
            // SAFETY: an asynchronous request without out pointers.
            unsafe {
                self.reader
                    .ReadSample(VIDEO_STREAM, 0, None, None, None, None)
            }
            .map_err(|error| error_text("Camera capture stopped", &error))?;
            self.pending = true;
        }
        Ok(())
    }

    /// A function that pauses the media source, so no frame comes. A test
    /// calls it on another thread to check the loss rule.
    #[cfg(test)]
    pub fn stall_handle(&self) -> impl FnOnce() + Send + 'static {
        struct SendSource(windows::Win32::Media::MediaFoundation::IMFMediaSource);
        // SAFETY: a free-threaded Media Foundation object (see `MfSource`).
        unsafe impl Send for SendSource {}
        let source = SendSource(self._device.source.clone());
        move || {
            let _apartment = super::com::Apartment::enter();
            // Moved after the apartment, so it is released first.
            let source = source;
            // SAFETY: a valid source; `Pause` is free-threaded.
            if let Err(error) = unsafe { source.0.Pause() } {
                eprintln!("pause: {error}");
            }
        }
    }
}

impl Drop for MfSource {
    fn drop(&mut self) {
        let undelivered = self.undelivered.load(Ordering::Relaxed);
        if undelivered > 0 {
            tracing::warn!(
                undelivered,
                "The camera callback found the frame channel full"
            );
        }
    }
}

impl FrameSource for MfSource {
    fn format(&self) -> &SourceFormat {
        &self.format
    }

    fn next_frame(&mut self) -> Result<RawFrame, String> {
        let timeout = if self.streaming {
            lost_timeout(self.format.period_us)
        } else {
            FIRST_FRAME_TIMEOUT
        };
        let deadline = Instant::now() + timeout;
        let mut stream_ticks = 0_u32;
        loop {
            self.request()?;
            let wait = deadline.saturating_duration_since(Instant::now());
            let (status, flags, sample, arrived_at) = match self.deliveries.recv_timeout(wait) {
                Ok(Delivery::Sample {
                    status,
                    flags,
                    sample,
                    arrived_at,
                }) => (status, flags, sample, arrived_at),
                Ok(Delivery::Event { status, kind }) => return Err(event_error(status, kind)),
                Err(RecvTimeoutError::Timeout) => {
                    return Err(format!(
                        "Camera lost: no frame for {} ms",
                        timeout.as_millis()
                    ))
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("Camera capture stopped: the source reader stopped".to_owned())
                }
            };
            self.pending = false;
            status
                .ok()
                .map_err(|error| error_text("Camera capture stopped", &error))?;
            if flags & (MF_SOURCE_READERF_ERROR.0 as u32) != 0 {
                return Err("Camera capture stopped: the camera reported a stream error".to_owned());
            }
            if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                return Err("Camera capture stopped: the stream ended".to_owned());
            }
            let changed = (MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0
                | MF_SOURCE_READERF_NATIVEMEDIATYPECHANGED.0) as u32;
            if flags & changed != 0 {
                return Err("Camera capture stopped: the camera changed its format".to_owned());
            }
            if flags & (MF_SOURCE_READERF_STREAMTICK.0 as u32) != 0 {
                stream_ticks = stream_ticks.saturating_add(1);
            }
            let Some(sample) = sample else {
                continue;
            };
            // The reader gets the next request while this thread copies
            // the frame.
            self.request()?;
            let bytes = sample_bytes(&sample)?;
            // SAFETY: plain attribute and time reads of a valid sample.
            let stamp = unsafe {
                mf_stamp(
                    sample.GetUINT64(&MFSampleExtension_DeviceTimestamp).ok(),
                    sample.GetSampleTime().ok(),
                )
            };
            // The camera driver sets the attribute on a frame with lost data
            // (FR-CAP-004).
            // SAFETY: plain attribute read of a valid sample.
            let damaged = unsafe { sample.GetUINT32(&MFSampleExtension_FrameCorruption) }
                .is_ok_and(|value| value != 0);
            let times = FrameTimes {
                stamp_us: stamp.map(|stamp| stamp.t_us),
                arrival_us: session_us(self.base, arrived_at),
            };
            if self.streaming {
                let gap = self.last_times.map(|last| times.gap_since(last));
                let dropped = self
                    .intervals
                    .observe(stream_ticks, gap, self.format.period_us);
                self.sequence = self.sequence.wrapping_add(1).wrapping_add(dropped);
            }
            self.last_times = Some(times);
            self.streaming = true;
            return Ok(RawFrame {
                bytes,
                sequence: self.sequence,
                stamp,
                exposure_us: self.exposure.exposure_us(),
                arrived_at,
                damaged,
            });
        }
    }

    fn driver_origin_us(&self, origin: Instant) -> Option<i64> {
        let now = Instant::now();
        Some(qpc_now_us()? - session_us(origin, now))
    }
}
