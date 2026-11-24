//! Golden dataset files (FR-DATA-009, docs/19 §3.1): the FLAC audio and the
//! zstd frame stream. The record codec and the types are in
//! `oosst_core::dataset`; this module does the file work only, never on a
//! capture or audio thread (A4).

// `record-raw` and `replay` (m6-golden-datasets slices 2 and 3) call these
// functions; until then only the tests use them.
#![cfg_attr(not(test), allow(dead_code))]

use flacenc::component::BitRepr;
use flacenc::error::Verify;
use std::path::Path;

/// Bits per FLAC sample.
const BITS: usize = 16;

/// Writes mono samples in [-1, 1] as 16-bit FLAC. A sample outside the range
/// is clipped.
pub fn write_flac(path: &Path, samples: &[f32], rate: u32) -> Result<(), String> {
    let scaled: Vec<i32> = samples
        .iter()
        .map(|sample| {
            let value = if sample.is_finite() { *sample } else { 0.0 };
            (f64::from(value.clamp(-1.0, 1.0)) * f64::from(i16::MAX)).round() as i32
        })
        .collect();
    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|(_, error)| format!("FLAC encoder settings: {error:?}"))?;
    let source = flacenc::source::MemSource::from_samples(&scaled, 1, BITS, rate as usize);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|error| format!("FLAC encoding: {error:?}"))?;
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream
        .write(&mut sink)
        .map_err(|error| format!("FLAC writing: {error:?}"))?;
    std::fs::write(path, sink.as_slice()).map_err(|error| format!("{}: {error}", path.display()))
}

/// Reads a mono FLAC file as samples in [-1, 1] and its sample rate.
pub fn read_flac(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let mut reader =
        claxon::FlacReader::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let info = reader.streaminfo();
    if info.channels != 1 {
        return Err(format!(
            "{}: {} channels, expected 1",
            path.display(),
            info.channels
        ));
    }
    let scale = f64::from(1_u32 << (info.bits_per_sample - 1));
    let samples = reader
        .samples()
        .map(|sample| {
            sample
                .map(|value| (f64::from(value) / scale) as f32)
                .map_err(|error| format!("{}: {error}", path.display()))
        })
        .collect::<Result<Vec<f32>, String>>()?;
    Ok((samples, info.sample_rate))
}

/// Writes the frame records as one zstd stream.
pub fn write_frames(
    path: &Path,
    records: &[oosst_core::dataset::FrameRecord],
) -> Result<(), String> {
    let mut raw = Vec::new();
    for record in records {
        oosst_core::dataset::encode(record, &mut raw);
    }
    let packed = zstd::bulk::compress(&raw, 3).map_err(|error| format!("zstd: {error}"))?;
    std::fs::write(path, packed).map_err(|error| format!("{}: {error}", path.display()))
}

/// Reads every frame record of a zstd stream.
pub fn read_frames(path: &Path) -> Result<Vec<oosst_core::dataset::FrameRecord>, String> {
    let file = std::fs::File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let raw =
        zstd::stream::decode_all(file).map_err(|error| format!("{}: {error}", path.display()))?;
    oosst_core::dataset::decode_all(&raw).map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use oosst_core::dataset::{FrameFormat, FrameRecord};

    fn folder() -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("oosst-dataset-io-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&folder).expect("folder");
        folder
    }

    #[test]
    fn fr_data_009_flac_round_trip_at_48_khz() {
        let folder = folder();
        let path = folder.join("audio.flac");
        // 0.25 s of a 1 kHz tone at -6 dBFS, then a click at full scale.
        let mut samples: Vec<f32> = (0..12_000)
            .map(|n| {
                0.5 * libm::sin(2.0 * core::f64::consts::PI * 1000.0 * n as f64 / 48_000.0) as f32
            })
            .collect();
        samples.extend([1.0, -1.0, 2.0, f32::NAN]);
        write_flac(&path, &samples, 48_000).expect("write");
        let (read, rate) = read_flac(&path).expect("read");
        assert_eq!(rate, 48_000);
        assert_eq!(read.len(), samples.len());
        for (a, b) in samples.iter().zip(&read).take(12_000) {
            assert!((a - b).abs() <= 1.0 / 32_767.0, "{a} vs {b}");
        }
        // Clipped to the range; a non-finite sample becomes silence.
        assert!((read[12_000] - 32_767.0 / 32_768.0).abs() < 1e-6);
        assert!((read[12_002] - read[12_000]).abs() < 1e-6);
        assert_eq!(read[12_003], 0.0);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn fr_data_009_frame_stream_round_trip() {
        let folder = folder();
        let path = folder.join("frames.raw.zst");
        let records: Vec<FrameRecord> = (0..5)
            .map(|seq| FrameRecord {
                t_us: seq * 10_000,
                seq: seq as u64,
                width: 8,
                height: 4,
                format: FrameFormat::Grey8,
                exposure_us: 1500,
                bytes: vec![seq as u8; 32],
            })
            .collect();
        write_frames(&path, &records).expect("write");
        assert_eq!(read_frames(&path).expect("read"), records);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
