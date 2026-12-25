//! The start mode of a camera without a saved mode (FR-CAP-002, A3). The
//! wanted mode comes from the `camera.*` schema keys:
//! - `camera.format`: `null` picks the best format for the frame rate,
//!   GREY > MJPEG > YUYV, then the other formats;
//! - `camera.width` × `camera.height`: the nearest size the format has;
//! - `camera.fps`: `null` takes the highest rate at that size, else the
//!   nearest rate.
//!
//! Only modes that the device reports can be chosen, so a camera without a
//! 30 fps mode still opens.

use super::CameraModeSetting;
use oosst_core::settings::CameraSettings;
use serde_json::Value;

/// The format order when `camera.format` is `null`.
const FORMAT_ORDER: &[&str] = &["GREY", "MJPG", "YUYV"];

/// One mode of the device report.
#[derive(Clone, Debug, PartialEq)]
struct Mode {
    fourcc: String,
    width: u32,
    height: u32,
    numerator: u32,
    denominator: u32,
}

impl Mode {
    fn fps(&self) -> f64 {
        f64::from(self.denominator) / f64::from(self.numerator.max(1))
    }
}

fn number(value: &Value, key: &str) -> Option<u32> {
    value[key].as_u64().and_then(|v| u32::try_from(v).ok())
}

/// The modes of a `modes` report (`formats[].sizes[].frame_rates[]`).
fn modes_of(report: &Value) -> Vec<Mode> {
    let mut out = Vec::new();
    for format in report["formats"].as_array().into_iter().flatten() {
        let Some(fourcc) = format["fourcc"].as_str() else {
            continue;
        };
        for size in format["sizes"].as_array().into_iter().flatten() {
            let (Some(width), Some(height)) = (number(size, "width"), number(size, "height"))
            else {
                continue;
            };
            for rate in size["frame_rates"].as_array().into_iter().flatten() {
                if let (Some(numerator), Some(denominator)) = (
                    number(rate, "interval_numerator"),
                    number(rate, "interval_denominator"),
                ) {
                    if numerator > 0 && denominator > 0 {
                        out.push(Mode {
                            fourcc: fourcc.to_owned(),
                            width,
                            height,
                            numerator,
                            denominator,
                        });
                    }
                }
            }
        }
    }
    out
}

/// Joins the equal sizes of each format, and leaves out the equal frame
/// rates of a size. Many UVC cameras list their default size two times
/// (FR-CAP-002). The order does not change.
pub(super) fn without_repeats(mut report: Value) -> Value {
    for format in report["formats"].as_array_mut().into_iter().flatten() {
        let Some(sizes) = format.get_mut("sizes").and_then(Value::as_array_mut) else {
            continue;
        };
        let mut kept: Vec<Value> = Vec::new();
        for mut size in std::mem::take(sizes) {
            let rates = size["frame_rates"].take();
            let same = |other: &Value| {
                other["width"] == size["width"] && other["height"] == size["height"]
            };
            let index = kept.iter().position(same).unwrap_or_else(|| {
                size["frame_rates"] = Value::Array(Vec::new());
                kept.push(size);
                kept.len() - 1
            });
            let Some(known) = kept[index]["frame_rates"].as_array_mut() else {
                continue;
            };
            for rate in rates.as_array().into_iter().flatten() {
                if !known.contains(rate) {
                    known.push(rate.clone());
                }
            }
        }
        *sizes = kept;
    }
    report
}

fn format_rank(fourcc: &str) -> usize {
    FORMAT_ORDER
        .iter()
        .position(|name| *name == fourcc)
        .unwrap_or(FORMAT_ORDER.len())
}

/// True when the report has the mode.
fn has(report: &Value, mode: &CameraModeSetting) -> bool {
    modes_of(report).iter().any(|item| {
        item.fourcc == mode.fourcc
            && (item.width, item.height) == (mode.width, mode.height)
            && u64::from(item.numerator) * u64::from(mode.interval_denominator)
                == u64::from(item.denominator) * u64::from(mode.interval_numerator)
    })
}

