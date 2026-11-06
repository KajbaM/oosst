//! The capture boundary of the camera pipeline (FR-EXT-002, docs/18 §2,
//! FR-CAP-011).
//!
//! A frame source delivers raw driver frames: the bytes as captured, the
//! driver sequence number, the driver timestamp and the arrival instant.
//! The V4L2 adapter and the simulator camera implement [`FrameSource`].
//! Everything after the source (decode, detection cascade, tracker,
//! calibration transform, history) is the same for both.

use std::time::Instant;

/// One raw frame from a camera device.
pub struct RawFrame {
    /// The frame bytes in the source format (for example MJPEG or GREY).
    pub bytes: Vec<u8>,
    /// Driver sequence number. A jump of more than one is a driver drop.
    pub sequence: u32,
    /// Driver timestamp, µs (device clock).
    pub driver_timestamp_us: i64,
    /// The station instant of the frame. The pipeline uses it as the
    /// frame time.
    pub arrived_at: Instant,
}

/// The image format that a source delivers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFormat {
    pub width: u32,
    pub height: u32,
    /// Bytes per row of the first plane.
    pub stride: u32,
    /// V4L2 FourCC, for example `MJPG`, `GREY` or `YUYV`.
    pub fourcc: String,
    /// Nominal frame period, µs.
    pub period_us: i64,
}

/// A camera device that delivers raw frames (docs/18 §2 source adapter,
/// camera part).
pub trait FrameSource: Send {
    fn format(&self) -> &SourceFormat;

    /// Blocks until the next frame. An error means that the device is lost;
    /// the pipeline stops and the station opens the device again later
    /// (docs/14 §10).
    fn next_frame(&mut self) -> Result<RawFrame, String>;
}
