//! Calibration math: scale, roll, A/V tap test, zeroing and retroactive
//! recomputation (docs/10 §4.2, §6; docs/09 §6.2).

use super::transform::{apply_roll, AimPosition, AimTransform, TransformError};
use crate::settings::CalibrationScope;
use std::fmt;

/// Errors of the calibration procedures (FR-CAL-004..014).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalibrationError {
    InvalidRadius,
    InvalidReferenceDiameter,
    /// A sample or shot position is not finite.
    InvalidCoordinate,
    /// Too few samples or shots for the procedure.
    NotEnoughSamples,
    /// The sweep has no dominant direction (isotropic or a single point).
    NoPrincipalAxis,
    /// Shot and position slices differ in length.
    LengthMismatch,
    /// A distance, focal length or pixel pitch is not positive and finite.
    InvalidOptics,
    Transform(TransformError),
}

impl fmt::Display for CalibrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRadius => f.write_str("detected radius must be positive"),
            Self::InvalidReferenceDiameter => f.write_str("reference diameter must be positive"),
            Self::InvalidCoordinate => f.write_str("position is not finite"),
            Self::NotEnoughSamples => f.write_str("not enough samples"),
            Self::NoPrincipalAxis => f.write_str("sweep has no dominant direction"),
            Self::LengthMismatch => f.write_str("shot and position counts differ"),
            Self::InvalidOptics => f.write_str("optics values must be positive"),
            Self::Transform(error) => write!(f, "transform: {error}"),
        }
    }
}

impl From<TransformError> for CalibrationError {
    fn from(error: TransformError) -> Self {
        Self::Transform(error)
    }
}

fn finite(point: AimPosition) -> Result<AimPosition, CalibrationError> {
    if point.x_mm.is_finite() && point.y_mm.is_finite() {
        Ok(point)
    } else {
        Err(CalibrationError::InvalidCoordinate)
    }
}

/// Locks image scale `s = r / R_ref` from the detected black-disk radius and
/// the target's black diameter (FR-CAL-004, docs/10 §4.2).
pub fn scale_from_black_diameter(
    radius_px: f64,
    black_diameter_mm: f64,
) -> Result<f64, CalibrationError> {
    if !radius_px.is_finite() || radius_px <= 0.0 {
        return Err(CalibrationError::InvalidRadius);
    }
    if !black_diameter_mm.is_finite() || black_diameter_mm <= 0.0 {
        return Err(CalibrationError::InvalidReferenceDiameter);
    }
    Ok(radius_px * 2.0 / black_diameter_mm)
}

/// Last-shot correction `Z_new = Z_old + (p_click − p_last)` (FR-CAL-011,
/// docs/10 §6.6).
pub fn last_shot_correction(
    zero_old: AimPosition,
    last_shot: AimPosition,
    click: AimPosition,
) -> Result<AimPosition, CalibrationError> {
    let (zero_old, last_shot, click) = (finite(zero_old)?, finite(last_shot)?, finite(click)?);
    Ok(AimPosition {
        x_mm: zero_old.x_mm + (click.x_mm - last_shot.x_mm),
        y_mm: zero_old.y_mm + (click.y_mm - last_shot.y_mm),
    })
}

/// Mean point of impact of a group (FR-CAL-010, docs/10 §6.6).
pub fn mean_point_of_impact(shots: &[AimPosition]) -> Result<AimPosition, CalibrationError> {
    if shots.is_empty() {
        return Err(CalibrationError::NotEnoughSamples);
    }
    let n = shots.len() as f64;
    let (mut sx, mut sy) = (0.0, 0.0);
    for shot in shots {
        let shot = finite(*shot)?;
        sx += shot.x_mm;
        sy += shot.y_mm;
    }
    Ok(AimPosition {
        x_mm: sx / n,
        y_mm: sy / n,
    })
}

/// Group (MPI) zero: returns ΔZ = P_aim − MPI, so `Z_new = Z_old + ΔZ`
/// (FR-CAL-010, docs/10 §6.6). The shot count comes from
/// `calibration.mpi_shots`; the caller collects that many shots.
pub fn mpi_zero_delta(
    shots: &[AimPosition],
    aim_point: AimPosition,
) -> Result<AimPosition, CalibrationError> {
    let mpi = mean_point_of_impact(shots)?;
    let aim_point = finite(aim_point)?;
    Ok(AimPosition {
        x_mm: aim_point.x_mm - mpi.x_mm,
        y_mm: aim_point.y_mm - mpi.y_mm,
    })
}

/// Manual nudge direction (FR-CAL-012, docs/10 §6.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NudgeDirection {
    Up,
    Down,
    Left,
    Right,
}

