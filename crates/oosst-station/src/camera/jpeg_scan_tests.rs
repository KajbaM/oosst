//! The image data of camera JPEG frames (FR-CAP-004, docs/08 §2).

use super::super::luma::{decode_jpeg, decode_luma, FrameGeometry};
use super::{complete, image_data, markers, Headers, EOI, STANDARD_TABLES};
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};

const WIDTH: u16 = 322;
const HEIGHT: u16 = 243;

fn size() -> FrameGeometry<'static> {
    FrameGeometry {
        width: u32::from(WIDTH),
        height: u32::from(HEIGHT),
        stride: 0,
        fourcc: "MJPG",
        y16_bits: 10,
    }
}

/// A target with sensor noise. `seed` changes the noise and the position.
fn rgb(seed: u32) -> Vec<u8> {
    let mut noise = seed.wrapping_mul(7919) | 1;
    let centre = f64::from(100 + seed % 60);
    (0..u32::from(WIDTH) * u32::from(HEIGHT))
        .flat_map(|index| {
            let x = f64::from(index % u32::from(WIDTH)) - centre;
            let y = f64::from(index / u32::from(WIDTH)) - 120.0;
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let grey = if x * x + y * y < 3600.0 { 30 } else { 200 };
            let value = grey + (noise >> 28) as u8;
            [value, value, value.saturating_sub(6)]
        })
        .collect()
}

fn jpeg(seed: u32, change: impl Fn(&mut Encoder<&mut Vec<u8>>)) -> Vec<u8> {
    let mut jpeg = Vec::new();
    let mut encoder = Encoder::new(&mut jpeg, 85);
    encoder.set_sampling_factor(SamplingFactor::R_4_2_2);
    change(&mut encoder);
    encoder
        .encode(&rgb(seed), WIDTH, HEIGHT, ColorType::Rgb)
        .expect("JPEG");
    jpeg
}

/// The luma of the decoder without the checks of the station.
fn plain_luma(jpeg: &[u8]) -> Vec<u8> {
    let options = zune_core::options::DecoderOptions::default()
        .jpeg_set_out_colorspace(zune_core::colorspace::ColorSpace::Luma);
    zune_jpeg::JpegDecoder::new_with_options(zune_core::bytestream::ZCursor::new(jpeg), options)
        .decode()
        .expect("decoded")
}

/// `jpeg` without the segments of the marker `marker`.
fn without_segments(jpeg: &[u8], marker: u8) -> Vec<u8> {
    let (mut result, mut from) = (jpeg[..2].to_vec(), 2);
    while jpeg[from + 1] != 0xDA {
        let length = usize::from(u16::from_be_bytes([jpeg[from + 2], jpeg[from + 3]]));
        let segment = &jpeg[from..from + 2 + length];
        if segment[1] != marker {
            result.extend_from_slice(segment);
        }
        from += segment.len();
    }
    result.extend_from_slice(&jpeg[from..]);
    result
}

/// FR-CAP-004 "Frame with restart markers": each complete frame gives the
/// luma of the decoder, for each form of a frame.
#[test]
fn fr_cap_004_complete_jpeg_frames_are_accepted() {
    use SamplingFactor::{R_4_2_0, R_4_2_2, R_4_4_0, R_4_4_4};
    let mcus = u16::div_ceil(WIDTH, 16);
    for sampling in [R_4_4_4, R_4_2_2, R_4_2_0, R_4_4_0] {
        for interval in [0, 1, 4, 7, mcus, 2 * mcus, 5000] {
            for seed in 0..4 {
                let frame = jpeg(seed, |encoder| {
                    encoder.set_sampling_factor(sampling);
                    encoder.set_restart_interval(interval);
                });
                let name = format!("{sampling:?}, interval {interval}, seed {seed}");
                let data = image_data(&frame).expect(&name);
                assert_eq!(data.complete, interval != 0, "{name}");
                assert_eq!(complete(&frame), Some(frame.as_slice()), "{name}");
                // The first decode accepts the frame: a second decode of each
                // frame needs two times the budget (NFR-PERF-002). The strict
                // decoder refuses complete 4:4:0 frames, which cameras do not
                // send.
                let first = decode_jpeg(data.bytes, !data.complete, &size(), &mut Vec::new());
                assert!(first.is_ok() || sampling == R_4_4_0, "{name}: {first:?}");
                let luma = decode_luma(&frame, &size()).expect(&name);
                assert!(luma == plain_luma(&frame), "{name}");
            }
        }
    }
}

/// The time of the scan next to the time of the decoder.
#[test]
#[ignore = "a measurement: run with --release"]
fn fr_cap_004_time_of_the_jpeg_scan() {
    let frame = jpeg(1, |encoder| encoder.set_restart_interval(21));
    let without_markers = jpeg(1, |_| {});
    let mut out = Vec::new();
    let mut measure = |name: &str, work: &mut dyn FnMut(&mut Vec<u8>)| {
        let started = std::time::Instant::now();
        (0..500).for_each(|_| work(&mut out));
        println!("{name}: {:?}", started.elapsed() / 500);
    };
    measure("scan", &mut |_| assert!(complete(&frame).is_some()));
    measure("scan and decoder", &mut |out| {
        super::super::luma::decode_luma_into(&frame, &size(), out).expect("luma");
    });
    measure("decoder, no restart markers", &mut |out| {
        super::super::luma::decode_luma_into(&without_markers, &size(), out).expect("luma");
    });
}

