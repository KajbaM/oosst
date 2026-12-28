//! The luma plane of a Motion JPEG frame (FR-CAP-004, docs/08 §2).

use crate::jpeg_scan;

/// Writes the Y plane of the Motion JPEG frame `bytes` into `out` and
/// reuses the capacity of `out` (A4). `size` is the width and the height
/// of the camera mode.
///
/// Refuses a frame whose image data ends before the last row: the decoder
/// can fill the missing rows with grey, and a grey half disc is a wrong
/// measurement. A camera can have unusual headers, padding, or no end
/// marker, so these are accepted.
///
/// A frame that lost a USB packet has less image data, and each block after
/// the loss is at a wrong position. [`jpeg_scan`] makes such a loss
/// visible.
pub fn decode_luma_into(bytes: &[u8], size: (u32, u32), out: &mut Vec<u8>) -> Result<(), String> {
    let data = jpeg_scan::image_data(bytes)
        .map_err(|problem| format!("Could not decode camera frame: {problem}"))?;
    match decode_jpeg(data.bytes, !data.complete, size, out) {
        Err(problem) if !data.complete => match jpeg_scan::complete(bytes) {
            Some(bytes) => decode_jpeg(bytes, false, size, out),
            None => Err(problem),
        },
        result => result,
    }
}

/// The Y plane of the JPEG frame `bytes` into `out`. In the strict mode,
/// missing or wrong image data is an error.
pub(crate) fn decode_jpeg(
    bytes: &[u8],
    strict: bool,
    size: (u32, u32),
    out: &mut Vec<u8>,
) -> Result<(), String> {
    let options = zune_core::options::DecoderOptions::default()
        .jpeg_set_out_colorspace(zune_core::colorspace::ColorSpace::Luma);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(
        zune_core::bytestream::ZCursor::new(bytes),
        options,
    );
    let failed =
        |error: zune_jpeg::errors::DecodeErrors| format!("Could not decode camera frame: {error}");
    decoder.decode_headers().map_err(failed)?;
    // The strict mode after the headers applies to the image data only.
    decoder.set_options(decoder.options().set_strict_mode(strict));
    let (width, height) = decoder
        .dimensions()
        .ok_or_else(|| "Could not decode camera frame: no image size".to_owned())?;
    if (u32::try_from(width).ok(), u32::try_from(height).ok()) != (Some(size.0), Some(size.1)) {
        return Err("Camera JPEG dimensions do not match selected mode".to_owned());
    }
    let length = decoder
        .output_buffer_size()
        .ok_or_else(|| "Could not decode camera frame: no output size".to_owned())?;
    if length != width * height {
        return Err(
            "Could not decode camera frame: the luma output is not one byte per pixel".to_owned(),
        );
    }
    out.resize(length, 0);
    decoder.decode_into(out).map_err(failed)
}
