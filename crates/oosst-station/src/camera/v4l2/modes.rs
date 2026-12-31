//! The modes of the Linux camera adapter: the list, the check, and the
//! selection (FR-CAP-002).

use super::controls::reapply;
use super::open_node;
use crate::camera::bandwidth::annotate_modes;
use crate::camera::v4l2_mode::apply_mode;
use crate::camera::{CameraModeSetting, CameraSettingsStore};
use serde_json::{json, Value};
use v4l::{
    frameinterval::FrameIntervalEnum, framesize::FrameSizeEnum, video::Capture, FourCC, Fraction,
};

pub fn modes(id: &str, settings: &CameraSettingsStore) -> Result<Value, String> {
    let (device, node) = open_node(id, settings)?;
    let formats = device.enum_formats().map_err(|error| error.to_string())?;
    let formats = formats
        .into_iter()
        .map(|format| {
            let sizes = device
                .enum_framesizes(format.fourcc)
                .unwrap_or_default()
                .into_iter()
                .flat_map(|size| match size.size {
                    FrameSizeEnum::Discrete(discrete) => {
                        vec![(discrete.width, discrete.height)]
                    }
                    FrameSizeEnum::Stepwise(stepwise) => vec![
                        (stepwise.min_width, stepwise.min_height),
                        (stepwise.max_width, stepwise.max_height),
                    ],
                })
                .map(|(width, height)| {
                    let frame_rates = device
                        .enum_frameintervals(format.fourcc, width, height)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|interval| match interval.interval {
                            FrameIntervalEnum::Discrete(fraction) => json!({
                                "interval_numerator": fraction.numerator,
                                "interval_denominator": fraction.denominator,
                                "fps": fraction.denominator as f64 / fraction.numerator.max(1) as f64,
                            }),
                            FrameIntervalEnum::Stepwise(stepwise) => json!({
                                "interval_numerator": stepwise.min.numerator,
                                "interval_denominator": stepwise.min.denominator,
                                "fps": stepwise.min.denominator as f64 / stepwise.min.numerator.max(1) as f64,
                                "range": format!("{} to {} fps", stepwise.max.denominator as f64 / stepwise.max.numerator.max(1) as f64, stepwise.min.denominator as f64 / stepwise.min.numerator.max(1) as f64),
                            }),
                        })
                        .collect::<Vec<_>>();
                    json!({
                        "width": width,
                        "height": height,
                        "frame_rates": frame_rates,
                    })
                })
                .collect::<Vec<_>>();
            json!({
                "fourcc": format.fourcc.str().unwrap_or("????"),
                "description": format.description,
                "sizes": sizes,
            })
        })
        .collect::<Vec<_>>();
    Ok(annotate_modes(
        json!({"id": id, "formats": formats}),
        node.speed_mbps,
    ))
}

/// Checks a mode, sets it on the device and stores it (FR-CAP-002).
pub fn set_mode(
    id: &str,
    requested: &CameraModeSetting,
    settings: &CameraSettingsStore,
) -> Result<CameraModeSetting, String> {
    let actual = check_mode(id, requested, settings)?;
    settings.save_mode(id, actual.clone())?;
    Ok(actual)
}

/// Checks a mode and sets it on the device. Gives the mode that the driver
/// applied.
pub(super) fn check_mode(
    id: &str,
    requested: &CameraModeSetting,
    settings: &CameraSettingsStore,
) -> Result<CameraModeSetting, String> {
    if requested.width == 0
        || requested.height == 0
        || requested.interval_numerator == 0
        || requested.interval_denominator == 0
    {
        return Err("Resolution and frame interval must be positive".to_owned());
    }
    let fourcc_bytes: [u8; 4] = requested
        .fourcc
        .as_bytes()
        .try_into()
        .map_err(|_| "Pixel format must be a four-character code".to_owned())?;
    let fourcc = FourCC::new(&fourcc_bytes);
    let (device, _) = open_node(id, settings)?;
    let supported_sizes =
        device
            .enum_framesizes(fourcc)
            .map_err(|error| match error.raw_os_error() {
                // The driver answers `EINVAL` for a format that it does not have.
                Some(libc::EINVAL) => {
                    format!(
                        "The camera does not have the pixel format {}",
                        requested.fourcc
                    )
                }
                _ => error.to_string(),
            })?;
    if !supported_sizes.iter().any(|size| match &size.size {
        FrameSizeEnum::Discrete(discrete) => {
            discrete.width == requested.width && discrete.height == requested.height
        }
        FrameSizeEnum::Stepwise(stepwise) => {
            requested.width >= stepwise.min_width
                && requested.width <= stepwise.max_width
                && requested.height >= stepwise.min_height
                && requested.height <= stepwise.max_height
                && (requested.width - stepwise.min_width).is_multiple_of(stepwise.step_width.max(1))
                && (requested.height - stepwise.min_height)
                    .is_multiple_of(stepwise.step_height.max(1))
        }
    }) {
        return Err("Resolution is not supported for this pixel format".to_owned());
    }
    let supported_intervals = device
        .enum_frameintervals(fourcc, requested.width, requested.height)
        .map_err(|error| error.to_string())?;
    if !supported_intervals
        .iter()
        .any(|interval| match &interval.interval {
            FrameIntervalEnum::Discrete(fraction) => {
                fraction.numerator == requested.interval_numerator
                    && fraction.denominator == requested.interval_denominator
            }
            FrameIntervalEnum::Stepwise(stepwise) => {
                let numerator = requested.interval_numerator as u64;
                let denominator = requested.interval_denominator as u64;
                let value = numerator as f64 / denominator as f64;
                let minimum =
                    stepwise.min.numerator as f64 / stepwise.min.denominator.max(1) as f64;
                let maximum =
                    stepwise.max.numerator as f64 / stepwise.max.denominator.max(1) as f64;
                value >= minimum && value <= maximum
            }
        })
    {
        return Err("Frame rate is not supported for this pixel format and resolution".to_owned());
    }

    // A camera with a control that it cannot read still gives pictures: the
    // failure goes to the log, and the control list shows it (FR-CAP-007).
    match reapply(&device, id, settings) {
        Ok(errors) => {
            for (control, error) in &errors {
                tracing::warn!(camera = id, control, %error, "Could not re-apply a camera control");
            }
            settings.set_reapply_errors(id, errors);
        }
        Err(error) => {
            tracing::warn!(camera = id, %error, "Could not read the camera controls");
        }
    }
    let applied = apply_mode(
        &device,
        requested.width,
        requested.height,
        fourcc,
        Fraction::new(requested.interval_numerator, requested.interval_denominator),
    )
    .map_err(|error| error.to_string())?;
    let format = applied.format;
    if format.width != requested.width
        || format.height != requested.height
        || format.fourcc != fourcc
    {
        return Err(format!("Driver selected a different camera mode: {format}"));
    }
    let actual = CameraModeSetting {
        fourcc: format.fourcc.str().unwrap_or("????").to_owned(),
        width: format.width,
        height: format.height,
        interval_numerator: applied.interval.numerator,
        interval_denominator: applied.interval.denominator,
    };
    Ok(actual)
}
