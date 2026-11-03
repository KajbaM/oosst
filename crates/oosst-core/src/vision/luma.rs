//! Luma extraction for uncompressed camera formats (FR-CAP-004,
//! docs/08 §2). Every format is reduced to a packed 8-bit luma plane;
//! colour cameras use the same path (only luma is kept). MJPEG is decoded
//! by the station, not here.

use core::fmt;

/// Bit depth assumed for Y16 frames when the camera does not report one
/// (docs/08 §2: "default 10 → shift 2"). Single definition (A3); see
/// Q-DET-5 in docs/21.
pub const Y16_DEFAULT_BITS: u8 = 10;

/// Uncompressed pixel formats with a luma plane (docs/08 §1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    /// 8-bit grey; the plane is used directly.
    Grey8,
    /// 16-bit little-endian grey with `bits` significant bits (8–16);
    /// `y8 = y16 >> (bits − 8)`.
    Y16 { bits: u8 },
    /// Packed 4:2:2, byte order Y0 U Y1 V.
    Yuyv,
    /// Packed 4:2:2, byte order U Y0 V Y1.
    Uyvy,
    /// Semi-planar 4:2:0; the Y plane comes first.
    Nv12,
    /// Planar 4:2:0; the Y plane comes first.
    I420,
}

impl PixelFormat {
    /// Y16 with the default bit depth.
    pub const fn y16_default() -> Self {
        Self::Y16 {
            bits: Y16_DEFAULT_BITS,
        }
    }

    /// Bytes one row of `width` pixels occupies in the luma-carrying plane.
    fn min_row_bytes(self, width: usize) -> Option<usize> {
        match self {
            Self::Grey8 | Self::Nv12 | Self::I420 => Some(width),
            Self::Y16 { .. } | Self::Yuyv | Self::Uyvy => width.checked_mul(2),
        }
    }
}

/// A borrowed raw frame. `stride` is the byte distance between rows of
/// the first (luma-carrying) plane. Only that plane is read, so planar
/// formats need not include their chroma planes.
#[derive(Clone, Copy, Debug)]
pub struct RawFrame<'a> {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub format: PixelFormat,
    pub data: &'a [u8],
}

/// Why a raw frame cannot be converted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LumaError {
    /// Width or height is zero.
    EmptyFrame,
    /// The stride is smaller than one row of pixels.
    StrideTooSmall,
    /// The buffer is shorter than the geometry requires.
    BufferTooShort,
    /// Y16 bit depth outside 8–16.
    InvalidBitDepth,
}

impl fmt::Display for LumaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::EmptyFrame => "frame has zero width or height",
            Self::StrideTooSmall => "stride is smaller than one row of pixels",
            Self::BufferTooShort => "buffer is shorter than the frame geometry requires",
            Self::InvalidBitDepth => "Y16 bit depth must be between 8 and 16",
        })
    }
}

impl std::error::Error for LumaError {}

/// Extracts the luma plane into `out`, which is resized to
/// `width × height` (packed, stride = width). Reusing `out` across frames
/// avoids per-frame allocation. Implements FR-CAP-004 (docs/08 §2).
pub fn extract_luma_into(raw: &RawFrame<'_>, out: &mut Vec<u8>) -> Result<(), LumaError> {
    let (width, height, stride) = (raw.width as usize, raw.height as usize, raw.stride as usize);
    if width == 0 || height == 0 {
        return Err(LumaError::EmptyFrame);
    }
    let row_bytes = raw
        .format
        .min_row_bytes(width)
        .ok_or(LumaError::BufferTooShort)?;
    if stride < row_bytes {
        return Err(LumaError::StrideTooSmall);
    }
    let needed = stride
        .checked_mul(height - 1)
        .and_then(|n| n.checked_add(row_bytes))
        .ok_or(LumaError::BufferTooShort)?;
    if raw.data.len() < needed {
        return Err(LumaError::BufferTooShort);
    }
    let shift = match raw.format {
        PixelFormat::Y16 { bits } if (8..=16).contains(&bits) => bits - 8,
        PixelFormat::Y16 { .. } => return Err(LumaError::InvalidBitDepth),
        _ => 0,
    };
    out.clear();
    out.reserve(width * height);
    for y in 0..height {
        let row = &raw.data[y * stride..y * stride + row_bytes];
        match raw.format {
            PixelFormat::Grey8 | PixelFormat::Nv12 | PixelFormat::I420 => {
                out.extend_from_slice(row);
            }
            PixelFormat::Y16 { .. } => out.extend(row.chunks_exact(2).map(|pair| {
                let value = u16::from_le_bytes([pair[0], pair[1]]) >> shift;
                // Bits above the declared depth are noise; saturate them.
                value.min(255) as u8
            })),
            PixelFormat::Yuyv => out.extend(row.iter().step_by(2).copied()),
            PixelFormat::Uyvy => out.extend(row.iter().skip(1).step_by(2).copied()),
        }
    }
    Ok(())
}

