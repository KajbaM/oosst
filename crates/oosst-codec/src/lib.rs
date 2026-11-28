//! JPEG encoding for the station: the preview frames (docs/13 §7) and the
//! simulated MJPEG camera (FR-CAP-011).
//!
//! The encoder of `jpeg-encoder` is generic over its writer, so Rust
//! compiles it in the crate that names the writer type. In the station
//! that is a dev build at `opt-level` 0, where one 640×480 frame took about
//! 6 ms instead of 1.3 ms. This crate names the writer type, and the
//! workspace `Cargo.toml` builds it optimised in dev builds.

#![forbid(unsafe_code)]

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
