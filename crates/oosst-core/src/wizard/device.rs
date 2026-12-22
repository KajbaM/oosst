//! Device and mode check of the calibration wizard (FR-CAL-007, docs/13
//! §7.5 step 1). The station measures the camera and gives the values; this
//! module decides (A2).
//!
//! The delivered frame rate and the flicker decide the step. The exposure
//! mode and the auto-exposure priority only give advice: a camera can hide
//! these controls, and their effect shows in the frame rate and in the
//! image-quality step.

use crate::devices::rate::RateCheck;
use crate::vision::flicker::FlickerReport;
use serde::Serialize;

/// The measured state of the selected camera.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct DeviceInput {
    /// The pixel format of the mode, for example `GREY`.
    pub format: Option<String>,
    /// The frame rate check of FR-CAP-012; `None` before the measurement.
    pub rate: Option<RateCheck>,
    /// The flicker check of FR-PAR-011; `None` before the measurement.
    pub flicker: Option<FlickerReport>,
    /// True for manual exposure; `None` when the camera has no such control.
    pub exposure_manual: Option<bool>,
    /// True when the auto-exposure priority is off; `None` when the camera
    /// has no such control.
    pub exposure_priority_off: Option<bool>,
}

/// The decision about the camera.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DeviceCheck {
    #[serde(flatten)]
    pub input: DeviceInput,
    /// Raw frame size, px.
    pub width: u32,
    pub height: u32,
    /// The delivered rate is not too low.
    pub rate_ok: Option<bool>,
    /// The light does not flicker.
    pub flicker_ok: Option<bool>,
    /// True when the rate and the flicker are measured and good.
    pub passed: bool,
}

impl DeviceCheck {
    /// Decides the pass criterion of docs/13 §7.5 step 1.
    pub fn new(input: DeviceInput, (width, height): (u32, u32)) -> Self {
        let rate_ok = input.rate.map(|rate| !rate.low);
        let flicker_ok = input.flicker.map(|flicker| !flicker.warn);
        Self {
            input,
            width,
            height,
            rate_ok,
            flicker_ok,
            passed: rate_ok == Some(true) && flicker_ok == Some(true),
        }
    }

    /// True when the rate and the flicker have a value.
    pub fn is_measured(&self) -> bool {
        self.rate_ok.is_some() && self.flicker_ok.is_some()
    }
}

/// The shots of each taught fingerprint of the equipment profile
/// (FR-SHOT-005), for the last wizard step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct TaughtShots {
    pub live: Option<u32>,
    pub dry: Option<u32>,
}

impl TaughtShots {
    /// True when one fire kind has a fingerprint. A fingerprint has at
    /// least [`crate::audio::fingerprint::MIN_TRAINING_SHOTS`] shots.
    pub fn any(&self) -> bool {
        self.live.is_some() || self.dry.is_some()
    }
}
