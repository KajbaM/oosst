//! The luma plane of a raw camera frame (FR-CAP-004, docs/08 §2).
//!
//! The core luma extractor (`oosst_core::vision::luma`) does all
//! uncompressed formats. The station only decodes MJPEG. Then it passes the
//! decoded plane through the same extractor, so one implementation checks
//! the geometry of every format (A2).

use super::jpeg_scan;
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
        // The luma (Y) plane only: the decoder skips the colour conversion
        // and writes into the reused buffer (NFR-PERF-002, docs/08 §2).
        FrameFormat::Mjpeg => decode_mjpeg_luma_into(bytes, geometry, out),
    }
}

/// The Y plane of a Motion JPEG frame into `out` (its capacity is reused).
/// Refuses a frame whose image data ends before the last row: the decoder
/// can fill the missing rows with grey, and a grey half disc is a wrong
/// measurement. A camera can have unusual headers, padding, or no end
/// marker, so these are accepted.
///
/// A frame that lost a USB packet has less image data, and each block after
/// the loss is at a wrong position. [`jpeg_scan`] makes such a loss
/// visible.
fn decode_mjpeg_luma_into(
    bytes: &[u8],
    geometry: &FrameGeometry<'_>,
    out: &mut Vec<u8>,
) -> Result<(), String> {
    let data = jpeg_scan::image_data(bytes)
        .map_err(|problem| format!("Could not decode camera frame: {problem}"))?;
    match decode_jpeg(data.bytes, !data.complete, geometry, out) {
        Err(problem) if !data.complete => match jpeg_scan::complete(bytes) {
            Some(bytes) => decode_jpeg(bytes, false, geometry, out),
            None => Err(problem),
        },
        result => result,
    }
}

/// The Y plane of the JPEG frame `bytes` into `out`. In the strict mode,
/// missing or wrong image data is an error.
pub(super) fn decode_jpeg(
    bytes: &[u8],
    strict: bool,
    geometry: &FrameGeometry<'_>,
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
    if u32::try_from(width).ok() != Some(geometry.width)
        || u32::try_from(height).ok() != Some(geometry.height)
    {
        return Err("Camera JPEG dimensions do not match selected mode".to_owned());
    }
    let size = decoder
        .output_buffer_size()
        .ok_or_else(|| "Could not decode camera frame: no output size".to_owned())?;
    if size != width * height {
        return Err(
            "Could not decode camera frame: the luma output is not one byte per pixel".to_owned(),
        );
    }
    out.resize(size, 0);
    decoder.decode_into(out).map_err(failed)
}

/// Like [`decode_luma_into`], with a new buffer. For one-shot frames only.
// Only the single-frame preview of the native adapters decodes one-shot
// frames.
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
pub(super) fn decode_luma(bytes: &[u8], geometry: &FrameGeometry<'_>) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    decode_luma_into(bytes, geometry, &mut out)?;
    Ok(out)
}

