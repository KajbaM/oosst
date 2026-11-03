#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

pub mod analysis;
pub mod audio;
pub mod display;
pub mod group;
pub mod metrics;
pub mod settings;
pub mod targets;
pub mod trace;
pub mod vision;

#[derive(Debug, Deserialize)]
pub struct Target {
    /// `oosst.target.v1`; empty for snapshots stored before validation existed.
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub card: TargetCard,
    pub id: String,
    pub name: String,
    pub rings: Vec<Ring>,
    pub black: BlackArea,
    pub inner_ten: InnerTen,
    pub default_projectile_diameter_mm: f64,
    pub gauging: String,
    pub decimal: DecimalScoring,
    #[serde(default)]
    pub detection_reference: Option<DetectionReference>,
}

/// The feature the vision pipeline locks scale on (docs/07 §3).
#[derive(Debug, Deserialize)]
pub struct DetectionReference {
    pub feature: String,
    pub diameter_mm: f64,
}

#[derive(Debug, Default, Deserialize)]
pub struct TargetCard {
    pub width_mm: f64,
    pub height_mm: f64,
}

#[derive(Debug, Deserialize)]
pub struct BlackArea {
    pub diameter_mm: f64,
}

#[derive(Debug, Deserialize)]
pub struct Ring {
    pub score: u8,
    pub diameter_mm: f64,
}

#[derive(Debug, Deserialize)]
pub struct InnerTen {
    pub rule: String,
    /// Required for `touch` and `shot_out` (checked by `Target::validate`).
    #[serde(default)]
    pub reference_diameter_mm: f64,
    #[serde(default)]
    pub threshold_tenths: Option<u16>,
}

#[derive(Debug, Deserialize)]
pub struct DecimalScoring {
    pub model: String,
    pub max_tenths: u16,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Score {
    pub score_int: u8,
    pub score_tenths: u16,
    pub inner_ten: bool,
    pub distance_um: u64,
}

#[derive(Debug, PartialEq)]
pub enum ScoringError {
    InvalidCoordinate,
    InvalidProjectile,
    InvalidTarget,
}

#[derive(Debug, PartialEq)]
pub struct AimPosition {
    pub x_mm: f64,
    pub y_mm: f64,
}

pub fn interpolate_aim(
    before: &AimPosition,
    after: &AimPosition,
    offset_us: u64,
    interval_us: u64,
) -> Result<AimPosition, TransformError> {
    if interval_us == 0
        || offset_us > interval_us
        || !before.x_mm.is_finite()
        || !before.y_mm.is_finite()
        || !after.x_mm.is_finite()
        || !after.y_mm.is_finite()
    {
        return Err(TransformError::InvalidCoordinate);
    }
    let fraction = offset_us as f64 / interval_us as f64;
    Ok(AimPosition {
        x_mm: before.x_mm + (after.x_mm - before.x_mm) * fraction,
        y_mm: before.y_mm + (after.y_mm - before.y_mm) * fraction,
    })
}

pub fn simulator_aim(target: &Target, elapsed_us: i64) -> AimPosition {
    let outer_radius = target
        .rings
        .iter()
        .map(|ring| ring.diameter_mm / 2.0)
        .fold(0.0, f64::max);
    let seconds = elapsed_us.max(0) as f64 / 1_000_000.0;
    let lift = (1.0 + libm::cos((seconds - 7.5) * std::f64::consts::TAU / 10.0)) * 0.5;
    let radius =
        outer_radius * (0.65 + 0.30 * libm::sin(seconds * 0.17) + 2.20 * libm::pow(lift, 2.0));
    let angle = seconds * 0.43 + 0.18 * libm::sin(seconds * 0.11);
    AimPosition {
        x_mm: radius * libm::cos(angle),
        y_mm: radius * libm::sin(angle),
    }
}

#[cfg(test)]
mod simulator_motion_tests {
    #[test]
    fn fr_shot_008_interpolates_at_onset_not_at_the_next_frame() {
        let before = super::AimPosition {
            x_mm: 0.0,
            y_mm: 2.0,
        };
        let after = super::AimPosition {
            x_mm: 10.0,
            y_mm: 4.0,
        };
        let aim = super::interpolate_aim(&before, &after, 2500, 10_000).expect("interpolated");
        assert_eq!(aim.x_mm, 2.5);
        assert_eq!(aim.y_mm, 2.5);
        assert!(super::interpolate_aim(&before, &after, 10_001, 10_000).is_err());
        assert!(super::interpolate_aim(&before, &after, 0, 0).is_err());
    }
    #[test]
    fn fr_sim_001_motion_is_smooth_and_spans_the_selected_target() {
        let target: super::Target = serde_json::from_str(include_str!(
            "../../../oosst-spec/data/targets/issf_10m_air_pistol.json"
        ))
        .expect("target");
        let radius = target
            .rings
            .iter()
            .map(|ring| ring.diameter_mm / 2.0)
            .fold(0.0, f64::max);
        let mut previous = super::simulator_aim(&target, 0);
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut left_target = false;
        for index in 0..12_000 {
            let point = super::simulator_aim(&target, index * 10_000);
            let distance_squared = point.x_mm * point.x_mm + point.y_mm * point.y_mm;
            assert!(distance_squared <= radius * radius * 3.15 * 3.15);
            left_target |= distance_squared > radius * radius;
            assert!((point.x_mm - previous.x_mm).abs() < radius * 0.03);
            assert!((point.y_mm - previous.y_mm).abs() < radius * 0.03);
            min_x = min_x.min(point.x_mm);
            max_x = max_x.max(point.x_mm);
            min_y = min_y.min(point.y_mm);
            max_y = max_y.max(point.y_mm);
            previous = point;
        }
        assert!(max_x - min_x > radius * 1.7);
        assert!(max_y - min_y > radius * 1.7);
        assert!(left_target, "simulator must exercise exit/reacquisition");
    }
}

#[derive(Debug, PartialEq)]
pub enum TransformError {
    InvalidCoordinate,
    InvalidScale,
}

#[derive(Debug, PartialEq)]
pub enum CalibrationError {
    InvalidRadius,
    InvalidReferenceDiameter,
}

/// Locks image scale from the detected black-disk radius and target definition.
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

/// Converts a detected target centre to nominal aim coordinates using FR-CAL-001.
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
    if !px_per_mm.is_finite() || px_per_mm <= 0.0 || width_px == 0 || height_px == 0 {
        return Err(TransformError::InvalidScale);
    }
    let center_u = (f64::from(width_px) - 1.0) / 2.0;
    let center_v = (f64::from(height_px) - 1.0) / 2.0;
    Ok(AimPosition {
        x_mm: -(u_px - center_u) / px_per_mm + zero_x_mm,
        y_mm: (v_px - center_v) / px_per_mm + zero_y_mm,
    })
}

