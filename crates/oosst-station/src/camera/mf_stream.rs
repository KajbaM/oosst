//! The pure stream model of the Media Foundation camera adapter
//! (windows-support design 3 and 4, ADR-019).
//!
//! The functions here make no Windows call, so the Linux tests cover them:
//! - the native media types to the modes report of the V4L2 adapter, and
//!   the native type of a saved mode (FR-CAP-002, FR-CAP-004);
//! - the row stride of a frame (FR-CAP-004);
//! - the driver drops from the stream ticks and the time gaps, against the
//!   measured frame period (FR-CAP-003);
//! - the error texts of the device errors (FR-CAP-008, A10).

use super::mf_model::{fourcc_of_subtype, unpack_pair};
use super::CameraModeSetting;
use serde_json::{json, Value};

/// One native media type of the first video stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeType {
    /// The video subtype GUID (`MF_MT_SUBTYPE`) as a `u128`.
    pub subtype: u128,
    pub width: u32,
    pub height: u32,
    /// The frame interval (numerator, denominator) in seconds: the inverse
    /// of `MF_MT_FRAME_RATE`.
    pub interval: (u32, u32),
}

impl NativeType {
    /// The native type from the packed `MF_MT_FRAME_SIZE` and
    /// `MF_MT_FRAME_RATE` values. `None`: a size or a rate is zero.
    pub fn from_attributes(subtype: u128, frame_size: u64, frame_rate: u64) -> Option<Self> {
        let (width, height) = unpack_pair(frame_size);
        let (numerator, denominator) = unpack_pair(frame_rate);
        (width > 0 && height > 0 && numerator > 0 && denominator > 0).then_some(Self {
            subtype,
            width,
            height,
            interval: (denominator, numerator),
        })
    }

    /// The V4L2 FourCC, `None` when the station cannot read the subtype.
    pub fn fourcc(&self) -> Option<&'static str> {
        fourcc_of_subtype(self.subtype)
    }
}

