//! The JPEG images of the camera preview (docs/08 §8.2).

use super::preview::{downscale_luma, PreviewLimits};
use super::{CameraSettingsStore, LatestLumaFrame};

/// The JPEG quality of the preview (`preview.jpeg_quality`, apply `live`).
pub(super) fn preview_quality(settings: &CameraSettingsStore) -> u8 {
    u8::try_from(settings.tracking.app.load().preview.jpeg_quality).unwrap_or(70)
}

/// The preview JPEG of a frame of the pipeline. An MJPEG frame goes to the
/// client as the camera sent it when it is not wider than the client limit.
pub(super) fn preview_jpeg(
    frame: &LatestLumaFrame,
    quality: u8,
    limits: PreviewLimits,
) -> Result<Vec<u8>, String> {
    match &frame.mjpeg {
        Some(mjpeg) if frame.width <= limits.max_width => Ok(mjpeg.clone()),
        _ => encode_limited_jpeg(&frame.luma, frame.width, frame.height, quality, limits),
    }
}

/// A preview JPEG of a luma frame, reduced to the client width limit
/// (`preview.max_width`).
pub(super) fn encode_limited_jpeg(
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

/// The preview JPEG of one raw frame: an MJPEG frame as it is, else the
/// luma plane encoded as JPEG.
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
pub(super) fn encode_preview_jpeg(
    frame: &[u8],
    geometry: &super::luma::FrameGeometry<'_>,
    quality: u8,
) -> Result<Vec<u8>, String> {
    if geometry.fourcc == "MJPG" {
        // The setup view and the scale lock use this frame, so a frame with
        // lost data is refused here too (FR-CAP-004).
        return super::luma::decode_luma(frame, geometry)
            .map(|_| frame.to_vec())
            .map_err(|error| format!("Camera returned an incomplete frame: {error}"));
    }
    let luma = super::luma::decode_luma(frame, geometry)?;
    encode_luma_jpeg(&luma, geometry.width, geometry.height, quality)
}

pub(super) fn encode_luma_jpeg(
    luma: &[u8],
    width: u32,
    height: u32,
    quality: u8,
) -> Result<Vec<u8>, String> {
    oosst_codec::encode_luma(luma, width, height, quality)
        .map_err(|error| format!("Camera preview: {error}"))
}
