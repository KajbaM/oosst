//! USB bandwidth in the camera mode list and in stream errors (FR-CAP-002,
//! docs/13 §7.1). The rules are in `oosst_core::devices::bandwidth`.

use super::CameraModeSetting;
use oosst_core::devices::bandwidth::{
    check, suggest_lower_mode, suggest_slower_mode, BandwidthLevel, ModeOption,
};
use serde::Serialize;
use serde_json::{json, Value};

/// Frames per second of a frame interval.
pub fn mode_fps(mode: &CameraModeSetting) -> f64 {
    f64::from(mode.interval_denominator) / f64::from(mode.interval_numerator.max(1))
}

/// True when both modes have the same format and size, and frame rates
/// within 1 %. A driver can round the frame interval.
pub fn same_mode(a: &CameraModeSetting, b: &CameraModeSetting) -> bool {
    let (left, right) = (mode_fps(a), mode_fps(b));
    a.fourcc == b.fourcc
        && (a.width, a.height) == (b.width, b.height)
        && (left - right).abs() <= 0.01 * left.max(right)
}

/// Every discrete mode of a modes document (`GET …/modes`).
fn mode_list(modes: &Value) -> Vec<CameraModeSetting> {
    let mut list = Vec::new();
    for format in modes["formats"].as_array().into_iter().flatten() {
        let fourcc = format["fourcc"].as_str().unwrap_or_default();
        for size in format["sizes"].as_array().into_iter().flatten() {
            for rate in size["frame_rates"].as_array().into_iter().flatten() {
                let number = |value: &Value| value.as_u64().and_then(|n| u32::try_from(n).ok());
                if let (Some(width), Some(height), Some(numerator), Some(denominator)) = (
                    number(&size["width"]),
                    number(&size["height"]),
                    number(&rate["interval_numerator"]),
                    number(&rate["interval_denominator"]),
                ) {
                    list.push(CameraModeSetting {
                        fourcc: fourcc.to_owned(),
                        width,
                        height,
                        interval_numerator: numerator,
                        interval_denominator: denominator,
                    });
                }
            }
        }
    }
    list
}

fn option(mode: &CameraModeSetting) -> ModeOption {
    ModeOption {
        fourcc: mode.fourcc.clone(),
        width: mode.width,
        height: mode.height,
        fps: mode_fps(mode),
    }
}

/// The best lower mode when `mode` does not fit the USB budget.
pub fn suggestion(
    mode: &CameraModeSetting,
    modes: &Value,
    speed_mbps: Option<u32>,
) -> Option<CameraModeSetting> {
    let list = mode_list(modes);
    let options: Vec<ModeOption> = list.iter().map(option).collect();
    suggest_lower_mode(&option(mode), &options, speed_mbps.unwrap_or(0))
        .map(|index| list[index].clone())
}

/// A short text of a mode, for example `GREY 640×480 at 50 fps`.
pub fn describe(mode: &CameraModeSetting) -> String {
    let fps = mode_fps(mode);
    let fps = if (fps - libm::round(fps)).abs() < 0.005 {
        format!("{fps:.0}")
    } else {
        format!("{fps:.2}")
    };
    format!(
        "{} {}×{} at {fps} fps",
        mode.fourcc.trim(),
        mode.width,
        mode.height
    )
}

/// The open mode needs more than the USB link gives, so the camera cannot
/// deliver its frame rate (FR-CAP-012).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UsbLimit {
    /// The mode in use, for example `YUYV 640×480 at 100 fps`.
    pub mode: String,
    /// A mode of the camera that fits, when the station knows one.
    pub suggested: Option<String>,
}

/// The USB limit of an open mode. A driver can start the stream of such a
/// mode, and the camera then delivers fewer frames. The size of an MJPEG
/// frame is only an estimate, so MJPEG gives no limit.
pub fn usb_limit(
    mode: &CameraModeSetting,
    modes: &Value,
    speed_mbps: Option<u32>,
) -> Option<UsbLimit> {
    let level = check(
        &mode.fourcc,
        mode.width,
        mode.height,
        mode_fps(mode),
        speed_mbps.unwrap_or(0),
    )
    .level;
    let compressed = matches!(mode.fourcc.as_str(), "MJPG" | "JPEG");
    (level == BandwidthLevel::Insufficient && !compressed).then(|| UsbLimit {
        mode: describe(mode),
        suggested: suggestion(mode, modes, speed_mbps).map(|lower| describe(&lower)),
    })
}

/// The mode in use of a camera and its other modes, for the advice of the
/// camera warnings (FR-CAP-012, FR-CAP-016).
#[derive(Clone, Debug)]
pub struct OpenMode {
    mode: CameraModeSetting,
    others: Vec<CameraModeSetting>,
    /// The mode needs more than the USB link gives.
    pub usb_limit: Option<UsbLimit>,
}

