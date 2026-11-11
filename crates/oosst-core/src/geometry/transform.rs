//! Detection → aim-point transform (FR-CAL-001, docs/10 §2–§4).
//!
//! The complete formula of docs/10 §4.7:
//! ```text
//! (u, v) = orient(u_r, v_r)          // §3
//! (u, v) = undistort(u, v)  [opt.]   // §4.4
//! a_cam  = (−(u−u0)/s, (v−v0)/s)     // §4.2–4.3
//! a      = R(−φ)·a_cam + Z           // §4.5–4.6
//! ```

use crate::settings::{CalibrationSettings, LensSettings, OrientationSettings};
use std::fmt;

/// An aim point in nominal mm, +x right, +y up, origin at the 10-ring centre
/// (docs/10 §2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AimPosition {
    pub x_mm: f64,
    pub y_mm: f64,
}

/// Errors of the coordinate transforms (FR-CAL-001).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformError {
    InvalidCoordinate,
    InvalidScale,
    /// `orientation.rotate` is not one of 0, 90, 180, 270 (docs/10 §3).
    InvalidOrientation,
    /// `lens.k1` ≠ 0 without a positive, finite `lens.focal_px` (docs/10 §4.4).
    InvalidLens,
}

impl fmt::Display for TransformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidCoordinate => "coordinate, offset or angle is not finite",
            Self::InvalidScale => "scale or frame size is not positive",
            Self::InvalidOrientation => "rotation must be 0, 90, 180 or 270 degrees",
            Self::InvalidLens => "lens correction needs k1 and a positive focal_px",
        })
    }
}

/// Clockwise mounting rotation (docs/10 §3, `orientation.rotate`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rotation {
    #[default]
    R0,
    Cw90,
    R180,
    Cw270,
}

impl Rotation {
    /// Implements FR-CAL-002 settings parsing (docs/10 §3).
    pub fn from_degrees(degrees: u16) -> Result<Self, TransformError> {
        match degrees {
            0 => Ok(Self::R0),
            90 => Ok(Self::Cw90),
            180 => Ok(Self::R180),
            270 => Ok(Self::Cw270),
            _ => Err(TransformError::InvalidOrientation),
        }
    }
}

/// Mounting orientation applied to detected coordinates: mirror, then rotate
/// (FR-CAL-002, docs/10 §3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Orientation {
    pub rotate: Rotation,
    pub mirror_h: bool,
    pub mirror_v: bool,
}

impl Orientation {
    /// Implements FR-CAL-002 (docs/10 §3).
    pub fn from_settings(settings: &OrientationSettings) -> Result<Self, TransformError> {
        Ok(Self {
            rotate: Rotation::from_degrees(settings.rotate)?,
            mirror_h: settings.mirror_h,
            mirror_v: settings.mirror_v,
        })
    }

    /// Oriented frame size (W_o, H_o) for a raw frame W×H (docs/10 §3).
    pub fn oriented_size(self, width_px: u32, height_px: u32) -> (u32, u32) {
        match self.rotate {
            Rotation::R0 | Rotation::R180 => (width_px, height_px),
            Rotation::Cw90 | Rotation::Cw270 => (height_px, width_px),
        }
    }

    /// Maps a raw point to the oriented frame (FR-CAL-002, docs/10 §3).
    /// `width_px`/`height_px` are the raw frame size.
    pub fn apply(self, u_r: f64, v_r: f64, width_px: u32, height_px: u32) -> (f64, f64) {
        let (w, h) = (f64::from(width_px) - 1.0, f64::from(height_px) - 1.0);
        let u = if self.mirror_h { w - u_r } else { u_r };
        let v = if self.mirror_v { h - v_r } else { v_r };
        match self.rotate {
            Rotation::R0 => (u, v),
            Rotation::Cw90 => (h - v, u),
            Rotation::R180 => (w - u, h - v),
            Rotation::Cw270 => (v, w - u),
        }
    }

