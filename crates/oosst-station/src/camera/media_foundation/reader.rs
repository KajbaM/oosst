//! The source reader of the Media Foundation adapter: the native media
//! types, the mode selection and the asynchronous callback of the capture
//! stream (FR-CAP-002, FR-CAP-004, windows-support design 3).
//!
//! The capture stream uses the asynchronous mode. A synchronous
//! `ReadSample` has no timeout, and in the Windows 10 VM neither
//! `IMFMediaSource::Shutdown` nor `IMFSourceReader::Flush` on another
//! thread ended a blocked `ReadSample` (2026-12-04). The loss rule of
//! docs/21 Q-CAP-3 needs a wait with a timeout, so the callback hands each
//! sample to the pipeline thread through a bounded channel.

use super::com::error_text;
use super::devices::Device;
use crate::camera::mf_stream::{find_native, frame_stride, NativeType};
use crate::camera::platform::nominal_period_us;
use crate::camera::{CameraModeSetting, SourceFormat};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::Arc;
use std::time::Instant;
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFMediaEvent, IMFMediaType, IMFSample, IMFSourceReader,
    IMFSourceReaderCallback, IMFSourceReaderCallback_Impl, MEVideoCaptureDeviceRemoved,
    MFCreateAttributes, MFCreateSourceReaderFromMediaSource, MF_E_NO_MORE_TYPES,
    MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_SUBTYPE,
    MF_READWRITE_DISABLE_CONVERTERS, MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_ASYNC_CALLBACK,
    MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
};
use windows_core::{implement, Ref, HRESULT};

/// The first video stream of the source reader.
pub const VIDEO_STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

/// The deliveries that the channel holds. The pipeline thread keeps one
/// sample request in the reader, so the channel is never full; a full
/// channel is counted (A10).
const CHANNEL_CAPACITY: usize = 4;

/// One result of the asynchronous source reader.
pub enum Delivery {
    /// `OnReadSample`: the status, the stream flags, the sample (none for a
    /// stream tick) and the instant of the callback.
    Sample {
        status: HRESULT,
        flags: u32,
        sample: Option<IMFSample>,
        arrived_at: Instant,
    },
    /// `OnEvent` with an error status or a device removal.
    Event { status: HRESULT, kind: u32 },
}

// SAFETY: a Media Foundation sample is a free-threaded object of the
// multithreaded apartment; the receiving thread is in that apartment.
unsafe impl Send for Delivery {}

/// The source reader callback. It runs on a Media Foundation work queue
/// thread and only sends to the bounded channel; it never waits (A4).
#[implement(IMFSourceReaderCallback)]
struct Callback {
    sender: SyncSender<Delivery>,
    undelivered: Arc<AtomicU64>,
}

impl Callback {
    fn deliver(&self, delivery: Delivery) {
        if let Err(TrySendError::Full(_)) = self.sender.try_send(delivery) {
            self.undelivered.fetch_add(1, Ordering::Relaxed);
        }
    }
}

impl IMFSourceReaderCallback_Impl for Callback_Impl {
    fn OnReadSample(
        &self,
        status: HRESULT,
        _stream: u32,
        flags: u32,
        _timestamp: i64,
        sample: Ref<IMFSample>,
    ) -> windows_core::Result<()> {
        let arrived_at = Instant::now();
        self.deliver(Delivery::Sample {
            status,
            flags,
            sample: sample.cloned(),
            arrived_at,
        });
        Ok(())
    }

    fn OnFlush(&self, _stream: u32) -> windows_core::Result<()> {
        Ok(())
    }

    fn OnEvent(&self, _stream: u32, event: Ref<IMFMediaEvent>) -> windows_core::Result<()> {
        if let Some(event) = event.as_ref() {
            // SAFETY: plain reads of a valid event.
            let (kind, status) = unsafe { (event.GetType(), event.GetStatus()) };
            let kind = kind.unwrap_or(0);
            let status = status.unwrap_or(HRESULT(0));
            if status.is_err() || kind == MEVideoCaptureDeviceRemoved.0 as u32 {
                self.deliver(Delivery::Event { status, kind });
            }
        }
        Ok(())
    }
}

/// The error text of an event delivery (FR-CAP-008).
pub fn event_error(status: HRESULT, kind: u32) -> String {
    if kind == MEVideoCaptureDeviceRemoved.0 as u32 {
        return "Camera disconnected: the device is gone".to_owned();
    }
    error_text(
        "Camera capture stopped",
        &windows_core::Error::from_hresult(status),
    )
}