/// The name of a subtype: its four characters when the GUID is a FourCC
/// subtype with printable characters, else the GUID text.
pub fn subtype_name(subtype: u128) -> String {
    const TAIL: u128 = 0x0000_0010_8000_00aa_0038_9b71;
    let data1 = (subtype >> 96) as u32;
    let text: String = data1.to_le_bytes().iter().map(|&b| char::from(b)).collect();
    if subtype & ((1 << 96) - 1) == TAIL && text.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
        return text;
    }
    let hex = format!("{subtype:032x}");
    format!(
        "{{{}-{}-{}-{}-{}}}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Frames per second of a frame interval.
fn fps((numerator, denominator): (u32, u32)) -> f64 {
    f64::from(denominator) / f64::from(numerator.max(1))
}

/// One frame size of a format with its frame intervals.
struct SizeRates {
    width: u32,
    height: u32,
    intervals: Vec<(u32, u32)>,
}

/// One format of the modes report with its sizes.
struct FormatSizes {
    fourcc: &'static str,
    subtype: u128,
    sizes: Vec<SizeRates>,
}

/// The modes report of a camera (`GET …/modes`) in the format of the
/// V4L2 adapter: `formats[].sizes[].frame_rates[]`. The order is the order
/// of the native types, without duplicates. A subtype that the station
/// cannot read is not a format: it is in `unsupported_subtypes`, so the
/// list shows it (A10). Implements FR-CAP-002, FR-CAP-004 (windows-support
/// design 4).
pub fn modes_report(id: &str, native: &[NativeType]) -> Value {
    let mut formats: Vec<FormatSizes> = Vec::new();
    let mut unsupported: Vec<String> = Vec::new();
    for item in native {
        let Some(fourcc) = item.fourcc() else {
            let name = subtype_name(item.subtype);
            if !unsupported.contains(&name) {
                unsupported.push(name);
            }
            continue;
        };
        let format = match formats.iter().position(|format| format.fourcc == fourcc) {
            Some(index) => index,
            None => {
                formats.push(FormatSizes {
                    fourcc,
                    subtype: item.subtype,
                    sizes: Vec::new(),
                });
                formats.len() - 1
            }
        };
        let sizes = &mut formats[format].sizes;
        let size = match sizes
            .iter()
            .position(|size| (size.width, size.height) == (item.width, item.height))
        {
            Some(index) => index,
            None => {
                sizes.push(SizeRates {
                    width: item.width,
                    height: item.height,
                    intervals: Vec::new(),
                });
                sizes.len() - 1
            }
        };
        let size = &mut sizes[size];
        if !size
            .intervals
            .iter()
            .any(|interval| same_interval(*interval, item.interval))
        {
            size.intervals.push(item.interval);
        }
    }
    let formats: Vec<Value> = formats
        .into_iter()
        .map(|format| {
            let sizes: Vec<Value> = format
                .sizes
                .into_iter()
                .map(|size| {
                    let rates: Vec<Value> = size
                        .intervals
                        .into_iter()
                        .map(|interval| {
                            json!({
                                "interval_numerator": interval.0,
                                "interval_denominator": interval.1,
                                "fps": fps(interval),
                            })
                        })
                        .collect();
                    json!({"width": size.width, "height": size.height, "frame_rates": rates})
                })
                .collect();
            json!({
                "fourcc": format.fourcc,
                "description": subtype_name(format.subtype),
                "sizes": sizes,
            })
        })
        .collect();
    let mut report = json!({"id": id, "formats": formats});
    if !unsupported.is_empty() {
        report["unsupported_subtypes"] = json!(unsupported);
    }
    report
}

/// True when two frame intervals are the same fraction (1/30 = 2/60).
fn same_interval(left: (u32, u32), right: (u32, u32)) -> bool {
    u64::from(left.0) * u64::from(right.1) == u64::from(right.0) * u64::from(left.1)
}

/// The index of the native type of a saved mode: the same FourCC, size
/// and frame interval. `None`: the camera does not have the mode.
/// Implements FR-CAP-002 (windows-support design 3).
pub fn find_native(native: &[NativeType], mode: &CameraModeSetting) -> Option<usize> {
    native.iter().position(|item| {
        item.fourcc() == Some(mode.fourcc.as_str())
            && (item.width, item.height) == (mode.width, mode.height)
            && same_interval(
                item.interval,
                (mode.interval_numerator, mode.interval_denominator),
            )
    })
}

/// The bytes per row of the first plane. `default_stride` is the
/// `MF_MT_DEFAULT_STRIDE` value (a signed number in a `UINT32`); a
/// positive value that holds one row wins. A negative stride (a bottom-up
/// image) does not occur for the formats of the station. Else the stride
/// is the packed row. MJPEG has no stride (0). Implements FR-CAP-004.
pub fn frame_stride(fourcc: &str, width: u32, default_stride: Option<u32>) -> u32 {
    let packed = match fourcc {
        "YUYV" | "UYVY" | "Y16 " => width.saturating_mul(2),
        "MJPG" => return 0,
        _ => width,
    };
    match default_stride.map(|stride| stride as i32) {
        Some(stride) if stride > 0 && stride.unsigned_abs() >= packed => stride.unsigned_abs(),
        _ => packed,
    }
}

/// The frames that the driver dropped between two frames: the stream
/// ticks (`MF_SOURCE_READERF_STREAMTICK`, a gap in the stream) or the time
/// gap, whichever is larger. A time gap of more than 1.5 frame periods
/// counts the missing periods. `gap_us` is `None` for the first frame.
/// Implements FR-CAP-003 (windows-support design 3).
pub fn dropped_frames(stream_ticks: u32, gap_us: Option<i64>, period_us: i64) -> u32 {
    let period = period_us.max(1);
    let by_time = match gap_us {
        Some(gap) if gap.saturating_mul(2) > period.saturating_mul(3) => {
            // The nearest number of periods, less the frame that came.
            let periods = gap.saturating_mul(2).saturating_add(period) / period.saturating_mul(2);
            u32::try_from(periods - 1).unwrap_or(u32::MAX)
        }
        _ => 0,
    };
    stream_ticks.max(by_time)
}

/// The two times of one frame, µs. They are on different clocks: the driver
/// stamp on the QPC clock, the arrival on the clock of the capture stream.
#[derive(Clone, Copy, Debug)]
pub struct FrameTimes {
    /// The driver stamp, `None` when the sample has no usable stamp.
    pub stamp_us: Option<i64>,
    /// The instant of the callback.
    pub arrival_us: i64,
}

impl FrameTimes {
    /// The time gap from the frame `last` to this frame. Both times of the
    /// difference are on one clock: the driver stamps when both frames have
    /// one, else the arrivals. A difference of two clocks would count as
    /// thousands of driver drops. Implements FR-CAP-003.
    pub fn gap_since(self, last: Self) -> i64 {
        match (self.stamp_us, last.stamp_us) {
            (Some(now), Some(last)) => now.saturating_sub(last),
            _ => self.arrival_us.saturating_sub(last.arrival_us),
        }
    }
}

/// The intervals that [`FrameIntervals`] keeps.
const RECENT_INTERVALS: usize = 5;

/// The recent frame intervals of a stream: the reference period of the
/// time-gap rule of [`dropped_frames`]. A camera with a dynamic frame rate
/// (auto exposure in low light) runs slower than the nominal rate of its
/// mode. With the nominal period, each of its frames counts as a drop. The
/// reference period is the median of the last 5 intervals, but never
/// shorter than the nominal period. After a change to a slower rate, the
/// first 3 frames count as drops. Implements FR-CAP-003 (windows-support
/// design 3).
#[derive(Debug, Default)]
pub struct FrameIntervals {
    recent: [i64; RECENT_INTERVALS],
    count: usize,
    next: usize,
}

impl FrameIntervals {
    /// The drops before a frame (see [`dropped_frames`]). Then records the
    /// time gap of the frame. `gap_us` is `None` for the first frame.
    pub fn observe(
        &mut self,
        stream_ticks: u32,
        gap_us: Option<i64>,
        nominal_period_us: i64,
    ) -> u32 {
        let dropped = dropped_frames(stream_ticks, gap_us, self.reference_us(nominal_period_us));
        if let Some(gap) = gap_us.filter(|gap| *gap > 0) {
            self.recent[self.next] = gap;
            self.next = (self.next + 1) % RECENT_INTERVALS;
            self.count = (self.count + 1).min(RECENT_INTERVALS);
        }
        dropped
    }

    /// The reference period, µs: the median of the recent intervals (the
    /// upper one of an even count), at least the nominal period.
    pub fn reference_us(&self, nominal_period_us: i64) -> i64 {
        let mut recent = self.recent;
        let recent = &mut recent[..self.count];
        recent.sort_unstable();
        recent
            .get(recent.len() / 2)
            .map_or(nominal_period_us, |median| (*median).max(nominal_period_us))
    }
}

/// `E_ACCESSDENIED`: Windows privacy settings block the camera.
const E_ACCESSDENIED: u32 = 0x8007_0005;
/// `MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED`: the device is gone.
const MF_E_DEVICE_INVALIDATED: u32 = 0xc00d_3ea2;
/// `MF_E_VIDEO_RECORDING_DEVICE_PREEMPTED`: another application took the
/// device.
const MF_E_DEVICE_PREEMPTED: u32 = 0xc00d_3ea3;
/// `MF_E_HW_MFT_FAILED_START_STREAMING`: the device did not start, often
/// because another application uses it.
const MF_E_FAILED_START_STREAMING: u32 = 0xc00d_3704;
/// `HRESULT_FROM_WIN32(ERROR_DEVICE_NOT_CONNECTED)` and
/// `HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND)`: the device is gone.
const DEVICE_NOT_CONNECTED: u32 = 0x8007_048f;
const FILE_NOT_FOUND: u32 = 0x8007_0002;

/// The error text of a failed Media Foundation call. `context` tells what
/// the station did, for example "Could not open the camera". The texts of
/// a lost device start with "Camera disconnected", as on Linux. Implements
/// FR-CAP-008 (A10, windows-support design 3).
pub fn device_error(context: &str, code: u32, message: &str) -> String {
    match code {
        E_ACCESSDENIED => "Windows blocks access to the camera. Open Settings > Privacy > Camera and allow desktop apps to use the camera.".to_owned(),
        MF_E_DEVICE_INVALIDATED | DEVICE_NOT_CONNECTED | FILE_NOT_FOUND => {
            "Camera disconnected: the device is gone".to_owned()
        }
        MF_E_DEVICE_PREEMPTED | MF_E_FAILED_START_STREAMING => {
            format!("{context}: another application uses the camera ({code:#010x})")
        }
        _ => {
            let message = message.trim();
            if message.is_empty() {
                format!("{context}: error {code:#010x}")
            } else {
                format!("{context}: {message} ({code:#010x})")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mf_model::{MF_VIDEO_FORMAT_MJPG, MF_VIDEO_FORMAT_YUY2};
    use super::*;

    /// `MFVideoFormat_H264`.
    const H264: u128 = 0x3436_3248_0000_0010_8000_00aa_0038_9b71;

    fn native(subtype: u128, width: u32, height: u32, rate: (u32, u32)) -> NativeType {
        NativeType::from_attributes(
            subtype,
            (u64::from(width) << 32) | u64::from(height),
            (u64::from(rate.0) << 32) | u64::from(rate.1),
        )
        .expect("native type")
    }

    fn mode(fourcc: &str, width: u32, height: u32, interval: (u32, u32)) -> CameraModeSetting {
        CameraModeSetting {
            fourcc: fourcc.to_owned(),
            width,
            height,
            interval_numerator: interval.0,
            interval_denominator: interval.1,
        }
    }

    #[test]
    fn fr_cap_002_native_types_give_the_modes_report_of_the_v4l2_adapter() {
        let types = [
            native(MF_VIDEO_FORMAT_MJPG, 640, 480, (30, 1)),
            native(MF_VIDEO_FORMAT_MJPG, 640, 480, (15, 1)),
            native(MF_VIDEO_FORMAT_MJPG, 320, 240, (30, 1)),
            // A duplicate with another fraction of the same rate.
            native(MF_VIDEO_FORMAT_MJPG, 640, 480, (60, 2)),
            native(MF_VIDEO_FORMAT_YUY2, 640, 480, (30_000, 1_001)),
            native(H264, 1280, 720, (30, 1)),
        ];
        let report = modes_report("usb-0c46_64ab-x-index0", &types);
        assert_eq!(report["id"], "usb-0c46_64ab-x-index0");
        let formats = report["formats"].as_array().expect("formats");
        assert_eq!(formats.len(), 2);
        assert_eq!(formats[0]["fourcc"], "MJPG");
        assert_eq!(formats[0]["description"], "MJPG");
        assert_eq!(formats[1]["fourcc"], "YUYV");
        assert_eq!(formats[1]["description"], "YUY2");
        let sizes = formats[0]["sizes"].as_array().expect("sizes");
        assert_eq!(
            (sizes[0]["width"].clone(), sizes[1]["width"].clone()),
            (640.into(), 320.into())
        );
        let rates = sizes[0]["frame_rates"].as_array().expect("rates");
        assert_eq!(rates.len(), 2, "1/30 and 2/60 are one rate");
        assert_eq!(rates[0]["interval_numerator"], 1);
        assert_eq!(rates[0]["interval_denominator"], 30);
        assert_eq!(rates[0]["fps"], 30.0);
        let ntsc = &formats[1]["sizes"][0]["frame_rates"][0];
        assert_eq!(
            (
                ntsc["interval_numerator"].clone(),
                ntsc["interval_denominator"].clone()
            ),
            (1_001.into(), 30_000.into())
        );
        // A10: the subtype that the station cannot read is visible.
        assert_eq!(report["unsupported_subtypes"], json!(["H264"]));
        // The start mode rule of the V4L2 adapter reads the report.
        let chosen = super::super::mode_choice::choose(
            &report,
            &oosst_core::settings::CameraSettings::default(),
        )
        .expect("mode");
        assert_eq!(chosen, mode("MJPG", 640, 480, (1, 30)));
        assert_eq!(find_native(&types, &chosen), Some(0));
    }

    #[test]
    fn fr_cap_002_saved_mode_finds_its_native_type() {
        let types = [
            native(MF_VIDEO_FORMAT_YUY2, 640, 480, (30, 1)),
            native(MF_VIDEO_FORMAT_MJPG, 640, 480, (30, 1)),
            native(MF_VIDEO_FORMAT_MJPG, 640, 480, (120, 1)),
        ];
        assert_eq!(
            find_native(&types, &mode("MJPG", 640, 480, (1, 120))),
            Some(2)
        );
        assert_eq!(
            find_native(&types, &mode("MJPG", 640, 480, (2, 60))),
            Some(1)
        );
        assert_eq!(
            find_native(&types, &mode("YUYV", 640, 480, (1, 30))),
            Some(0)
        );
        assert_eq!(find_native(&types, &mode("MJPG", 800, 600, (1, 30))), None);
        assert_eq!(find_native(&types, &mode("GREY", 640, 480, (1, 30))), None);
        // A size or a rate of zero is not a native type.
        assert_eq!(
            NativeType::from_attributes(MF_VIDEO_FORMAT_MJPG, 640 << 32, 30 << 32 | 1),
            None
        );
        assert_eq!(
            NativeType::from_attributes(MF_VIDEO_FORMAT_MJPG, 640 << 32 | 480, 30 << 32),
            None
        );
    }

    #[test]
    fn fr_cap_004_subtype_names_are_fourcc_text_or_the_guid() {
        assert_eq!(subtype_name(MF_VIDEO_FORMAT_MJPG), "MJPG");
        assert_eq!(subtype_name(H264), "H264");
        // MFVideoFormat_RGB24 is D3DFMT 20, not printable text.
        assert_eq!(
            subtype_name(0x0000_0014_0000_0010_8000_00aa_0038_9b71),
            "{00000014-0000-0010-8000-00aa00389b71}"
        );
    }

    #[test]
    fn fr_cap_004_stride_is_the_default_stride_or_the_packed_row() {
        assert_eq!(frame_stride("YUYV", 640, None), 1_280);
        assert_eq!(frame_stride("UYVY", 640, None), 1_280);
        assert_eq!(frame_stride("Y16 ", 640, None), 1_280);
        assert_eq!(frame_stride("GREY", 640, None), 640);
        assert_eq!(frame_stride("NV12", 640, None), 640);
        assert_eq!(frame_stride("YU12", 642, None), 642);
        assert_eq!(frame_stride("MJPG", 640, Some(1_280)), 0);
        // A padded row.
        assert_eq!(frame_stride("YUYV", 640, Some(1_536)), 1_536);
        // A stride that does not hold one row, and a negative stride.
        assert_eq!(frame_stride("YUYV", 640, Some(640)), 1_280);
        assert_eq!(frame_stride("GREY", 640, Some((-640_i32) as u32)), 640);
    }

    #[test]
    fn fr_cap_003_stream_ticks_and_time_gaps_count_driver_drops() {
        let period = 10_000;
        assert_eq!(dropped_frames(0, None, period), 0);
        assert_eq!(dropped_frames(0, Some(10_000), period), 0);
        // Jitter up to 1.5 periods is not a drop.
        assert_eq!(dropped_frames(0, Some(15_000), period), 0);
        assert_eq!(dropped_frames(0, Some(15_001), period), 1);
        assert_eq!(dropped_frames(0, Some(20_000), period), 1);
        assert_eq!(dropped_frames(0, Some(31_000), period), 2);
        assert_eq!(dropped_frames(0, Some(-5_000), period), 0);
        // A stream tick and the time gap of the same drop count once.
        assert_eq!(dropped_frames(1, Some(20_000), period), 1);
        assert_eq!(dropped_frames(3, Some(10_000), period), 3);
        assert_eq!(dropped_frames(0, Some(i64::MAX), 0), u32::MAX);
    }

    #[test]
    fn fr_cap_003_a_slower_frame_rate_is_not_a_driver_drop() {
        let nominal = 33_333;
        let mut intervals = FrameIntervals::default();
        assert_eq!(intervals.observe(0, None, nominal), 0);
        // A steady stream at the nominal rate; one lost frame counts.
        for _ in 0..10 {
            assert_eq!(intervals.observe(0, Some(33_300), nominal), 0);
        }
        assert_eq!(intervals.observe(0, Some(66_700), nominal), 1);
        for _ in 0..5 {
            assert_eq!(intervals.observe(0, Some(33_300), nominal), 0);
        }
        assert_eq!(intervals.reference_us(nominal), 33_333);
        // Auto exposure halves the rate (dynamic frame rate): the first 3
        // frames count, then the reference period follows the rate.
        let drops: u32 = (0..100)
            .map(|_| intervals.observe(0, Some(66_700), nominal))
            .sum();
        assert_eq!(drops, 3);
        assert_eq!(intervals.reference_us(nominal), 66_700);
        // At the slower rate, a lost frame still counts.
        assert_eq!(intervals.observe(0, Some(133_400), nominal), 1);
        assert_eq!(intervals.observe(0, Some(66_700), nominal), 0);
        // Back to the nominal rate: no drop, and the median follows.
        let drops: u32 = (0..10)
            .map(|_| intervals.observe(0, Some(33_300), nominal))
            .sum();
        assert_eq!(drops, 0);
        assert_eq!(intervals.reference_us(nominal), 33_333);
        // A stream tick counts at all rates; a negative gap is not kept.
        assert_eq!(intervals.observe(2, Some(-5), nominal), 2);
        assert_eq!(intervals.reference_us(nominal), 33_333);
    }

    #[test]
    fn fr_cap_003_a_frame_without_a_driver_stamp_is_no_loss() {
        // The QPC clock started with the computer, 5 h before the stream.
        let boot = 18_000_000_000;
        let frame = |index: i64, stamped: bool| FrameTimes {
            stamp_us: stamped.then_some(boot + index * 33_333),
            arrival_us: index * 33_333 + 2_000,
        };
        let mut intervals = FrameIntervals::default();
        let mut last = frame(0, true);
        // The frames 5, 6 and 9 have no stamp.
        for index in 1..20 {
            let now = frame(index, ![5, 6, 9].contains(&index));
            let gap = now.gap_since(last);
            assert_eq!(gap, 33_333, "frame {index}");
            assert_eq!(intervals.observe(0, Some(gap), 33_333), 0);
            last = now;
        }
        // Two lost frames before a frame without a stamp still count.
        let gap = frame(22, false).gap_since(last);
        assert_eq!(intervals.observe(0, Some(gap), 33_333), 2);
        // The stamps win: a late callback is no gap.
        let late = FrameTimes {
            arrival_us: 20 * 33_333 + 90_000,
            ..frame(20, true)
        };
        assert_eq!(late.gap_since(last), 33_333);
    }

    #[test]
    fn fr_cap_008_device_errors_have_clear_texts() {
        let lost = device_error("Camera capture stopped", 0xc00d_3ea2, "x");
        assert!(lost.starts_with("Camera disconnected"), "{lost}");
        assert!(device_error("Open", 0x8007_048f, "").starts_with("Camera disconnected"));
        assert!(device_error("Open", 0x8007_0005, "").contains("Privacy > Camera"));
        assert_eq!(
            device_error(
                "Could not start the camera",
                0xc00d_3704,
                "Hardware MFT failed"
            ),
            "Could not start the camera: another application uses the camera (0xc00d3704)"
        );
        assert_eq!(
            device_error(
                "Could not open the camera",
                0x8000_4005,
                " Unspecified error\r\n"
            ),
            "Could not open the camera: Unspecified error (0x80004005)"
        );
        assert_eq!(
            device_error("Could not open the camera", 0x8000_4005, ""),
            "Could not open the camera: error 0x80004005"
        );
    }
}
