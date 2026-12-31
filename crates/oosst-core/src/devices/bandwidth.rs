//! USB bandwidth of a camera mode (FR-CAP-002, docs/13 §7.1).
//!
//! A UVC camera streams over an isochronous USB endpoint. One endpoint can
//! move at most 3 × 1024 bytes per 125 µs microframe on USB 2.0 high
//! speed (24.576 MB/s), and 1023 bytes per 1 ms frame on USB 1.1 full
//! speed. When the mode needs more, the driver refuses to start the stream
//! (`ENOSPC`) or the camera drops frames. The estimate tells the user this
//! before the mode is applied and suggests a lower mode.
//!
//! MJPEG frames are compressed. Their size depends on the image, so the
//! estimate uses a fixed 0.5 byte per pixel (about 1:4 against YUYV,
//! docs/21 Q-CAP-2).

use serde::Serialize;

/// Assumed MJPEG size, bytes per pixel (docs/21 Q-CAP-2).
pub const MJPEG_BYTES_PER_PIXEL: f64 = 0.5;

/// Above this share of the budget the mode is marked `tight`: other
/// devices on the same bus can then cause drops.
pub const TIGHT_SHARE: f64 = 0.8;

/// Bytes per pixel of a pixel format, or `None` for an unknown format.
pub fn bytes_per_pixel(fourcc: &str) -> Option<f64> {
    match fourcc {
        "GREY" | "Y800" | "Y8  " | "BA81" | "GBRG" | "GRBG" | "RGGB" => Some(1.0),
        "Y16 " | "Y16" | "Y10 " | "Y12 " | "YUYV" | "UYVY" | "YVYU" | "VYUY" | "RGBP" => Some(2.0),
        "NV12" | "NV21" | "YU12" | "YV12" | "I420" | "M420" => Some(1.5),
        "RGB3" | "BGR3" => Some(3.0),
        "MJPG" | "JPEG" => Some(MJPEG_BYTES_PER_PIXEL),
        _ => None,
    }
}

/// Estimated stream data rate, bytes per second.
pub fn estimate_bytes_per_s(fourcc: &str, width: u32, height: u32, fps: f64) -> Option<f64> {
    if !fps.is_finite() || fps <= 0.0 {
        return None;
    }
    Some(bytes_per_pixel(fourcc)? * f64::from(width) * f64::from(height) * fps)
}

/// The isochronous budget of one endpoint at a USB link speed in Mbit/s
/// (sysfs `speed`), bytes per second. `None` when the speed is unknown or
/// the device is not on USB.
pub fn usb_budget_bytes_per_s(speed_mbps: u32) -> Option<f64> {
    match speed_mbps {
        0 => None,
        1..=12 => Some(1023.0 * 1000.0),
        13..=480 => Some(3.0 * 1024.0 * 8000.0),
        // USB 3: up to 48 KiB per 125 µs (3 bursts of 16 × 1024 bytes).
        _ => Some(3.0 * 16.0 * 1024.0 * 8000.0),
    }
}

/// How well a mode fits the USB budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BandwidthLevel {
    /// The estimate is at most [`TIGHT_SHARE`] of the budget.
    Ok,
    /// The estimate is above [`TIGHT_SHARE`] of the budget.
    Tight,
    /// The estimate is above the budget: the mode does not work.
    Insufficient,
    /// The format or the link speed is not known.
    Unknown,
}

/// The bandwidth check of one mode.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct BandwidthCheck {
    pub estimate_bytes_per_s: Option<f64>,
    pub budget_bytes_per_s: Option<f64>,
    pub level: BandwidthLevel,
}

/// Compares the estimate of a mode with the USB budget.
pub fn check(fourcc: &str, width: u32, height: u32, fps: f64, speed_mbps: u32) -> BandwidthCheck {
    let estimate = estimate_bytes_per_s(fourcc, width, height, fps);
    let budget = usb_budget_bytes_per_s(speed_mbps);
    let level = match (estimate, budget) {
        (Some(estimate), Some(budget)) if estimate > budget => BandwidthLevel::Insufficient,
        (Some(estimate), Some(budget)) if estimate > budget * TIGHT_SHARE => BandwidthLevel::Tight,
        (Some(_), Some(_)) => BandwidthLevel::Ok,
        _ => BandwidthLevel::Unknown,
    };
    BandwidthCheck {
        estimate_bytes_per_s: estimate,
        budget_bytes_per_s: budget,
        level,
    }
}

/// One mode of the camera, for [`suggest_lower_mode`].
#[derive(Clone, Debug, PartialEq)]
pub struct ModeOption {
    pub fourcc: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
}

/// The best mode that fits in [`TIGHT_SHARE`] of the budget, when the
/// current mode does not (FR-CAP-002). The order of preference:
/// 1. the same resolution (the calibration stays valid),
/// 2. the highest frame rate (tracking needs fps more than pixels),
/// 3. the most pixels,
/// 4. an uncompressed format (no MJPEG decode).
pub fn suggest_lower_mode(
    current: &ModeOption,
    modes: &[ModeOption],
    speed_mbps: u32,
) -> Option<usize> {
    let budget = usb_budget_bytes_per_s(speed_mbps)? * TIGHT_SHARE;
    let fits = |mode: &ModeOption| {
        estimate_bytes_per_s(&mode.fourcc, mode.width, mode.height, mode.fps)
            .is_some_and(|estimate| estimate <= budget)
    };
    if fits(current) {
        return None;
    }
    let key = |mode: &ModeOption| {
        (
            mode.width == current.width && mode.height == current.height,
            libm::round(mode.fps * 1000.0) as i64,
            u64::from(mode.width) * u64::from(mode.height),
            !matches!(mode.fourcc.as_str(), "MJPG" | "JPEG"),
        )
    };
    modes
        .iter()
        .enumerate()
        .filter(|(_, mode)| *mode != current && fits(mode))
        .max_by(|(left_index, left), (right_index, right)| {
            key(left).cmp(&key(right)).then(right_index.cmp(left_index))
        })
        .map(|(index, _)| index)
}

