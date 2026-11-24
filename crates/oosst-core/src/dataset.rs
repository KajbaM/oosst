//! Golden dataset format (FR-DATA-009, docs/19 §3.1). Pure codec and
//! types: the station does the file and zstd work.
//!
//! `frames.raw.zst` is a zstd stream of little-endian records:
//! `{i64 t_us, u64 seq, u32 w, u32 h, u8 fmt, u32 exposure_us, u32 len,
//! u8[len] bytes}`. `fmt`: 0 GREY8, 1 Y16, 2 YUYV, 3 UYVY, 4 NV12, 5 I420,
//! 6 MJPEG (bytes as captured).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// `manifest.json` schema id (A12).
pub const MANIFEST_SCHEMA: &str = "oosst.dataset.v1";
/// `expected.json` schema id (A12).
pub const EXPECTED_SCHEMA: &str = "oosst.expected.v1";
/// Size of a record header in bytes.
pub const HEADER_LEN: usize = 8 + 8 + 4 + 4 + 1 + 4 + 4;
/// The largest frame a record may hold (a 4K Y16 frame is 16.6 MB).
pub const MAX_FRAME_LEN: u32 = 64 * 1024 * 1024;

/// The pixel format codes of docs/19 §3.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameFormat {
    Grey8,
    Y16,
    Yuyv,
    Uyvy,
    Nv12,
    I420,
    Mjpeg,
}

impl FrameFormat {
    pub fn code(self) -> u8 {
        match self {
            Self::Grey8 => 0,
            Self::Y16 => 1,
            Self::Yuyv => 2,
            Self::Uyvy => 3,
            Self::Nv12 => 4,
            Self::I420 => 5,
            Self::Mjpeg => 6,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Grey8,
            1 => Self::Y16,
            2 => Self::Yuyv,
            3 => Self::Uyvy,
            4 => Self::Nv12,
            5 => Self::I420,
            6 => Self::Mjpeg,
            _ => return None,
        })
    }

    /// The format of a V4L2 fourcc, as the station names it.
    pub fn from_fourcc(fourcc: &str) -> Option<Self> {
        Some(match fourcc {
            "GREY" | "Y800" => Self::Grey8,
            "Y16 " | "Y16" => Self::Y16,
            "YUYV" => Self::Yuyv,
            "UYVY" => Self::Uyvy,
            "NV12" => Self::Nv12,
            "YU12" | "I420" => Self::I420,
            "MJPG" => Self::Mjpeg,
            _ => return None,
        })
    }
}

/// One frame record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameRecord {
    /// Mid-exposure time on the session clock, µs (A7).
    pub t_us: i64,
    pub seq: u64,
    pub width: u32,
    pub height: u32,
    pub format: FrameFormat,
    /// 0 when the exposure time is not known.
    pub exposure_us: u32,
    pub bytes: Vec<u8>,
}

/// Why a record cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordError {
    Truncated(usize),
    Format(u8),
    TooLarge(u32),
}

impl std::fmt::Display for RecordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated(at) => write!(f, "the record is cut off after {at} bytes"),
            Self::Format(code) => write!(f, "unknown frame format code {code}"),
            Self::TooLarge(len) => write!(f, "frame of {len} bytes is larger than the limit"),
        }
    }
}

impl std::error::Error for RecordError {}

/// Appends the record to `out`.
pub fn encode(record: &FrameRecord, out: &mut Vec<u8>) {
    out.extend_from_slice(&record.t_us.to_le_bytes());
    out.extend_from_slice(&record.seq.to_le_bytes());
    out.extend_from_slice(&record.width.to_le_bytes());
    out.extend_from_slice(&record.height.to_le_bytes());
    out.push(record.format.code());
    out.extend_from_slice(&record.exposure_us.to_le_bytes());
    let len = u32::try_from(record.bytes.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&record.bytes);
}

fn array<const N: usize>(bytes: &[u8], at: usize) -> [u8; N] {
    let mut out = [0; N];
    out.copy_from_slice(&bytes[at..at + N]);
    out
}