/// The source reader of an open device: native media types only, no
/// conversion and no video processing (windows-support design 3). With a
/// callback, the reader is asynchronous.
fn create(
    device: &Device,
    callback: Option<&IMFSourceReaderCallback>,
) -> Result<IMFSourceReader, String> {
    let fail = |error: windows::core::Error| error_text("Could not open the camera stream", &error);
    let mut attributes: Option<IMFAttributes> = None;
    // SAFETY: the out pointer points to a local value.
    unsafe { MFCreateAttributes(&mut attributes, 3) }.map_err(fail)?;
    let attributes = attributes.ok_or_else(|| "Could not open the camera stream".to_owned())?;
    // SAFETY: plain attribute writes with constant keys.
    unsafe { attributes.SetUINT32(&MF_READWRITE_DISABLE_CONVERTERS, 1) }.map_err(fail)?;
    // SAFETY: as above.
    unsafe { attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 0) }.map_err(fail)?;
    if let Some(callback) = callback {
        // SAFETY: the attribute holds a reference to the valid callback.
        unsafe { attributes.SetUnknown(&MF_SOURCE_READER_ASYNC_CALLBACK, callback) }
            .map_err(fail)?;
    }
    // SAFETY: the source and the attributes are valid objects.
    let reader = unsafe { MFCreateSourceReaderFromMediaSource(&device.source, &attributes) }
        .map_err(fail)?;
    // SAFETY: plain calls with stream indexes of the reader.
    unsafe { reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false) }
        .map_err(fail)?;
    // SAFETY: as above.
    unsafe { reader.SetStreamSelection(VIDEO_STREAM, true) }.map_err(fail)?;
    Ok(reader)
}

/// A synchronous reader for the modes and the mode check.
pub fn reader(device: &Device) -> Result<IMFSourceReader, String> {
    create(device, None)
}

/// The asynchronous reader of the capture stream, the receiver of its
/// deliveries and the counter of the deliveries that the full channel
/// refused.
pub fn capture_reader(
    device: &Device,
) -> Result<(IMFSourceReader, Receiver<Delivery>, Arc<AtomicU64>), String> {
    let (sender, receiver) = sync_channel(CHANNEL_CAPACITY);
    let undelivered = Arc::new(AtomicU64::new(0));
    let callback: IMFSourceReaderCallback = Callback {
        sender,
        undelivered: Arc::clone(&undelivered),
    }
    .into();
    let reader = create(device, Some(&callback))?;
    Ok((reader, receiver, undelivered))
}

/// The native media types of the first video stream. A type without a
/// subtype, size or rate is skipped; the debug log counts them (A10).
pub fn native_types(reader: &IMFSourceReader) -> Result<Vec<(NativeType, IMFMediaType)>, String> {
    let mut types = Vec::new();
    let mut skipped = 0_u32;
    for index in 0.. {
        // SAFETY: plain call; the result is a new reference.
        let media_type = match unsafe { reader.GetNativeMediaType(VIDEO_STREAM, index) } {
            Ok(media_type) => media_type,
            Err(error) if error.code() == MF_E_NO_MORE_TYPES => break,
            Err(error) => return Err(error_text("Could not read the camera modes", &error)),
        };
        // SAFETY: plain attribute reads with constant keys.
        let native = unsafe {
            match (
                media_type.GetGUID(&MF_MT_SUBTYPE),
                media_type.GetUINT64(&MF_MT_FRAME_SIZE),
                media_type.GetUINT64(&MF_MT_FRAME_RATE),
            ) {
                (Ok(subtype), Ok(size), Ok(rate)) => {
                    NativeType::from_attributes(subtype.to_u128(), size, rate)
                }
                _ => None,
            }
        };
        match native {
            Some(native) => types.push((native, media_type)),
            None => skipped += 1,
        }
    }
    if skipped > 0 {
        tracing::debug!(
            skipped,
            "Camera media types without a subtype, frame size or frame rate"
        );
    }
    Ok(types)
}

/// The native type of a mode, or the error text of the V4L2 adapter.
fn negotiate(
    types: &[(NativeType, IMFMediaType)],
    mode: &CameraModeSetting,
) -> Result<usize, String> {
    let natives: Vec<NativeType> = types.iter().map(|(native, _)| native.clone()).collect();
    find_native(&natives, mode).ok_or_else(|| {
        let size = natives.iter().any(|native| {
            native.fourcc() == Some(mode.fourcc.as_str())
                && (native.width, native.height) == (mode.width, mode.height)
        });
        if size {
            "Frame rate is not supported for this pixel format and resolution".to_owned()
        } else {
            "Resolution is not supported for this pixel format".to_owned()
        }
    })
}

/// Sets the native type of a mode on the reader and gives the format.
pub fn select(
    reader: &IMFSourceReader,
    types: &[(NativeType, IMFMediaType)],
    mode: &CameraModeSetting,
) -> Result<SourceFormat, String> {
    let index = negotiate(types, mode)?;
    // SAFETY: the media type is one of the native types of this stream.
    unsafe { reader.SetCurrentMediaType(VIDEO_STREAM, None, &types[index].1) }
        .map_err(|error| error_text("Could not select the camera mode", &error))?;
    // SAFETY: plain calls; a missing stride attribute is an error result.
    let default_stride = unsafe {
        reader
            .GetCurrentMediaType(VIDEO_STREAM)
            .and_then(|current| current.GetUINT32(&MF_MT_DEFAULT_STRIDE))
    }
    .ok();
    Ok(SourceFormat {
        width: mode.width,
        height: mode.height,
        stride: frame_stride(&mode.fourcc, mode.width, default_stride),
        fourcc: mode.fourcc.clone(),
        period_us: nominal_period_us(mode),
    })
}