    /// Inverse of [`Orientation::apply`]: oriented point → raw point
    /// (FR-CAL-002, docs/10 §3). `width_px`/`height_px` are the raw frame size.
    pub fn invert(self, u: f64, v: f64, width_px: u32, height_px: u32) -> (f64, f64) {
        let (w, h) = (f64::from(width_px) - 1.0, f64::from(height_px) - 1.0);
        let (u_m, v_m) = match self.rotate {
            Rotation::R0 => (u, v),
            Rotation::Cw90 => (v, h - u),
            Rotation::R180 => (w - u, h - v),
            Rotation::Cw270 => (w - v, u),
        };
        let u_r = if self.mirror_h { w - u_m } else { u_m };
        let v_r = if self.mirror_v { h - v_m } else { v_m };
        (u_r, v_r)
    }
}

/// Single-coefficient radial lens correction (FR-CAL-008, docs/10 §4.4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LensCorrection {
    pub k1: f64,
    pub focal_px: f64,
}

impl LensCorrection {
    /// `None` when `lens.k1` is 0 (correction off, the default). Implements
    /// FR-CAL-008 (docs/10 §4.4).
    pub fn from_settings(lens: &LensSettings) -> Result<Option<Self>, TransformError> {
        if lens.k1 == 0.0 {
            return Ok(None);
        }
        match lens.focal_px {
            Some(focal_px) if lens.k1.is_finite() && focal_px.is_finite() && focal_px > 0.0 => {
                Ok(Some(Self {
                    k1: lens.k1,
                    focal_px,
                }))
            }
            _ => Err(TransformError::InvalidLens),
        }
    }

    /// Undistorts an oriented point about the distortion centre (cx, cy) with
    /// one fixed-point step (FR-CAL-008, docs/10 §4.4).
    pub fn undistort(self, u: f64, v: f64, cx: f64, cy: f64) -> (f64, f64) {
        let xn = (u - cx) / self.focal_px;
        let yn = (v - cy) / self.focal_px;
        let factor = 1.0 + self.k1 * (xn * xn + yn * yn);
        (
            cx + xn / factor * self.focal_px,
            cy + yn / factor * self.focal_px,
        )
    }
}

/// Raw aim in the camera frame, `a_cam = (−(u−u0)/s, (v−v0)/s)`
/// (FR-CAL-001, docs/10 §4.3).
pub fn camera_aim(u: f64, v: f64, u0: f64, v0: f64, px_per_mm: f64) -> AimPosition {
    AimPosition {
        x_mm: -(u - u0) / px_per_mm,
        y_mm: (v - v0) / px_per_mm,
    }
}

/// Rotates a vector by `angle_deg` counter-clockwise, `R(α)·a` (docs/10 §4.5).
pub fn rotate(a: AimPosition, angle_deg: f64) -> AimPosition {
    let alpha = angle_deg.to_radians();
    let (sin, cos) = (libm::sin(alpha), libm::cos(alpha));
    AimPosition {
        x_mm: cos * a.x_mm - sin * a.y_mm,
        y_mm: sin * a.x_mm + cos * a.y_mm,
    }
}

/// Camera-roll correction `a_rot = R(−φ)·a_cam` (FR-CAL-001, FR-CAL-005,
/// docs/10 §4.5). φ in degrees, counter-clockwise positive.
pub fn apply_roll(a_cam: AimPosition, roll_deg: f64) -> AimPosition {
    rotate(a_cam, -roll_deg)
}

/// Zero offset `a = a_rot + Z`; Z is added (FR-CAL-001, docs/10 §4.6).
pub fn apply_zero(a_rot: AimPosition, zero: AimPosition) -> AimPosition {
    AimPosition {
        x_mm: a_rot.x_mm + zero.x_mm,
        y_mm: a_rot.y_mm + zero.y_mm,
    }
}