/// The largest part of the processed frame rate that a suggested mode uses.
/// The rest is for the moments with more work for each frame.
const PROCESSED_SHARE: f64 = 0.9;

/// The mode with the same format and size and the highest frame rate that a
/// computer can process, when it processes only `processed_fps` of the
/// `current` mode (FR-CAP-016). The calibration stays valid with this mode,
/// and the time for one frame stays the same.
pub fn suggest_slower_mode(
    current: &ModeOption,
    modes: &[ModeOption],
    processed_fps: f64,
) -> Option<usize> {
    let limit = processed_fps * PROCESSED_SHARE;
    modes
        .iter()
        .enumerate()
        .filter(|(_, mode)| {
            mode.fourcc == current.fourcc
                && (mode.width, mode.height) == (current.width, current.height)
                && mode.fps > 0.0
                && mode.fps < current.fps
                && mode.fps <= limit
        })
        .max_by(|(_, left), (_, right)| left.fps.total_cmp(&right.fps))
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(fourcc: &str, width: u32, height: u32, fps: f64) -> ModeOption {
        ModeOption {
            fourcc: fourcc.to_owned(),
            width,
            height,
            fps,
        }
    }

    #[test]
    fn fr_cap_002_estimates_bytes_per_second_per_format() {
        assert_eq!(
            estimate_bytes_per_s("YUYV", 640, 480, 30.0),
            Some(18_432_000.0)
        );
        assert_eq!(
            estimate_bytes_per_s("GREY", 640, 480, 100.0),
            Some(30_720_000.0)
        );
        assert_eq!(
            estimate_bytes_per_s("NV12", 640, 480, 10.0),
            Some(4_608_000.0)
        );
        assert_eq!(
            estimate_bytes_per_s("MJPG", 1280, 720, 30.0),
            Some(13_824_000.0)
        );
        assert_eq!(estimate_bytes_per_s("H264", 640, 480, 30.0), None);
        assert_eq!(estimate_bytes_per_s("YUYV", 640, 480, 0.0), None);
    }

    #[test]
    fn fr_cap_002_usb_2_budget_warns_for_uncompressed_high_rates() {
        assert_eq!(usb_budget_bytes_per_s(480), Some(24_576_000.0));
        assert_eq!(usb_budget_bytes_per_s(12), Some(1_023_000.0));
        assert_eq!(usb_budget_bytes_per_s(0), None);
        assert!(usb_budget_bytes_per_s(5000).is_some_and(|budget| budget > 300e6));
        assert_eq!(check("YUYV", 640, 480, 15.0, 480).level, BandwidthLevel::Ok);
        assert_eq!(
            check("YUYV", 800, 600, 25.0, 480).level,
            BandwidthLevel::Tight
        );
        assert_eq!(
            check("GREY", 640, 480, 100.0, 480).level,
            BandwidthLevel::Insufficient
        );
        assert_eq!(
            check("GREY", 640, 480, 100.0, 5000).level,
            BandwidthLevel::Ok
        );
        assert_eq!(
            check("YUYV", 640, 480, 30.0, 0).level,
            BandwidthLevel::Unknown
        );
    }

    #[test]
    fn fr_cap_002_suggests_the_same_resolution_at_the_highest_fitting_rate() {
        let modes = [
            mode("GREY", 1280, 720, 30.0),
            mode("GREY", 640, 480, 100.0),
            mode("GREY", 640, 480, 60.0),
            mode("GREY", 640, 480, 30.0),
            mode("MJPG", 640, 480, 100.0),
            mode("GREY", 320, 240, 120.0),
        ];
        assert_eq!(suggest_lower_mode(&modes[1], &modes, 480), Some(4));
        let uncompressed = &modes[..4];
        assert_eq!(suggest_lower_mode(&modes[1], uncompressed, 480), Some(2));
        assert_eq!(suggest_lower_mode(&modes[2], &modes, 480), None, "fits");
        assert_eq!(suggest_lower_mode(&modes[1], &modes, 0), None, "unknown");
        let nothing = [mode("YUYV", 640, 480, 30.0)];
        assert_eq!(suggest_lower_mode(&nothing[0], &nothing, 12), None);
    }

    #[test]
    fn fr_cap_016_suggests_the_highest_rate_that_the_computer_can_process() {
        let modes = [
            mode("MJPG", 640, 480, 100.0),
            mode("MJPG", 640, 480, 60.0),
            mode("MJPG", 640, 480, 50.0),
            mode("MJPG", 640, 480, 30.0),
            mode("MJPG", 320, 240, 55.0),
            mode("YUYV", 640, 480, 55.0),
        ];
        let suggest = |processed| suggest_slower_mode(&modes[0], &modes, processed);
        // 61 of 100 frames: 60 fps has no reserve.
        assert_eq!(suggest(61.0), Some(2));
        assert_eq!(suggest(67.0), Some(1));
        assert_eq!(suggest(95.0), Some(1), "never the mode in use");
        assert_eq!(suggest(34.0), Some(3));
        assert_eq!(suggest(33.0), None, "no rate fits");
        assert_eq!(suggest(f64::NAN), None);
        assert_eq!(suggest_slower_mode(&modes[0], &[], 61.0), None);
    }
}