/// Manual nudge `Z += step·dir`; Up = (0, +step), Right = (+step, 0)
/// (FR-CAL-012, docs/10 §6.6). `step_mm` is `calibration.nudge_step_mm`.
pub fn nudge_zero(zero: AimPosition, step_mm: f64, direction: NudgeDirection) -> AimPosition {
    let (dx, dy) = match direction {
        NudgeDirection::Up => (0.0, step_mm),
        NudgeDirection::Down => (0.0, -step_mm),
        NudgeDirection::Left => (-step_mm, 0.0),
        NudgeDirection::Right => (step_mm, 0.0),
    };
    AimPosition {
        x_mm: zero.x_mm + dx,
        y_mm: zero.y_mm + dy,
    }
}

/// Angle in degrees, in (−90, 90], of the major principal axis (PCA) of a set
/// of samples (FR-CAL-005, docs/10 §6.4).
pub fn principal_axis_deg(samples: &[AimPosition]) -> Result<f64, CalibrationError> {
    if samples.len() < 2 {
        return Err(CalibrationError::NotEnoughSamples);
    }
    let mean = mean_point_of_impact(samples)?;
    let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
    for sample in samples {
        let (dx, dy) = (sample.x_mm - mean.x_mm, sample.y_mm - mean.y_mm);
        sxx += dx * dx;
        syy += dy * dy;
        sxy += dx * dy;
    }
    let anisotropy = libm::hypot(sxx - syy, 2.0 * sxy);
    if anisotropy <= f64::EPSILON * (sxx + syy) {
        return Err(CalibrationError::NoPrincipalAxis);
    }
    let angle = 0.5 * libm::atan2(2.0 * sxy, sxx - syy).to_degrees();
    Ok(if angle <= -90.0 { angle + 180.0 } else { angle })
}

/// Roll φ from a horizontal sweep: the principal axis of the a_cam samples
/// folded into (−45°, 45°] (FR-CAL-005, docs/10 §6.4).
pub fn roll_from_horizontal_sweep(a_cam: &[AimPosition]) -> Result<f64, CalibrationError> {
    let folded = (principal_axis_deg(a_cam)? + 45.0).rem_euclid(90.0) - 45.0;
    Ok(if folded <= -45.0 {
        folded + 90.0
    } else {
        folded
    })
}

/// Allowed deviation of the vertical verification sweep from 90°
/// (FR-CAL-005, docs/10 §6.4).
pub const ROLL_VERTICAL_TOLERANCE_DEG: f64 = 5.0;

/// Verifies that a vertical sweep, after roll correction by `roll_deg`, has
/// its principal axis within 90° ± 5° (FR-CAL-005, docs/10 §6.4; see Q-CAL-1).
pub fn vertical_sweep_ok(a_cam: &[AimPosition], roll_deg: f64) -> Result<bool, CalibrationError> {
    let corrected: Vec<AimPosition> = a_cam.iter().map(|a| apply_roll(*a, roll_deg)).collect();
    let axis = principal_axis_deg(&corrected)?;
    Ok(90.0 - axis.abs() <= ROLL_VERTICAL_TOLERANCE_DEG)
}

/// Minimum number of taps for an accepted tap test (FR-CAL-006, docs/09 §6.2).
pub const TAP_TEST_MIN_TAPS: usize = 5;
/// Largest accepted MAD of the tap deltas, µs (FR-CAL-006, docs/09 §6.2).
pub const TAP_TEST_MAX_MAD_US: i64 = 3_000;

/// Result of the A/V tap test (FR-CAL-006, docs/09 §6.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TapTestResult {
    /// `median(Δ_i)`, the proposed `av_offset_us`.
    pub av_offset_us: i64,
    /// Median absolute deviation of Δ_i from the median (unscaled).
    pub mad_us: i64,
    pub taps: usize,
    /// N ≥ 5 and MAD ≤ 3 ms.
    pub accepted: bool,
}

/// Median of integer µs values; an even count takes the midpoint of the two
/// middle values rounded toward −∞ (docs/09 §6.2; see Q-CAL-2).
pub fn median_us(values: &[i64]) -> Option<i64> {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let n = sorted.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(sorted[n / 2]),
        _ => {
            let (a, b) = (sorted[n / 2 - 1], sorted[n / 2]);
            Some(a + (b - a).div_euclid(2))
        }
    }
}