/// The mode to open a camera with (FR-CAP-002): the first mode of `saved`
/// that the camera has, else the start mode of [`choose`]. A saved mode of
/// another camera can never open this camera.
pub fn start(
    report: &Value,
    saved: &[CameraModeSetting],
    wanted: &CameraSettings,
) -> Option<CameraModeSetting> {
    saved
        .iter()
        .find(|mode| has(report, mode))
        .cloned()
        .or_else(|| choose(report, wanted))
}

/// The mode to open, or `None` when the report has no mode.
pub fn choose(report: &Value, wanted: &CameraSettings) -> Option<CameraModeSetting> {
    let all = modes_of(report);
    // The format: the wanted one if the device has it, else the order.
    let wanted_format = wanted
        .format
        .as_deref()
        .filter(|name| all.iter().any(|mode| mode.fourcc == *name));
    let fourcc = match wanted_format {
        Some(name) => name.to_owned(),
        None => all
            .iter()
            .min_by_key(|mode| (format_rank(&mode.fourcc), mode.fourcc.clone()))?
            .fourcc
            .clone(),
    };
    let of_format: Vec<&Mode> = all.iter().filter(|mode| mode.fourcc == fourcc).collect();
    // The nearest size; a tie takes the larger size.
    let distance = |mode: &Mode| {
        u64::from(mode.width.abs_diff(wanted.width))
            + u64::from(mode.height.abs_diff(wanted.height))
    };
    let size = of_format
        .iter()
        .min_by(|a, b| {
            distance(a)
                .cmp(&distance(b))
                .then((b.width * b.height).cmp(&(a.width * a.height)))
        })
        .map(|mode| (mode.width, mode.height))?;
    let at_size = of_format
        .into_iter()
        .filter(|mode| (mode.width, mode.height) == size);
    let chosen = match wanted.fps {
        None => at_size.max_by(|a, b| a.fps().total_cmp(&b.fps()))?,
        Some(fps) => at_size.min_by(|a, b| {
            (a.fps() - fps)
                .abs()
                .total_cmp(&(b.fps() - fps).abs())
                .then(b.fps().total_cmp(&a.fps()))
        })?,
    };
    Some(CameraModeSetting {
        fourcc: chosen.fourcc.clone(),
        width: chosen.width,
        height: chosen.height,
        interval_numerator: chosen.numerator,
        interval_denominator: chosen.denominator,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rates(list: &[u32]) -> Value {
        json!(list
            .iter()
            .map(|fps| json!({"interval_numerator": 1, "interval_denominator": fps}))
            .collect::<Vec<_>>())
    }

    /// A camera like the reference VGA module: MJPEG 640×480 at 100 fps
    /// only, and YUYV at 30 fps.
    fn vga_100() -> Value {
        json!({"formats": [
            {"fourcc": "YUYV", "sizes": [{"width": 640, "height": 480, "frame_rates": rates(&[30, 15])}]},
            {"fourcc": "MJPG", "sizes": [
                {"width": 640, "height": 480, "frame_rates": rates(&[100])},
                {"width": 320, "height": 240, "frame_rates": rates(&[100])}
            ]}
        ]})
    }

    /// FR-CAP-002 "Sizes that the driver lists two times".
    #[test]
    fn fr_cap_002_repeated_sizes_and_rates_are_listed_once() {
        let report = json!({"id": "a", "formats": [{"fourcc": "MJPG", "sizes": [
            {"width": 640, "height": 480, "frame_rates": rates(&[100, 100])},
            {"width": 320, "height": 240, "frame_rates": rates(&[100])},
            {"width": 640, "height": 480, "frame_rates": rates(&[100, 50])},
            {"width": 160, "height": 120, "frame_rates": []}
        ]}, {"fourcc": "GREY"}]});
        assert_eq!(
            without_repeats(report),
            json!({"id": "a", "formats": [{"fourcc": "MJPG", "sizes": [
                {"width": 640, "height": 480, "frame_rates": rates(&[100, 50])},
                {"width": 320, "height": 240, "frame_rates": rates(&[100])},
                {"width": 160, "height": 120, "frame_rates": []}
            ]}, {"fourcc": "GREY"}]})
        );
        assert_eq!(without_repeats(vga_100()), vga_100());
    }

    #[test]
    fn fr_cap_002_default_mode_opens_a_camera_without_30_fps() {
        let mode = choose(&vga_100(), &CameraSettings::default()).expect("mode");
        assert_eq!(
            (mode.fourcc.as_str(), mode.width, mode.height),
            ("MJPG", 640, 480)
        );
        assert_eq!(
            (mode.interval_numerator, mode.interval_denominator),
            (1, 100)
        );
    }

    #[test]
    fn fr_cap_002_format_order_and_the_wanted_format() {
        let mut report = vga_100();
        report["formats"]
            .as_array_mut()
            .expect("formats")
            .push(json!({"fourcc": "GREY", "sizes": [{"width": 640, "height": 480, "frame_rates": rates(&[60, 120])}]}));
        let mode = choose(&report, &CameraSettings::default()).expect("mode");
        assert_eq!(
            (mode.fourcc.as_str(), mode.interval_denominator),
            ("GREY", 120)
        );
        let wanted = CameraSettings {
            format: Some("YUYV".to_owned()),
            ..CameraSettings::default()
        };
        assert_eq!(choose(&report, &wanted).expect("mode").fourcc, "YUYV");
        // A format the device does not have falls back to the order.
        let missing = CameraSettings {
            format: Some("NV12".to_owned()),
            ..CameraSettings::default()
        };
        assert_eq!(choose(&report, &missing).expect("mode").fourcc, "GREY");
    }

    #[test]
    fn fr_cap_002_a_saved_mode_of_another_camera_does_not_open() {
        let mode = |fourcc: &str, width: u32, height: u32, rate: (u32, u32)| CameraModeSetting {
            fourcc: fourcc.to_owned(),
            width,
            height,
            interval_numerator: rate.0,
            interval_denominator: rate.1,
        };
        let infrared = json!({"formats": [{"fourcc": "GREY", "sizes": [
            {"width": 640, "height": 360, "frame_rates": rates(&[15, 30])}
        ]}]});
        let wanted = CameraSettings::default();
        let other = mode("MJPG", 640, 480, (1, 30));
        let own = mode("GREY", 640, 360, (1, 15));
        // The mode of the profile, then the last mode of the camera.
        assert_eq!(
            start(&infrared, &[other.clone(), own.clone()], &wanted),
            Some(own)
        );
        // Without a usable saved mode, the start mode opens.
        assert_eq!(
            start(&infrared, &[other], &wanted),
            choose(&infrared, &wanted)
        );
        // The same rate in another form is the same mode.
        let same = mode("GREY", 640, 360, (2, 30));
        assert_eq!(
            start(&infrared, std::slice::from_ref(&same), &wanted),
            Some(same.clone())
        );
    }

    #[test]
    fn fr_cap_002_nearest_size_and_rate() {
        let wanted = CameraSettings {
            width: 300,
            height: 200,
            fps: Some(20.0),
            ..CameraSettings::default()
        };
        let report = json!({"formats": [{"fourcc": "MJPG", "sizes": [
            {"width": 640, "height": 480, "frame_rates": rates(&[30])},
            {"width": 320, "height": 240, "frame_rates": rates(&[15, 30, 60])}
        ]}]});
        let mode = choose(&report, &wanted).expect("mode");
        assert_eq!((mode.width, mode.height), (320, 240));
        // 15 and 30 fps are 5 and 10 from 20: 15 fps is nearer.
        assert_eq!(mode.interval_denominator, 15);
        assert_eq!(choose(&json!({"formats": []}), &wanted), None);
        assert_eq!(choose(&Value::Null, &wanted), None);
    }
}