/// Reads the record at the start of `bytes`. Returns the record and the
/// number of bytes it used, or `Ok(None)` for an empty input.
pub fn decode(bytes: &[u8]) -> Result<Option<(FrameRecord, usize)>, RecordError> {
    if bytes.is_empty() {
        return Ok(None);
    }
    if bytes.len() < HEADER_LEN {
        return Err(RecordError::Truncated(bytes.len()));
    }
    let len = u32::from_le_bytes(array(bytes, 29));
    if len > MAX_FRAME_LEN {
        return Err(RecordError::TooLarge(len));
    }
    let end = HEADER_LEN + len as usize;
    if bytes.len() < end {
        return Err(RecordError::Truncated(bytes.len()));
    }
    let code = bytes[24];
    let format = FrameFormat::from_code(code).ok_or(RecordError::Format(code))?;
    Ok(Some((
        FrameRecord {
            t_us: i64::from_le_bytes(array(bytes, 0)),
            seq: u64::from_le_bytes(array(bytes, 8)),
            width: u32::from_le_bytes(array(bytes, 16)),
            height: u32::from_le_bytes(array(bytes, 20)),
            format,
            exposure_us: u32::from_le_bytes(array(bytes, 25)),
            bytes: bytes[HEADER_LEN..end].to_vec(),
        },
        end,
    )))
}

/// Every record of a decompressed `frames.raw` stream, in order.
pub fn decode_all(mut bytes: &[u8]) -> Result<Vec<FrameRecord>, RecordError> {
    let mut out = Vec::new();
    let mut offset = 0;
    while let Some((record, used)) = decode(bytes).map_err(|error| match error {
        RecordError::Truncated(_) => RecordError::Truncated(offset + bytes.len()),
        other => other,
    })? {
        out.push(record);
        offset += used;
        bytes = &bytes[used..];
    }
    Ok(out)
}

/// `manifest.json` (docs/19 §3.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: String,
    /// Station and core versions of the recording.
    pub station_version: String,
    pub core_version: String,
    pub created_utc: String,
    pub duration_s: f64,
    /// Camera identity, mode and controls as the station reports them.
    pub camera: Value,
    /// Microphone identity and sample rate.
    pub audio: Value,
    pub target_id: String,
    /// Calibration version parameters of the equipment and target, or null.
    pub calibration: Value,
    /// Audio file name in the folder (`audio.flac`, or `audio.wav`).
    pub audio_file: String,
    pub audio_rate: u32,
    /// Session time of the first audio sample, µs.
    pub audio_start_us: i64,
    pub frames: u64,
    /// Frames and audio periods lost by the recorder (A10).
    pub dropped_frames: u64,
    pub dropped_audio_periods: u64,
    /// False when the recorder lost data.
    pub complete: bool,
    /// The scenario of a synthetic recording, or null.
    pub scenario: Value,
    pub notes: String,
    pub licence: String,
}

/// Tolerances of docs/19 §3.3.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tolerances {
    pub shot_time_us: i64,
    pub position_mm: f64,
}

impl Tolerances {
    /// Synthetic data: ±0.5 ms and ±0.05 mm.
    pub fn synthetic() -> Self {
        Self {
            shot_time_us: 500,
            position_mm: 0.05,
        }
    }

    /// Real data (regression only): ±0.5 ms and ±0.1 mm.
    pub fn real() -> Self {
        Self {
            shot_time_us: 500,
            position_mm: 0.1,
        }
    }
}

/// One expected shot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExpectedShot {
    pub t_us: i64,
    pub x_mm: f64,
    pub y_mm: f64,
    pub score_tenths: u16,
}

/// One expected sound decision.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExpectedSound {
    pub t_us: i64,
    pub accepted: bool,
    pub reason: Option<String>,
}

/// `expected.json` (docs/19 §3.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Expected {
    pub schema: String,
    pub core_version: String,
    pub shots: Vec<ExpectedShot>,
    pub sound_events: Vec<ExpectedSound>,
    pub episodes: u32,
    pub tolerances: Tolerances,
}

/// True when the score changes inside ±`tolerance_mm` of the distance of
/// (x, y) from the centre (docs/19 §3.3 "not on a 0.1 boundary").
pub fn near_boundary(target: &crate::Target, x_mm: f64, y_mm: f64, tolerance_mm: f64) -> bool {
    let r = libm::hypot(x_mm, y_mm);
    let (ux, uy) = if r > 0.0 {
        (x_mm / r, y_mm / r)
    } else {
        (1.0, 0.0)
    };
    let score_at = |radius: f64| {
        crate::score_shot(
            target,
            ux * radius,
            uy * radius,
            target.default_projectile_diameter_mm,
        )
        .map(|score| score.score_tenths)
        .ok()
    };
    score_at((r - tolerance_mm).max(0.0)) != score_at(r + tolerance_mm)
}