/// Tap-test estimate from Δ_i = t_video_i − t_audio_i: `av_offset_us =
/// median(Δ)`, quality = MAD, accepted with N ≥ 5 and MAD ≤ 3 ms
/// (FR-CAL-006, docs/09 §6.2).
pub fn tap_test(deltas_us: &[i64]) -> Result<TapTestResult, CalibrationError> {
    let median = median_us(deltas_us).ok_or(CalibrationError::NotEnoughSamples)?;
    let deviations: Vec<i64> = deltas_us.iter().map(|d| (d - median).abs()).collect();
    let mad = median_us(&deviations).ok_or(CalibrationError::NotEnoughSamples)?;
    Ok(TapTestResult {
        av_offset_us: median,
        mad_us: mad,
        taps: deltas_us.len(),
        accepted: deltas_us.len() >= TAP_TEST_MIN_TAPS && mad <= TAP_TEST_MAX_MAD_US,
    })
}

/// A stored shot for recomputation: series number and the interpolated raw
/// detection (docs/10 §6.7, §8).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawShot {
    pub series: u32,
    pub raw_u_px: f64,
    pub raw_v_px: f64,
}

/// Whether a stored shot is recomputed for a retroactive scope
/// (FR-CAL-014, docs/10 §6.7). `FromNow` affects only future samples.
pub fn in_retroactive_scope(
    scope: CalibrationScope,
    shot_series: u32,
    current_series: u32,
) -> bool {
    match scope {
        CalibrationScope::FromNow => false,
        CalibrationScope::Series => shot_series == current_series,
        CalibrationScope::Session => true,
    }
}

/// Retroactive recalibration: shots in scope are recomputed from their raw
/// detections with `transform`; the others keep `positions` (FR-CAL-014,
/// docs/10 §6.7). Applying the previous calibration version the same way is
/// the exact inverse. Scores are re-derived by the caller.
pub fn recompute_in_scope(
    shots: &[RawShot],
    positions: &[AimPosition],
    transform: &AimTransform,
    scope: CalibrationScope,
    current_series: u32,
) -> Result<Vec<AimPosition>, CalibrationError> {
    if shots.len() != positions.len() {
        return Err(CalibrationError::LengthMismatch);
    }
    shots
        .iter()
        .zip(positions)
        .map(|(shot, position)| {
            if in_retroactive_scope(scope, shot.series, current_series) {
                Ok(transform.raw_to_aim(shot.raw_u_px, shot.raw_v_px)?)
            } else {
                Ok(*position)
            }
        })
        .collect()
}

fn positive(value: f64) -> Result<f64, CalibrationError> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(CalibrationError::InvalidOptics)
    }
}

/// Target print scale `k = D / D_nom` (FR-TOOL-003, docs/10 §5, §7).
pub fn print_scale(
    practice_distance_mm: f64,
    nominal_distance_mm: f64,
) -> Result<f64, CalibrationError> {
    Ok(positive(practice_distance_mm)? / positive(nominal_distance_mm)?)
}

/// Mounting height of the scaled target centre (FR-TOOL-002),
/// `h = h_eye + (H_target_real − h_eye)·D/D_nom` (docs/10 §7).
pub fn mounting_height_mm(
    eye_height_mm: f64,
    real_target_height_mm: f64,
    practice_distance_mm: f64,
    nominal_distance_mm: f64,
) -> Result<f64, CalibrationError> {
    if !eye_height_mm.is_finite() || !real_target_height_mm.is_finite() {
        return Err(CalibrationError::InvalidOptics);
    }
    let k = print_scale(practice_distance_mm, nominal_distance_mm)?;
    Ok(eye_height_mm + (real_target_height_mm - eye_height_mm) * k)
}

/// Expected scale `s = f·k / (D·p)` in px per nominal mm (FR-TOOL-004,
/// docs/10 §5).
pub fn expected_px_per_mm(
    focal_mm: f64,
    print_scale: f64,
    practice_distance_mm: f64,
    pixel_pitch_mm: f64,
) -> Result<f64, CalibrationError> {
    Ok(positive(focal_mm)? * positive(print_scale)?
        / (positive(practice_distance_mm)? * positive(pixel_pitch_mm)?))
}

/// Horizontal field of view in nominal mm, `W_px·p·D / (f·k)` (FR-TOOL-004,
/// docs/10 §5).
pub fn field_of_view_mm(
    width_px: u32,
    pixel_pitch_mm: f64,
    practice_distance_mm: f64,
    focal_mm: f64,
    print_scale: f64,
) -> Result<f64, CalibrationError> {
    Ok(
        f64::from(width_px) * positive(pixel_pitch_mm)? * positive(practice_distance_mm)?
            / (positive(focal_mm)? * positive(print_scale)?),
    )
}
