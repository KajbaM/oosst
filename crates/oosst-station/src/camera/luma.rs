//! The luma plane of a raw camera frame (FR-CAP-004, docs/08 §2).
//!
//! The core luma extractor (`oosst_core::vision::luma`) does all
//! uncompressed formats. The station only decodes MJPEG. Then it passes the
//! decoded plane through the same extractor, so one implementation checks
//! the geometry of every format (A2).

use oosst_core::vision::luma::{extract_luma_into, LumaError, PixelFormat, RawFrame};

/// How the station gets the luma plane of a V4L2 FourCC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FrameFormat {
    /// An uncompressed format for the core extractor.
    Raw(PixelFormat),
    /// Motion JPEG: the station decodes it first.
    Mjpeg,
}

/// The format of a V4L2 FourCC. `y16_bits` is the `camera.y16_bits`
/// setting. `None` means that the station cannot read the format.
fn frame_format(fourcc: &str, y16_bits: u8) -> Option<FrameFormat> {
    Some(FrameFormat::Raw(match fourcc {
        "MJPG" => return Some(FrameFormat::Mjpeg),
        "GREY" | "Y800" => PixelFormat::Grey8,
        "Y16 " => PixelFormat::Y16 { bits: y16_bits },
        "YUYV" => PixelFormat::Yuyv,
        "UYVY" => PixelFormat::Uyvy,
        "NV12" => PixelFormat::Nv12,
        "YU12" | "I420" => PixelFormat::I420,
        _ => return None,
    }))
}

/// The geometry of a raw frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct FrameGeometry<'a> {
    pub width: u32,
    pub height: u32,
    /// Bytes per row of the first plane. MJPEG ignores it.
    pub stride: u32,
    pub fourcc: &'a str,
    /// The `camera.y16_bits` setting.
    pub y16_bits: u8,
}

/// Writes the packed luma plane of `bytes` into `out`. The function
/// reuses the capacity of `out`, so uncompressed frames cause no
/// allocation after the first frame (A4). Implements FR-CAP-004.
pub(super) fn decode_luma_into(
    bytes: &[u8],
    geometry: &FrameGeometry<'_>,
    out: &mut Vec<u8>,
) -> Result<(), String> {
    let format = frame_format(geometry.fourcc, geometry.y16_bits)
        .ok_or_else(|| format!("The station does not support {} frames", geometry.fourcc))?;
    let incomplete = |error| match error {
        LumaError::BufferTooShort => format!("Camera returned an incomplete frame: {error}"),
        _ => format!("Camera frame does not match the selected mode: {error}"),
    };
    match format {
        FrameFormat::Raw(format) => extract_luma_into(
            &RawFrame {
                width: geometry.width,
                height: geometry.height,
                stride: geometry.stride,
                format,
                data: bytes,
            },
            out,
        )
        .map_err(incomplete),
        FrameFormat::Mjpeg => {
            let decoded = image::load_from_memory(bytes)
                .map_err(|error| format!("Could not decode camera frame: {error}"))?
                .into_luma8();
            if decoded.width() != geometry.width || decoded.height() != geometry.height {
                return Err("Camera JPEG dimensions do not match selected mode".to_owned());
            }
            extract_luma_into(
                &RawFrame {
                    width: geometry.width,
                    height: geometry.height,
                    stride: geometry.width,
                    format: PixelFormat::Grey8,
                    data: decoded.as_raw(),
                },
                out,
            )
            .map_err(incomplete)
        }
    }
}