/// Scores one shot using integer micrometres as specified by FR-SCO-003.
pub fn score_shot(
    target: &Target,
    x_mm: f64,
    y_mm: f64,
    projectile_diameter_mm: f64,
) -> Result<Score, ScoringError> {
    if !x_mm.is_finite() || !y_mm.is_finite() {
        return Err(ScoringError::InvalidCoordinate);
    }
    if !projectile_diameter_mm.is_finite() || projectile_diameter_mm <= 0.0 {
        return Err(ScoringError::InvalidProjectile);
    }
    if target.rings.len() < 2
        || target
            .rings
            .iter()
            .any(|ring| !ring.diameter_mm.is_finite())
    {
        return Err(ScoringError::InvalidTarget);
    }

    let distance_um = (libm::sqrt(x_mm * x_mm + y_mm * y_mm) * 1000.0).round() as u64;
    let projectile_radius_um = (projectile_diameter_mm * 500.0).round() as i64;
    let radii_um: Vec<i64> = target
        .rings
        .iter()
        .map(|ring| (ring.diameter_mm * 500.0).round() as i64)
        .collect();
    let outward = target.gauging == "outward";
    let thresholds_um: Vec<i64> = radii_um
        .iter()
        .map(|radius| {
            if outward {
                radius + projectile_radius_um
            } else {
                radius - projectile_radius_um
            }
        })
        .collect();

    let integer_score = target
        .rings
        .iter()
        .zip(&thresholds_um)
        .find(|(_, threshold)| distance_um <= **threshold as u64)
        .map_or(0, |(ring, _)| ring.score);
    let score_tenths = if integer_score == 0 {
        0
    } else {
        decimal_score(
            target,
            integer_score,
            distance_um as i64,
            &radii_um,
            &thresholds_um,
        )
    };
    let inner_ten = integer_score == 10
        && match target.inner_ten.rule.as_str() {
            "touch" => {
                distance_um as i64
                    <= (target.inner_ten.reference_diameter_mm * 500.0).round() as i64
                        + projectile_radius_um
            }
            "shot_out" => {
                distance_um as i64
                    <= projectile_radius_um
                        - (target.inner_ten.reference_diameter_mm * 500.0).round() as i64
            }
            "decimal_threshold" => target
                .inner_ten
                .threshold_tenths
                .is_some_and(|threshold| score_tenths >= threshold),
            _ => false,
        };

    Ok(Score {
        score_int: integer_score,
        score_tenths,
        inner_ten,
        distance_um,
    })
}