impl OpenMode {
    pub fn new(mode: &CameraModeSetting, modes: &Value, speed_mbps: Option<u32>) -> Self {
        Self {
            mode: mode.clone(),
            others: mode_list(modes),
            usb_limit: usb_limit(mode, modes, speed_mbps),
        }
    }

    /// The mode for a computer that drops `dropped_pct` percent of the
    /// frames. `delivered_fps` is the measured rate of the camera, if known.
    pub fn slower(&self, delivered_fps: Option<f64>, dropped_pct: f64) -> Option<String> {
        let delivered = delivered_fps.unwrap_or_else(|| mode_fps(&self.mode));
        let processed = delivered * (1.0 - dropped_pct / 100.0);
        let options: Vec<ModeOption> = self.others.iter().map(option).collect();
        suggest_slower_mode(&option(&self.mode), &options, processed)
            .map(|index| describe(&self.others[index]))
    }
}

fn mb_s(bytes_per_s: Option<f64>) -> Value {
    bytes_per_s.map_or(Value::Null, |bytes| json!(libm::round(bytes / 1e4) / 100.0))
}

/// The bandwidth check of one mode as JSON: `estimate_mb_s`,
/// `budget_mb_s`, `level` and, when the mode does not fit, `suggested`.
pub fn mode_bandwidth(mode: &CameraModeSetting, modes: &Value, speed_mbps: Option<u32>) -> Value {
    let result = check(
        &mode.fourcc,
        mode.width,
        mode.height,
        mode_fps(mode),
        speed_mbps.unwrap_or(0),
    );
    let suggested = matches!(
        result.level,
        BandwidthLevel::Tight | BandwidthLevel::Insufficient
    )
    .then(|| suggestion(mode, modes, speed_mbps))
    .flatten();
    json!({
        "estimate_mb_s": mb_s(result.estimate_bytes_per_s),
        "budget_mb_s": mb_s(result.budget_bytes_per_s),
        "level": result.level,
        "suggested": suggested,
    })
}

/// Adds `usb` (link speed and budget) and a `bandwidth` object to every
/// frame rate of a modes document.
pub fn annotate_modes(mut modes: Value, speed_mbps: Option<u32>) -> Value {
    let reference = modes.clone();
    let budget = speed_mbps.and_then(oosst_core::devices::bandwidth::usb_budget_bytes_per_s);
    modes["usb"] = json!({
        "speed_mbps": speed_mbps,
        "budget_mb_s": mb_s(budget),
    });
    for format in modes["formats"].as_array_mut().into_iter().flatten() {
        let fourcc = format["fourcc"].as_str().unwrap_or_default().to_owned();
        for size in format["sizes"].as_array_mut().into_iter().flatten() {
            let (width, height) = (
                size["width"].as_u64().unwrap_or(0) as u32,
                size["height"].as_u64().unwrap_or(0) as u32,
            );
            for rate in size["frame_rates"].as_array_mut().into_iter().flatten() {
                let mode = CameraModeSetting {
                    fourcc: fourcc.clone(),
                    width,
                    height,
                    interval_numerator: rate["interval_numerator"].as_u64().unwrap_or(1) as u32,
                    interval_denominator: rate["interval_denominator"].as_u64().unwrap_or(0) as u32,
                };
                rate["bandwidth"] = mode_bandwidth(&mode, &reference, speed_mbps);
            }
        }
    }
    modes
}