#[cfg(test)]
pub(super) mod tests {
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
    fn fr_cap_004_nfr_perf_002_colour_mjpeg_gives_the_y_plane() {
        // A YCbCr 4:2:2 JPEG as a UVC camera sends it: a smooth, nearly
        // grey image like a paper target. The station keeps the Y plane,
        // which is within the JPEG error of the source luma.
        let (w, h) = (32_u32, 16_u32);
        let source: Vec<[u8; 3]> = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let grey = (40 + x * 5 + y * 3) as u8;
                [grey.saturating_add(6), grey, grey.saturating_sub(4)]
            })
            .collect();
        let rgb: Vec<u8> = source.iter().flatten().copied().collect();
        let mut jpeg = Vec::new();
        let mut encoder = jpeg_encoder::Encoder::new(&mut jpeg, 95);
        encoder.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_2_2);
        encoder
            .encode(&rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb)
            .expect("JPEG");
        let size = FrameGeometry {
            width: w,
            height: h,
            ..geometry("MJPG", 0, Y16_DEFAULT_BITS)
        };
        let station = decode_luma(&jpeg, &size).expect("luma");
        assert_eq!(station.len(), (w * h) as usize);
        for (y, [r, g, b]) in station.iter().zip(&source) {
            let luma = 0.299 * f64::from(*r) + 0.587 * f64::from(*g) + 0.114 * f64::from(*b);
            assert!((f64::from(*y) - luma).abs() <= 3.0, "{y} vs {luma}");
        }
        // A frame of another size is refused.
        let wider = FrameGeometry {
            width: w + 2,
            ..size
        };
        assert!(decode_luma(&jpeg, &wider).is_err());
    }

    /// A 640×480 colour JPEG of a target with sensor noise.
    pub(in crate::camera) fn target_jpeg() -> (Vec<u8>, FrameGeometry<'static>) {
        let (w, h) = (640_u32, 480_u32);
        let mut noise = 1_u32;
        let rgb: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                let (x, y) = (f64::from(i % w) - 320.0, f64::from(i / w) - 240.0);
                noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let grey = if x * x + y * y < 100.0 * 100.0 {
                    30
                } else {
                    200
                };
                let value = grey + (noise >> 28) as u8;
                [value, value, value.saturating_sub(6)]
            })
            .collect();
        let mut jpeg = Vec::new();
        let mut encoder = jpeg_encoder::Encoder::new(&mut jpeg, 85);
        encoder.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_2_2);
        encoder
            .encode(&rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb)
            .expect("JPEG");
        let size = FrameGeometry {
            width: w,
            height: h,
            ..geometry("MJPG", 0, Y16_DEFAULT_BITS)
        };
        (jpeg, size)
    }

    /// FR-CAP-004 "Damaged frames": a JPEG whose image data ends early is
    /// refused, also when the driver buffer has zeros after the data. A
    /// frame without an end marker, with padding after it, or with zeros
    /// before a header is complete.
    #[test]
    fn fr_cap_004_a_jpeg_with_lost_image_data_is_refused() {
        let (jpeg, size) = target_jpeg();
        let good = decode_luma(&jpeg, &size).expect("luma");
        for percent in [30, 60, 90, 97] {
            let mut cut = jpeg[..jpeg.len() * percent / 100].to_vec();
            assert!(decode_luma(&cut, &size).is_err(), "cut at {percent} %");
            cut.resize(jpeg.len(), 0);
            assert!(decode_luma(&cut, &size).is_err(), "zeros from {percent} %");
        }
        // The single frame of the setup view and the scale lock too.
        let single = |frame: &[u8]| super::super::platform::encode_preview_jpeg(frame, &size, 85);
        let error = single(&jpeg[..jpeg.len() / 2]).expect_err("cut");
        assert!(error.starts_with("Camera returned an incomplete frame"));
        assert_eq!(single(&jpeg).expect("frame"), jpeg);
        let without_end = jpeg[..jpeg.len() - 2].to_vec();
        let padded = [jpeg.as_slice(), &[0; 700]].concat();
        let header_zeros = [&jpeg[..2], &[0; 8], &jpeg[2..]].concat();
        for (name, frame) in [
            ("no end marker", without_end),
            ("padding", padded),
            ("zeros before a header", header_zeros),
        ] {
            assert!(decode_luma(&frame, &size).expect(name) == good, "{name}");
        }
    }

    /// FR-CAP-004 "Lost USB packet": a frame with its end marker, but without
    /// a part of its image data. The loss is at 40 positions of the frame.
    #[test]
    fn fr_cap_004_a_jpeg_that_lost_a_usb_packet_is_refused() {
        let (jpeg, size) = target_jpeg();
        for lost in [512, 1024, 3060] {
            for step in 0..40 {
                let start = 700 + step * (jpeg.len() - lost - 702) / 39;
                let frame = [&jpeg[..start], &jpeg[start + lost..]].concat();
                assert!(frame.ends_with(&[0xFF, 0xD9]));
                let padded = [frame.as_slice(), &[0; 700]].concat();
                for (name, frame) in [("frame", frame), ("padded frame", padded)] {
                    assert!(
                        decode_luma(&frame, &size).is_err(),
                        "{name} without {lost} bytes at {start}"
                    );
                }
            }
        }
    }

    /// FR-CAP-004 "MJPEG decode budget" (NFR-PERF-002, docs/08 §2, §9): a
    /// 640×480 colour frame of a target with sensor noise. The Nightly job
    /// runs this test in a release build. The limit is the 1.5 ms of
    /// docs/08 §9 for the p50 and not for the p95: this test has no
    /// calibration factor for the CPU of the runner.
    #[test]
    #[ignore = "a time limit: run with --release"]
    fn fr_cap_004_nfr_perf_002_mjpeg_luma_decode_stays_in_the_budget() {
        let (jpeg, size) = target_jpeg();
        let mut out = Vec::new();
        let mut times: Vec<std::time::Duration> = (0..600)
            .map(|_| {
                let started = std::time::Instant::now();
                decode_luma_into(&jpeg, &size, &mut out).expect("luma");
                started.elapsed()
            })
            .collect();
        times.sort_unstable();
        let (p50, p95) = (times[300], times[570]);
        println!(
            "MJPEG luma decode, {} bytes: p50 {p50:?}, p95 {p95:?}",
            jpeg.len()
        );
        assert!(p50 <= std::time::Duration::from_micros(1_500), "{p50:?}");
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