/// Bytes after the frame, no end marker, more bytes before a marker, and a
/// restart marker at the end do not make a frame incomplete.
#[test]
fn fr_cap_004_unusual_ends_of_a_jpeg_are_accepted() {
    for interval in [0, 7] {
        let frame = jpeg(3, |encoder| encoder.set_restart_interval(interval));
        let good = plain_luma(&frame);
        let body = &frame[..frame.len() - 2];
        let long = vec![0; 2 * frame.len()];
        // The driver buffer can hold a part of an older frame.
        let old = &frame[frame.len() / 3..];
        let mut forms = vec![
            ("zeros", [&frame, long.as_slice()].concat()),
            ("old frame", [&frame, old].concat()),
            ("no end marker", body.to_vec()),
            ("no end marker, zeros", [body, &long].concat()),
        ];
        if interval != 0 {
            forms.push((
                "restart at the end",
                [body, &[0xFF, 0xD3, 0xFF, 0xD9]].concat(),
            ));
            forms.push(("fill bytes", [body, &[0, 0xFF, 0xFF, 0xD9]].concat()));
        }
        for (name, form) in forms {
            let luma = decode_luma(&form, &size());
            assert!(luma.expect(name) == good, "{name}, interval {interval}");
        }
    }
}

/// FR-CAP-004: the frame of a camera without Huffman tables uses the
/// tables of the standard.
#[test]
fn fr_cap_004_a_jpeg_without_huffman_tables_is_accepted() {
    for interval in [0, 7] {
        let frame = jpeg(5, |encoder| {
            encoder.set_restart_interval(interval);
        });
        let short = without_segments(&without_segments(&frame, 0xE0), 0xC4);
        assert!(short.len() + STANDARD_TABLES.len() < frame.len() + 40);
        let avi = [
            &short[..2],
            b"\xFF\xE0\x00\x10AVI1\0\0\0\0\0\0\0\0\0\0",
            &short[2..],
        ]
        .concat();
        let luma = decode_luma(&avi, &size()).expect("luma");
        assert!(luma == plain_luma(&frame), "interval {interval}");
        let middle = avi.len() / 2;
        let lost = [&avi[..middle], &avi[middle + 512..]].concat();
        assert!(decode_luma(&lost, &size()).is_err(), "interval {interval}");
    }
}

/// A complete progressive frame is accepted. The decoder needs its end
/// marker.
#[test]
fn fr_cap_004_a_progressive_jpeg_is_accepted() {
    let frame = jpeg(4, |encoder| encoder.set_progressive(true));
    let luma = decode_luma(&frame, &size()).expect("luma");
    assert!(luma == plain_luma(&frame));
}

/// FR-CAP-004 "Frame with restart markers": the decoder continues at the
/// next restart marker, so a loss in one interval gave no error.
#[test]
fn fr_cap_004_a_jpeg_with_restart_markers_that_lost_data_is_refused() {
    for interval in [1, 7, 21, 200] {
        let frame = jpeg(6, |encoder| encoder.set_restart_interval(interval));
        let data = Headers::read(&frame).expect("headers").data;
        for lost in [512, 1024, 3060] {
            for step in 0..60 {
                let start = data + step * (frame.len() - 2 - lost - data) / 59;
                let damaged = [&frame[..start], &frame[start + lost..]].concat();
                assert!(
                    decode_luma(&damaged, &size()).is_err(),
                    "interval {interval}, {lost} bytes at {start} of {}",
                    frame.len()
                );
            }
        }
        // One or eight complete intervals.
        let at: Vec<usize> = markers(&frame, data).map(|(at, _)| at).collect();
        for count in [1, 8] {
            if at.len() > count + 1 {
                let damaged = [&frame[..at[0]], &frame[at[count]..]].concat();
                assert!(decode_luma(&damaged, &size()).is_err(), "{count} intervals");
            }
        }
    }
}

/// The scan reads bytes of a camera: no input stops the station.
#[test]
fn fr_cap_004_damaged_headers_do_not_stop_the_scan() {
    let frame = jpeg(8, |encoder| encoder.set_restart_interval(7));
    let headers = Headers::read(&frame).expect("headers").data;
    for at in 0..headers {
        for value in [0, 1, 0x11, 0x7F, 0xFF] {
            let mut damaged = frame.clone();
            damaged[at] = value;
            let _ = image_data(&damaged);
            let _ = image_data(&damaged[..at]);
        }
    }
    assert_eq!(
        markers(&frame, headers).last().map(|(_, marker)| marker),
        Some(EOI)
    );
}