/// Decimal score in integer tenths (docs/07 §4.2–§4.3), using integer
/// micrometre arithmetic throughout. Rings are ordered innermost first, so
/// ring `i`'s zone is (S_(i−1), S_i] and the top ring's zone is [0, S_0].
fn decimal_score(
    target: &Target,
    integer_score: u8,
    distance_um: i64,
    radii_um: &[i64],
    thresholds_um: &[i64],
) -> u16 {
    let integer_tenths = u16::from(integer_score) * 10;
    // Validated targets with a decimal model have at least two rings.
    if radii_um.len() < 2 {
        return integer_tenths;
    }
    let n_top = i64::from(target.rings[0].score);
    // Uniform ring radius step w (linear) and the borrowed top-band width
    // b_top = S_1 − S_0 (per_band); equal for both gauging directions.
    let step_um = radii_um[1] - radii_um[0];
    if step_um <= 0 {
        return integer_tenths;
    }
    let s_top = thresholds_um[0];
    let linear = || (10 * n_top * step_um + 10 * (s_top - distance_um)).div_euclid(step_um);
    let tenths = match target.decimal.model.as_str() {
        // Q-SCO-1: the top zone [0, S_top] is split into ten equal parts.
        "equal_tenths_of_10band" if i64::from(integer_score) == n_top => {
            10 * n_top + (10 * (s_top - distance_um)).div_euclid(s_top.max(1)).min(9)
        }
        "equal_tenths_of_10band" => linear(),
        "per_band" => {
            let index = target
                .rings
                .iter()
                .position(|ring| ring.score == integer_score)
                .unwrap_or(0);
            let outer = thresholds_um[index];
            let width = if index == 0 {
                step_um
            } else {
                outer - thresholds_um[index - 1]
            };
            if width <= 0 {
                return integer_tenths;
            }
            i64::from(integer_score) * 10 + (10 * (outer - distance_um)).div_euclid(width)
        }
        _ => linear(),
    };
    tenths.clamp(0, i64::from(target.decimal.max_tenths)) as u16
}

#[cfg(test)]
mod tests {
    use super::{camera_to_aim, scale_from_black_diameter, score_shot, Score, Target};
    use serde::Deserialize;

    const AP: &str = include_str!("../../../oosst-spec/data/targets/issf_10m_air_pistol.json");
    const AR: &str = include_str!("../../../oosst-spec/data/targets/issf_10m_air_rifle.json");
    const P25: &str =
        include_str!("../../../oosst-spec/data/targets/issf_25m_precision_pistol.json");
    const RF25: &str =
        include_str!("../../../oosst-spec/data/targets/issf_25m_rapid_fire_pistol.json");
    const R50: &str = include_str!("../../../oosst-spec/data/targets/issf_50m_rifle.json");
    const VECTORS: &str = include_str!("../../../oosst-spec/data/scoring-test-vectors.json");

    #[derive(Deserialize)]
    struct Vectors {
        vectors: Vec<Vector>,
    }

    #[derive(Deserialize)]
    struct Vector {
        target: String,
        d_mm: f64,
        projectile_mm: f64,
        score_int: u8,
        score_tenths: u16,
        inner_ten: bool,
    }

    fn target(id: &str) -> Target {
        let json = match id {
            "issf_10m_air_pistol" => AP,
            "issf_10m_air_rifle" => AR,
            "issf_25m_precision_pistol" => P25,
            "issf_25m_rapid_fire_pistol" => RF25,
            "issf_50m_rifle" => R50,
            _ => panic!("unknown vector target {id}"),
        };
        serde_json::from_str(json).expect("valid bundled target")
    }

    #[test]
    fn fr_sco_003_matches_all_spec_scoring_vectors() {
        let vectors: Vectors = serde_json::from_str(VECTORS).expect("valid scoring vectors");
        for vector in vectors.vectors {
            let target = target(&vector.target);
            let actual = score_shot(&target, vector.d_mm, 0.0, vector.projectile_mm)
                .expect("valid vector inputs");
            assert_eq!(
                actual,
                Score {
                    score_int: vector.score_int,
                    score_tenths: vector.score_tenths,
                    inner_ten: vector.inner_ten,
                    distance_um: (vector.d_mm * 1000.0).round() as u64,
                },
                "{} at {} mm",
                vector.target,
                vector.d_mm
            );
        }
    }

    #[test]
    fn fr_sco_003_rejects_non_finite_coordinates() {
        let target = target("issf_10m_air_pistol");
        assert!(score_shot(&target, f64::NAN, 0.0, 4.5).is_err());
    }

    #[test]
    fn fr_cal_001_converts_image_motion_to_opposite_nominal_aim_motion() {
        let center =
            camera_to_aim(319.5, 239.5, 640, 480, 2.0, 0.5, -0.25).expect("valid calibration");
        assert_eq!(
            center,
            super::AimPosition {
                x_mm: 0.5,
                y_mm: -0.25
            }
        );
        let moved =
            camera_to_aim(309.5, 249.5, 640, 480, 2.0, 0.5, -0.25).expect("valid calibration");
        assert_eq!(
            moved,
            super::AimPosition {
                x_mm: 5.5,
                y_mm: 4.75
            }
        );
    }

    #[test]
    fn fr_cal_004_locks_nominal_scale_from_target_black_diameter() {
        assert_eq!(scale_from_black_diameter(50.0, 59.5), Ok(100.0 / 59.5));
        assert!(scale_from_black_diameter(0.0, 59.5).is_err());
    }
}