/// Like [`extract_luma_into`], returning an owned packed plane.
pub fn extract_luma(raw: &RawFrame<'_>) -> Result<Vec<u8>, LumaError> {
    let mut out = Vec::new();
    extract_luma_into(raw, &mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(
        format: PixelFormat,
        width: u32,
        height: u32,
        stride: u32,
        data: &[u8],
    ) -> RawFrame<'_> {
        RawFrame {
            width,
            height,
            stride,
            format,
            data,
        }
    }

    #[test]
    fn fr_cap_004_grey8_honours_stride() {
        // 3×2 pixels, stride 5 (odd), padding bytes 0xEE.
        let data = [1, 2, 3, 0xEE, 0xEE, 4, 5, 6];
        let luma = extract_luma(&frame(PixelFormat::Grey8, 3, 2, 5, &data)).unwrap();
        assert_eq!(luma, [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn fr_cap_004_y16_shifts_by_bit_depth() {
        // 10-bit values 1023, 512, 4 → 255, 128, 1; stride 7 (odd padding).
        let mut data = Vec::new();
        for value in [1023u16, 512, 4] {
            data.extend_from_slice(&value.to_le_bytes());
        }
        data.push(0xEE);
        for value in [0u16, 1020, 8] {
            data.extend_from_slice(&value.to_le_bytes());
        }
        let raw = frame(PixelFormat::y16_default(), 3, 2, 7, &data);
        assert_eq!(extract_luma(&raw).unwrap(), [255, 128, 1, 0, 255, 2]);
        let raw12 = frame(PixelFormat::Y16 { bits: 12 }, 3, 1, 6, &data[..6]);
        assert_eq!(extract_luma(&raw12).unwrap(), [63, 32, 0]);
        let raw8 = frame(PixelFormat::Y16 { bits: 8 }, 3, 1, 6, &data[..6]);
        assert_eq!(extract_luma(&raw8).unwrap(), [255, 255, 4]);
        let bad = frame(PixelFormat::Y16 { bits: 7 }, 3, 1, 6, &data[..6]);
        assert_eq!(extract_luma(&bad), Err(LumaError::InvalidBitDepth));
    }

    #[test]
    fn fr_cap_004_yuyv_and_uyvy_take_every_luma_byte() {
        // 2×2 pixels, stride 5 (one padding byte per row).
        let yuyv = [10, 128, 11, 129, 0xEE, 12, 130, 13, 131];
        let luma = extract_luma(&frame(PixelFormat::Yuyv, 2, 2, 5, &yuyv)).unwrap();
        assert_eq!(luma, [10, 11, 12, 13]);
        let uyvy = [128, 20, 129, 21, 0xEE, 130, 22, 131, 23];
        let luma = extract_luma(&frame(PixelFormat::Uyvy, 2, 2, 5, &uyvy)).unwrap();
        assert_eq!(luma, [20, 21, 22, 23]);
    }

    #[test]
    fn fr_cap_004_planar_formats_use_the_y_plane() {
        // 3×2 Y plane with stride 3 followed by chroma bytes, and a
        // truncated buffer holding only the Y plane with stride 4.
        let nv12 = [1, 2, 3, 4, 5, 6, 90, 91, 92, 93];
        for format in [PixelFormat::Nv12, PixelFormat::I420] {
            assert_eq!(
                extract_luma(&frame(format, 3, 2, 3, &nv12)).unwrap(),
                [1, 2, 3, 4, 5, 6]
            );
            let y_only = [1, 2, 3, 0xEE, 4, 5, 6];
            assert_eq!(
                extract_luma(&frame(format, 3, 2, 4, &y_only)).unwrap(),
                [1, 2, 3, 4, 5, 6]
            );
        }
    }

    #[test]
    fn fr_cap_004_rejects_inconsistent_geometry_and_reuses_the_buffer() {
        let data = [0u8; 8];
        let grey = |w, h, s, d| extract_luma(&frame(PixelFormat::Grey8, w, h, s, d));
        assert_eq!(grey(0, 2, 4, &data), Err(LumaError::EmptyFrame));
        assert_eq!(grey(4, 2, 3, &data), Err(LumaError::StrideTooSmall));
        assert_eq!(grey(4, 3, 4, &data), Err(LumaError::BufferTooShort));
        assert_eq!(
            extract_luma(&frame(PixelFormat::Yuyv, 4, 2, 4, &data)),
            Err(LumaError::StrideTooSmall)
        );
        let mut out = vec![9u8; 100];
        let capacity = out.capacity();
        extract_luma_into(&frame(PixelFormat::Grey8, 4, 2, 4, &data), &mut out).unwrap();
        assert_eq!((out.len(), out.capacity()), (8, capacity));
    }
}
