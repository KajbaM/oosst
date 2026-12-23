//! The capture boundary of the camera pipeline (FR-EXT-002, docs/18 §2,
//! FR-CAP-011).
//!
//! A frame source delivers raw driver frames: the bytes as captured, the
//! driver sequence number, the driver timestamp and the arrival instant.
//! The V4L2 adapter and the simulator camera implement [`FrameSource`].
//! Everything after the source (decode, detection cascade, tracker,
//! calibration transform, history) is the same for both.

use super::frame_time::DriverStamp;
use std::time::Instant;

/// One raw frame from a camera device.
pub struct RawFrame {
    /// The frame bytes in the source format (for example MJPEG or GREY).
    pub bytes: Vec<u8>,
    /// Driver sequence number. A jump of more than one is a driver drop.
    pub sequence: u32,
    /// Driver timestamp (driver clock), `None` when the driver gave no
    /// usable timestamp.
    pub stamp: Option<DriverStamp>,
    /// Exposure time read back from the device, µs, `None` when it is not
    /// known.
    pub exposure_us: Option<u32>,
    /// The station instant when the source dequeued the frame. The
    /// pipeline uses it as the frame time only when `stamp` is not usable
    /// (FR-CAP-003).
    pub arrived_at: Instant,
    /// The driver marked the frame as damaged, for example because USB
    /// packets were lost. The pipeline counts the frame and does not track
    /// it (FR-CAP-004, A10).
    pub damaged: bool,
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

    /// The driver clock at the station instant `origin`, µs. The pipeline
    /// uses it to map driver timestamps to the session clock. `None` means
    /// that the station cannot read the driver clock.
    fn driver_origin_us(&self, origin: Instant) -> Option<i64>;

    /// True for a source that reads a recorded dataset (`replay`,
    /// FR-DATA-009), and for the simulated camera in the record mode of
    /// `record-raw --simulate`. The capture loop then waits for space in the hand-off
    /// queue and drops no frame. A live source returns false: its capture
    /// loop never waits (A4).
    fn lossless(&self) -> bool {
        false
    }
}