/// One calibration version's complete transform (FR-CAL-001, docs/10 §4.7).
#[derive(Clone, Debug, PartialEq)]
pub struct AimTransform {
    pub orientation: Orientation,
    /// Raw frame size W×H as delivered by the camera.
    pub raw_width_px: u32,
    pub raw_height_px: u32,
    /// Reference pixel p0 in the oriented frame; `None` = oriented centre.
    pub reference_px: Option<[f64; 2]>,
    /// Scale s in px per nominal mm, already resolved from the scale mode.
    pub px_per_mm: f64,
    pub lens: Option<LensCorrection>,
    pub roll_deg: f64,
    pub zero: AimPosition,
}

impl AimTransform {
    /// Builds the transform from settings; the caller resolves the scale from
    /// `calibration.scale_mode` (FR-CAL-001, FR-CAL-004, docs/10 §4.2, §9).
    pub fn from_settings(
        orientation: &OrientationSettings,
        calibration: &CalibrationSettings,
        lens: &LensSettings,
        raw_width_px: u32,
        raw_height_px: u32,
        px_per_mm: f64,
    ) -> Result<Self, TransformError> {
        let transform = Self {
            orientation: Orientation::from_settings(orientation)?,
            raw_width_px,
            raw_height_px,
            reference_px: calibration.reference_px,
            px_per_mm,
            lens: LensCorrection::from_settings(lens)?,
            roll_deg: calibration.roll_deg,
            zero: AimPosition {
                x_mm: calibration.zero_mm[0],
                y_mm: calibration.zero_mm[1],
            },
        };
        transform.validate()?;
        Ok(transform)
    }

    /// Checks that all parameters are finite and the scale is positive.
    pub fn validate(&self) -> Result<(), TransformError> {
        let reference_ok = self
            .reference_px
            .is_none_or(|[u0, v0]| u0.is_finite() && v0.is_finite());
        if !reference_ok
            || !self.roll_deg.is_finite()
            || !self.zero.x_mm.is_finite()
            || !self.zero.y_mm.is_finite()
        {
            return Err(TransformError::InvalidCoordinate);
        }
        if !self.px_per_mm.is_finite()
            || self.px_per_mm <= 0.0
            || self.raw_width_px == 0
            || self.raw_height_px == 0
        {
            return Err(TransformError::InvalidScale);
        }
        Ok(())
    }

    /// Oriented image centre ((W_o−1)/2, (H_o−1)/2) (docs/10 §4.3).
    pub fn oriented_centre(&self) -> (f64, f64) {
        let (w, h) = self
            .orientation
            .oriented_size(self.raw_width_px, self.raw_height_px);
        ((f64::from(w) - 1.0) / 2.0, (f64::from(h) - 1.0) / 2.0)
    }

    /// Maps a raw detection centre to the scored aim point (FR-CAL-001,
    /// docs/10 §4.7).
    pub fn raw_to_aim(&self, u_r: f64, v_r: f64) -> Result<AimPosition, TransformError> {
        if !u_r.is_finite() || !v_r.is_finite() {
            return Err(TransformError::InvalidCoordinate);
        }
        self.validate()?;
        let (u, v) = self
            .orientation
            .apply(u_r, v_r, self.raw_width_px, self.raw_height_px);
        let (cx, cy) = self.oriented_centre();
        let (u, v) = match self.lens {
            Some(lens) => lens.undistort(u, v, cx, cy),
            None => (u, v),
        };
        let [u0, v0] = self.reference_px.unwrap_or([cx, cy]);
        let a_cam = camera_aim(u, v, u0, v0, self.px_per_mm);
        Ok(apply_zero(apply_roll(a_cam, self.roll_deg), self.zero))
    }