/// Like [`decode_luma_into`], with a new buffer. For one-shot frames only.
pub(super) fn decode_luma(bytes: &[u8], geometry: &FrameGeometry<'_>) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    decode_luma_into(bytes, geometry, &mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{decode_luma, decode_luma_into, FrameGeometry};
    use oosst_core::vision::luma::{extract_luma, PixelFormat, RawFrame, Y16_DEFAULT_BITS};

    const WIDTH: u32 = 5;
    const HEIGHT: u32 = 3;

    fn geometry(fourcc: &str, stride: u32, y16_bits: u8) -> FrameGeometry<'_> {
        FrameGeometry {
            width: WIDTH,
            height: HEIGHT,
            stride,
            fourcc,
            y16_bits,
        }
    }

    /// A test frame with odd row padding and bytes that differ per pixel.
    fn bytes(stride: u32, len: usize) -> Vec<u8> {
        (0..len)
            .map(|index| {
                let column = index % stride as usize;
                (index * 37 + column * 11) as u8
            })
            .collect()
    }

    fn core(format: PixelFormat, stride: u32, data: &[u8]) -> Vec<u8> {
        extract_luma(&RawFrame {
            width: WIDTH,
            height: HEIGHT,
            stride,
            format,
            data,
        })
        .expect("core luma")
    }

    fn assert_station_equals_core(fourcc: &str, format: PixelFormat, stride: u32, len: usize) {
        let data = bytes(stride, len);
        let station = decode_luma(&data, &geometry(fourcc, stride, Y16_DEFAULT_BITS))
            .unwrap_or_else(|error| panic!("{fourcc}: {error}"));
        assert_eq!(station, core(format, stride, &data), "{fourcc}");
    }

    #[test]
    fn fr_cap_004_nfr_port_003_station_luma_equals_core_luma_grey() {
        assert_station_equals_core("GREY", PixelFormat::Grey8, 7, 7 * 3);
        assert_station_equals_core("Y800", PixelFormat::Grey8, 5, 5 * 3);
    }

    #[test]
    fn fr_cap_004_nfr_port_003_station_luma_equals_core_luma_y16() {
        // The bytes include values above 10 bits: the core saturates them.
        assert_station_equals_core("Y16 ", PixelFormat::y16_default(), 11, 11 * 3);
    }

    #[test]
    fn fr_cap_004_nfr_port_003_station_luma_equals_core_luma_yuyv() {
        assert_station_equals_core("YUYV", PixelFormat::Yuyv, 11, 11 * 3);
    }

    #[test]
    fn fr_cap_004_station_luma_equals_core_luma_uyvy() {
        assert_station_equals_core("UYVY", PixelFormat::Uyvy, 10, 10 * 3);
    }

    #[test]
    fn fr_cap_004_nfr_port_003_station_luma_equals_core_luma_nv12() {
        // The Y plane and the interleaved chroma plane.
        assert_station_equals_core("NV12", PixelFormat::Nv12, 6, 6 * 3 + 6 * 2);
    }

    #[test]
    fn fr_cap_004_station_luma_equals_core_luma_i420() {
        assert_station_equals_core("YU12", PixelFormat::I420, 5, 5 * 3 + 3 * 2 * 2);
        assert_station_equals_core("I420", PixelFormat::I420, 5, 5 * 3);
    }

    #[test]
    fn fr_cap_004_nfr_port_003_station_luma_equals_core_luma_mjpeg() {
        let plane: Vec<u8> = (0..WIDTH * HEIGHT).map(|i| (i * 16) as u8).collect();
        let mut jpeg = Vec::new();
        jpeg_encoder::Encoder::new(&mut jpeg, 90)
            .encode(
                &plane,
                WIDTH as u16,
                HEIGHT as u16,
                jpeg_encoder::ColorType::Luma,
            )
            .expect("JPEG");
        let decoded = image::load_from_memory(&jpeg)
            .expect("decoded")
            .into_luma8();
        let station = decode_luma(&jpeg, &geometry("MJPG", 0, Y16_DEFAULT_BITS)).expect("luma");
        assert_eq!(station, core(PixelFormat::Grey8, WIDTH, decoded.as_raw()));
    }

    #[test]
    fn fr_cap_004_nfr_port_003_station_y16_uses_the_bit_depth_setting() {
        let settings = oosst_core::settings::Settings::default()
            .apply_patch(&serde_json::json!({"camera": {"y16_bits": 12}}))
            .expect("settings");
        let data = 4095u16.to_le_bytes();
        let geometry = FrameGeometry {
            width: 1,
            height: 1,
            stride: 2,
            fourcc: "Y16 ",
            y16_bits: settings.camera.y16_bits,
        };
        assert_eq!(decode_luma(&data, &geometry).expect("luma"), [255]);
    }

    #[test]
    fn fr_cap_004_station_luma_rejects_bad_frames_and_reuses_the_buffer() {
        let data = bytes(WIDTH, (WIDTH * HEIGHT) as usize);
        assert!(decode_luma(&data[..10], &geometry("GREY", WIDTH, 10)).is_err());
        assert!(decode_luma(&data, &geometry("RGB3", WIDTH, 10)).is_err());
        assert!(decode_luma(&data, &geometry("Y16 ", WIDTH * 2, 7)).is_err());
        assert!(decode_luma(&data, &geometry("MJPG", 0, 10)).is_err());
        let mut out = Vec::with_capacity(64);
        let capacity = out.capacity();
        for _ in 0..3 {
            decode_luma_into(&data, &geometry("GREY", WIDTH, 10), &mut out).expect("luma");
        }
        assert_eq!((out.len(), out.capacity()), (15, capacity));
    }
}