/// The error text when the driver refuses to start the stream for lack of
/// USB bandwidth (`ENOSPC`), with the suggested lower mode (FR-CAP-002).
pub fn insufficient_message(
    mode: &CameraModeSetting,
    modes: &Value,
    speed_mbps: Option<u32>,
) -> String {
    let result = check(
        &mode.fourcc,
        mode.width,
        mode.height,
        mode_fps(mode),
        speed_mbps.unwrap_or(0),
    );
    let mut message = format!("Not enough USB bandwidth for {}", describe(mode));
    if let (Some(estimate), Some(budget)) = (result.estimate_bytes_per_s, result.budget_bytes_per_s)
    {
        message.push_str(&format!(
            " (about {:.1} MB/s needed, {:.1} MB/s available on this USB link)",
            estimate / 1e6,
            budget / 1e6
        ));
    }
    message.push('.');
    match suggestion(mode, modes, speed_mbps) {
        Some(lower) => message.push_str(&format!(" Select a lower mode: {}.", describe(&lower))),
        None => message.push_str(
            " Select a lower mode, use MJPEG, or connect the camera to its own USB port.",
        ),
    }
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modes() -> Value {
        json!({"id": "cam", "formats": [{
            "fourcc": "GREY", "description": "Greyscale",
            "sizes": [{"width": 640, "height": 480, "frame_rates": [
                {"interval_numerator": 1, "interval_denominator": 100, "fps": 100.0},
                {"interval_numerator": 1, "interval_denominator": 50, "fps": 50.0},
            ]}],
        }]})
    }

    fn grey(fps: u32) -> CameraModeSetting {
        CameraModeSetting {
            fourcc: "GREY".to_owned(),
            width: 640,
            height: 480,
            interval_numerator: 1,
            interval_denominator: fps,
        }
    }

    #[test]
    fn fr_cap_002_modes_carry_the_estimate_level_and_suggestion() {
        let annotated = annotate_modes(modes(), Some(480));
        assert_eq!(annotated["usb"]["speed_mbps"], 480);
        assert_eq!(annotated["usb"]["budget_mb_s"], 24.58);
        let rates = &annotated["formats"][0]["sizes"][0]["frame_rates"];
        assert_eq!(rates[0]["bandwidth"]["estimate_mb_s"], 30.72);
        assert_eq!(rates[0]["bandwidth"]["level"], "insufficient");
        assert_eq!(
            rates[0]["bandwidth"]["suggested"]["interval_denominator"],
            50
        );
        assert_eq!(rates[1]["bandwidth"]["level"], "ok");
        assert!(rates[1]["bandwidth"]["suggested"].is_null());
        let unknown = annotate_modes(modes(), None);
        assert_eq!(
            unknown["formats"][0]["sizes"][0]["frame_rates"][0]["bandwidth"]["level"],
            "unknown"
        );
    }

    #[test]
    fn fr_cap_012_usb_limit_names_the_mode_and_a_mode_that_fits() {
        let limit = usb_limit(&grey(100), &modes(), Some(480)).expect("limit");
        assert_eq!(limit.mode, "GREY 640×480 at 100 fps");
        assert_eq!(limit.suggested.as_deref(), Some("GREY 640×480 at 50 fps"));
        // Without the mode list, there is no suggestion.
        let limit = usb_limit(&grey(100), &Value::Null, Some(480)).expect("limit");
        assert_eq!(limit.suggested, None);
        assert_eq!(usb_limit(&grey(50), &modes(), Some(480)), None);
        assert_eq!(usb_limit(&grey(100), &modes(), Some(5000)), None);
        assert_eq!(usb_limit(&grey(100), &modes(), None), None);
        let mjpeg = CameraModeSetting {
            fourcc: "MJPG".to_owned(),
            width: 1920,
            height: 1080,
            ..grey(60)
        };
        assert_eq!(usb_limit(&mjpeg, &modes(), Some(480)), None);
    }

    #[test]
    fn fr_cap_002_bandwidth_error_names_the_lower_mode() {
        let message = insufficient_message(&grey(100), &modes(), Some(480));
        assert_eq!(
            message,
            "Not enough USB bandwidth for GREY 640×480 at 100 fps (about 30.7 MB/s needed, \
             24.6 MB/s available on this USB link). Select a lower mode: GREY 640×480 at 50 fps."
        );
        let without = insufficient_message(&grey(100), &modes(), None);
        assert!(without.ends_with("connect the camera to its own USB port."));
    }

    /// FR-CAP-016 "A mode that fits": the performance document names the
    /// highest rate of the same format and size that the computer processes.
    #[test]
    fn fr_cap_016_the_warning_names_a_mode_that_the_computer_can_process() {
        let store = super::super::CameraSettingsStore::with_settings(Default::default());
        let counters = store.start_performance("cam");
        let overload = |pct: f64, warn: bool| {
            let check = oosst_core::devices::damage::DamageCheck {
                frames: 500,
                damaged: 200,
                pct,
                warn,
            };
            counters.overload.store(Some(std::sync::Arc::new(check)));
            store.performance_for("cam").expect("performance")["overload"].clone()
        };
        assert!(overload(40.0, true)["suggested"].is_null(), "no mode list");
        store.note_mode_limits("cam", OpenMode::new(&grey(100), &modes(), Some(5000)));
        assert_eq!(overload(40.0, true)["suggested"], "GREY 640×480 at 50 fps");
        assert!(overload(60.0, true)["suggested"].is_null(), "no rate fits");
        assert!(overload(1.0, false)["suggested"].is_null(), "no warning");
        counters.overload.store(None);
        let performance = store.performance_for("cam").expect("performance");
        assert!(performance["overload"].is_null());

        // The camera delivers fewer frames than its mode tells.
        let open = OpenMode::new(&grey(100), &modes(), None);
        assert_eq!(open.slower(Some(60.0), 10.0), None);
        assert!(open.slower(Some(100.0), 10.0).is_some());
    }
}