    /// Inverse of [`AimTransform::raw_to_aim`]: the raw pixel whose
    /// detection gives the aim point `aim`. For (0, 0) this is the
    /// calibrated centre, p0 adjusted for Z (FR-CAL-001, docs/08 §8.2).
    /// The lens step is inverted with fixed-point steps.
    pub fn aim_to_raw(&self, aim: AimPosition) -> Result<(f64, f64), TransformError> {
        if !aim.x_mm.is_finite() || !aim.y_mm.is_finite() {
            return Err(TransformError::InvalidCoordinate);
        }
        self.validate()?;
        let a_cam = rotate(
            AimPosition {
                x_mm: aim.x_mm - self.zero.x_mm,
                y_mm: aim.y_mm - self.zero.y_mm,
            },
            self.roll_deg,
        );
        let (cx, cy) = self.oriented_centre();
        let [u0, v0] = self.reference_px.unwrap_or([cx, cy]);
        let (mut u, mut v) = (
            u0 - a_cam.x_mm * self.px_per_mm,
            v0 + a_cam.y_mm * self.px_per_mm,
        );
        if let Some(lens) = self.lens {
            let (xu, yu) = ((u - cx) / lens.focal_px, (v - cy) / lens.focal_px);
            let (mut xn, mut yn) = (xu, yu);
            for _ in 0..50 {
                let factor = 1.0 + lens.k1 * (xn * xn + yn * yn);
                (xn, yn) = (xu * factor, yu * factor);
            }
            (u, v) = (cx + xn * lens.focal_px, cy + yn * lens.focal_px);
        }
        Ok(self
            .orientation
            .invert(u, v, self.raw_width_px, self.raw_height_px))
    }
}

/// Converts a detected target centre to nominal aim coordinates with no
/// orientation, lens or roll (FR-CAL-001, docs/10 §4.3, §4.6).
pub fn camera_to_aim(
    u_px: f64,
    v_px: f64,
    width_px: u32,
    height_px: u32,
    px_per_mm: f64,
    zero_x_mm: f64,
    zero_y_mm: f64,
) -> Result<AimPosition, TransformError> {
    if !u_px.is_finite() || !v_px.is_finite() || !zero_x_mm.is_finite() || !zero_y_mm.is_finite() {
        return Err(TransformError::InvalidCoordinate);
    }
    AimTransform {
        orientation: Orientation::default(),
        raw_width_px: width_px,
        raw_height_px: height_px,
        reference_px: None,
        px_per_mm,
        lens: None,
        roll_deg: 0.0,
        zero: AimPosition {
            x_mm: zero_x_mm,
            y_mm: zero_y_mm,
        },
    }
    .raw_to_aim(u_px, v_px)
}

/// Shot direction θ in degrees clockwise from 12 o'clock, in [0, 360)
/// (docs/10 §2): `θ = atan2(x, y)`.
pub fn direction_deg(x_mm: f64, y_mm: f64) -> f64 {
    let theta = libm::atan2(x_mm, y_mm).to_degrees();
    let theta = if theta < 0.0 { theta + 360.0 } else { theta };
    if theta >= 360.0 {
        0.0
    } else {
        theta
    }
}

/// Clock position 1–12 for a direction, `round(θ/30)` with 0 → 12 (docs/10 §2).
pub fn clock_position(theta_deg: f64) -> u8 {
    match (theta_deg / 30.0).round().rem_euclid(12.0) as u8 {
        0 => 12,
        hour => hour,
    }
}

/// 8-way direction arrow, `round(θ/45) mod 8` (docs/10 §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrow8 {
    Up,
    UpRight,
    Right,
    DownRight,
    Down,
    DownLeft,
    Left,
    UpLeft,
}

impl Arrow8 {
    /// Implements docs/10 §2 (arrow from θ).
    pub fn from_direction_deg(theta_deg: f64) -> Self {
        const ALL: [Arrow8; 8] = [
            Arrow8::Up,
            Arrow8::UpRight,
            Arrow8::Right,
            Arrow8::DownRight,
            Arrow8::Down,
            Arrow8::DownLeft,
            Arrow8::Left,
            Arrow8::UpLeft,
        ];
        ALL[(theta_deg / 45.0).round().rem_euclid(8.0) as usize % 8]
    }

    pub fn symbol(self) -> char {
        match self {
            Self::Up => '↑',
            Self::UpRight => '↗',
            Self::Right => '→',
            Self::DownRight => '↘',
            Self::Down => '↓',
            Self::DownLeft => '↙',
            Self::Left => '←',
            Self::UpLeft => '↖',
        }
    }
}
