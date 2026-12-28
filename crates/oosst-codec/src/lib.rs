//! The JPEG code that runs for each frame: the encoder of the preview
//! frames (docs/13 §7) and of the simulated MJPEG camera (FR-CAP-011), and
//! the luma decoder of the camera frames (FR-CAP-004, [`mjpeg`]).
//!
//! The encoder and the decoder are generic over the writer and the reader,
//! so Rust compiles them in the crate that names these types. In the station
//! that is a dev build at `opt-level` 0. There, one 640×480 frame took about
//! 6 ms instead of 1.3 ms to encode, and the check for lost image data of
//! one 1920×1080 frame took 14 ms. This crate names the types, and the
//! workspace `Cargo.toml` builds it optimised in dev builds.

#![forbid(unsafe_code)]

mod jpeg_scan;
pub mod mjpeg;

/// Encodes an 8-bit luma image of `width` × `height` pixels as a
/// grey-scale JPEG at `quality` (1 to 100).
pub fn encode_luma(luma: &[u8], width: u32, height: u32, quality: u8) -> Result<Vec<u8>, String> {
    let width = u16::try_from(width).map_err(|_| "The image is too wide for JPEG".to_owned())?;
    let height = u16::try_from(height).map_err(|_| "The image is too high for JPEG".to_owned())?;
    let mut output = Vec::new();
    jpeg_encoder::Encoder::new(&mut output, quality)
        .encode(luma, width, height, jpeg_encoder::ColorType::Luma)
        .map_err(|error| format!("Could not encode the JPEG image: {error}"))?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_cap_011_encodes_a_grey_jpeg_and_refuses_oversized_images() {
        let jpeg = encode_luma(&[128; 64], 8, 8, 80).expect("JPEG");
        assert!(jpeg.starts_with(&[0xFF, 0xD8]));
        assert!(jpeg.ends_with(&[0xFF, 0xD9]));
        assert!(encode_luma(&[0; 4], 70_000, 1, 80).is_err());
        assert!(encode_luma(&[0; 3], 2, 2, 80).is_err());
    }
}