/// The differences of a replay against `expected.json` (docs/19 §3.3):
/// the same shot count; each shot within the time and position
/// tolerances of `expected`; the score exact unless the expected position
/// is within the position tolerance of a 0.1 boundary (then ±1 tenth);
/// and the same sound decisions in order. An empty list passes.
pub fn compare(
    expected: &Expected,
    actual: &Expected,
    target: Option<&crate::Target>,
) -> Vec<String> {
    let tolerance = &expected.tolerances;
    let mut out = Vec::new();
    if expected.shots.len() != actual.shots.len() {
        out.push(format!(
            "{} shots where {} are expected",
            actual.shots.len(),
            expected.shots.len()
        ));
    }
    for (index, (want, got)) in expected.shots.iter().zip(&actual.shots).enumerate() {
        let number = index + 1;
        let dt = (got.t_us - want.t_us).abs();
        if dt > tolerance.shot_time_us {
            out.push(format!("shot {number}: time differs by {dt} µs"));
        }
        let distance = libm::hypot(got.x_mm - want.x_mm, got.y_mm - want.y_mm);
        // A NaN position (no aim point) is a difference too.
        if distance.is_nan() || distance > tolerance.position_mm {
            out.push(format!(
                "shot {number}: position differs by {distance:.4} mm"
            ));
        }
        let boundary = target.is_some_and(|target| {
            near_boundary(target, want.x_mm, want.y_mm, tolerance.position_mm)
        });
        let score_diff = (i32::from(got.score_tenths) - i32::from(want.score_tenths)).abs();
        if score_diff > i32::from(boundary) {
            out.push(format!(
                "shot {number}: score {} where {} is expected",
                got.score_tenths, want.score_tenths
            ));
        }
    }
    let decisions = |events: &[ExpectedSound]| -> Vec<(bool, Option<String>)> {
        events
            .iter()
            .map(|event| (event.accepted, event.reason.clone()))
            .collect()
    };
    if decisions(&expected.sound_events) != decisions(&actual.sound_events) {
        out.push(format!(
            "sound decisions {:?} where {:?} are expected",
            decisions(&actual.sound_events),
            decisions(&expected.sound_events)
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(seq: u64, format: FrameFormat, bytes: Vec<u8>) -> FrameRecord {
        FrameRecord {
            t_us: -5_000 + seq as i64 * 10_000,
            seq,
            width: 4,
            height: 2,
            format,
            exposure_us: 1500,
            bytes,
        }
    }

    #[test]
    fn fr_data_009_records_round_trip_in_order() {
        let records = vec![
            record(1, FrameFormat::Grey8, vec![1, 2, 3, 4, 5, 6, 7, 8]),
            record(2, FrameFormat::Mjpeg, vec![0xFF, 0xD8, 0xFF, 0xD9]),
            record(3, FrameFormat::Y16, Vec::new()),
        ];
        let mut stream = Vec::new();
        for item in &records {
            encode(item, &mut stream);
        }
        assert_eq!(stream.len(), 3 * HEADER_LEN + 8 + 4);
        // Little-endian header: t_us of the first record is -5000 + 10000.
        assert_eq!(&stream[..8], &5_000_i64.to_le_bytes());
        assert_eq!(stream[24], 0);
        assert_eq!(decode_all(&stream), Ok(records));
    }

    #[test]
    fn fr_data_009_refuses_a_cut_record_and_an_unknown_format() {
        let mut stream = Vec::new();
        encode(&record(1, FrameFormat::Nv12, vec![9; 12]), &mut stream);
        assert_eq!(
            decode_all(&stream[..stream.len() - 1]),
            Err(RecordError::Truncated(stream.len() - 1))
        );
        assert_eq!(decode(&stream[..10]), Err(RecordError::Truncated(10)));
        let mut bad = stream.clone();
        bad[24] = 7;
        assert_eq!(decode(&bad), Err(RecordError::Format(7)));
        let mut huge = stream;
        huge[29..33].copy_from_slice(&(MAX_FRAME_LEN + 1).to_le_bytes());
        assert_eq!(decode(&huge), Err(RecordError::TooLarge(MAX_FRAME_LEN + 1)));
        assert_eq!(decode(&[]), Ok(None));
    }

    #[test]
    fn fr_data_009_format_codes_and_fourccs() {
        for code in 0..=6 {
            let format = FrameFormat::from_code(code).expect("format");
            assert_eq!(format.code(), code);
        }
        assert_eq!(FrameFormat::from_code(7), None);
        assert_eq!(FrameFormat::from_fourcc("MJPG"), Some(FrameFormat::Mjpeg));
        assert_eq!(FrameFormat::from_fourcc("Y16 "), Some(FrameFormat::Y16));
        assert_eq!(FrameFormat::from_fourcc("H264"), None);
    }

    #[test]
    fn fr_data_009_expected_json_round_trip() {
        let expected = Expected {
            schema: EXPECTED_SCHEMA.to_owned(),
            core_version: crate::VERSION.to_owned(),
            shots: vec![ExpectedShot {
                t_us: 1_000_000,
                x_mm: 1.25,
                y_mm: -0.5,
                score_tenths: 106,
            }],
            sound_events: vec![ExpectedSound {
                t_us: 999_000,
                accepted: true,
                reason: None,
            }],
            episodes: 1,
            tolerances: Tolerances::synthetic(),
        };
        let text = serde_json::to_string(&expected).expect("json");
        assert_eq!(
            serde_json::from_str::<Expected>(&text).expect("parse"),
            expected
        );
        assert_eq!(Tolerances::real().position_mm, 0.1);
    }

    fn sample() -> Expected {
        Expected {
            schema: EXPECTED_SCHEMA.to_owned(),
            core_version: String::new(),
            shots: vec![ExpectedShot {
                t_us: 1_000_000,
                x_mm: 3.0,
                y_mm: 4.0,
                score_tenths: 102,
            }],
            sound_events: vec![ExpectedSound {
                t_us: 999_000,
                accepted: true,
                reason: None,
            }],
            episodes: 0,
            tolerances: Tolerances::synthetic(),
        }
    }

    #[test]
    fn fr_data_009_compare_uses_the_docs_19_tolerances() {
        let expected = sample();
        let mut actual = sample();
        actual.shots[0].t_us += 500;
        actual.shots[0].x_mm += 0.03;
        actual.sound_events[0].t_us += 20_000;
        assert!(compare(&expected, &actual, None).is_empty());
        actual.shots[0].t_us += 1;
        actual.shots[0].x_mm += 0.03;
        actual.shots[0].score_tenths = 101;
        let found = compare(&expected, &actual, None);
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found[0].contains("time differs by 501"));
        assert!(found[1].contains("position differs"));
        assert!(found[2].contains("score 101 where 102"));
        let mut missing = sample();
        missing.shots.clear();
        missing.sound_events[0].accepted = false;
        missing.sound_events[0].reason = Some("not_aiming".to_owned());
        let found = compare(&expected, &missing, None);
        assert!(
            found[0].contains("0 shots where 1 are expected"),
            "{found:?}"
        );
        assert!(found[1].contains("sound decisions"), "{found:?}");
    }

    #[test]
    fn fr_data_009_score_may_differ_by_one_tenth_only_near_a_boundary() {
        let target = crate::Target::load(include_str!(
            "../../../oosst-spec/data/targets/issf_10m_air_pistol.json"
        ))
        .expect("target");
        // Far from a boundary at the centre: exact.
        let mut expected = sample();
        expected.shots[0].x_mm = 0.0;
        expected.shots[0].y_mm = 0.0;
        assert!(!near_boundary(&target, 0.0, 0.0, 0.05));
        let mut actual = expected.clone();
        actual.shots[0].score_tenths -= 1;
        assert_eq!(compare(&expected, &actual, Some(&target)).len(), 1);
        // On a decimal boundary: ±1 tenth passes.
        let radius = (1..2000)
            .map(|step| step as f64 * 0.01)
            .find(|&r| near_boundary(&target, r, 0.0, 0.05))
            .expect("a boundary");
        expected.shots[0].x_mm = radius;
        let mut actual = expected.clone();
        actual.shots[0].score_tenths += 1;
        assert!(compare(&expected, &actual, Some(&target)).is_empty());
    }
}
