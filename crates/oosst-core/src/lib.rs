#![forbid(unsafe_code)]

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Version of the shared core, stamped on derived results (A9) and reported
/// by station diagnostics.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod analysis;
pub mod audio;
pub mod comparison;
pub mod correction;
pub mod dataset;
pub mod devices;
pub mod display;
pub mod export;
pub mod geometry;
pub mod group;
pub mod highlights;
pub mod live;
pub mod metrics;
pub mod progress;
pub mod readiness;
pub mod sensor;
pub mod session;
pub mod session_stats;
pub mod settings;
pub mod simulator;
pub mod smoothing;
pub mod stream;
pub mod targets;
pub mod time_colors;
pub mod trace;
pub mod vision;
pub mod wizard;

pub use geometry::{
    camera_to_aim, interpolate_aim, scale_from_black_diameter, AimPosition, CalibrationError,
    TransformError,
};
pub use simulator::{simulator_aim, simulator_cycle, simulator_shot_due};

#[derive(Debug, Deserialize, JsonSchema)]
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
    /// Printed labels (docs/07 §3 `labels`); absent = no labels.
    #[serde(default)]
    pub labels: TargetLabels,
}

/// The labels that the target card shows (docs/07 §3, docs/13 §10.1).
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct TargetLabels {
    /// Ring numbers on the horizontal and vertical axes.
    #[serde(default)]
    pub numbers: bool,
}

/// The feature the vision pipeline locks scale on (docs/07 §3).
#[derive(Debug, Deserialize, JsonSchema)]
pub struct DetectionReference {
    pub feature: String,
    pub diameter_mm: f64,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct TargetCard {
    pub width_mm: f64,
    pub height_mm: f64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BlackArea {
    pub diameter_mm: f64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Ring {
    pub score: u8,
    pub diameter_mm: f64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct InnerTen {
    pub rule: String,
    /// Required for `touch` and `shot_out` (checked by `Target::validate`).
    #[serde(default)]
    pub reference_diameter_mm: f64,
    #[serde(default)]
    pub threshold_tenths: Option<u16>,
}

#[derive(Debug, Deserialize, JsonSchema)]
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

#[cfg(test)]
mod interpolation_tests {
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
}

/// The largest centre distance (µm) that still scores the ring of radius
/// `radius_um`: the gauging adds or removes the projectile radius
/// (FR-SCO-003). It is negative for inward gauging when the ring is
/// smaller than the projectile: no shot scores this ring.
fn ring_threshold_um(target: &Target, radius_um: i64, projectile_radius_um: i64) -> i64 {
    if target.gauging == "outward" {
        radius_um + projectile_radius_um
    } else {
        radius_um - projectile_radius_um
    }
}

/// The largest distance from the centre (mm) at which a shot still scores
/// `score`, with the thresholds of [`score_shot`]. The live graphs draw it
/// as a ring reference line (FR-COACH-004). `None` when the target has no
/// ring with that score, when the projectile is not valid or when no shot
/// can score the ring (inward gauging with a ring smaller than the
/// projectile).
pub fn ring_score_limit_mm(target: &Target, score: u8, projectile_diameter_mm: f64) -> Option<f64> {
    if !projectile_diameter_mm.is_finite() || projectile_diameter_mm <= 0.0 {
        return None;
    }
    let ring = target.rings.iter().find(|ring| ring.score == score)?;
    if !ring.diameter_mm.is_finite() {
        return None;
    }
    let radius_um = (ring.diameter_mm * 500.0).round() as i64;
    let projectile_radius_um = (projectile_diameter_mm * 500.0).round() as i64;
    let threshold_um = ring_threshold_um(target, radius_um, projectile_radius_um);
    (threshold_um >= 0).then_some(threshold_um as f64 / 1000.0)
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
    // The radius and the threshold of ring `index`. The Live view scores
    // each sample of a trace, so a score uses no memory (NFR-PERF-014).
    let ring_um = |index: usize| {
        let radius_um = (target.rings[index].diameter_mm * 500.0).round() as i64;
        let threshold_um = ring_threshold_um(target, radius_um, projectile_radius_um);
        (radius_um, threshold_um)
    };

    let hit = (0..target.rings.len())
        .find(|&index| u64::try_from(ring_um(index).1).is_ok_and(|limit| distance_um <= limit));
    let integer_score = hit.map_or(0, |index| target.rings[index].score);
    let score_tenths = hit.filter(|_| integer_score > 0).map_or(0, |index| {
        decimal_score(target, index, distance_um as i64, ring_um)
    });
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

/// Decimal score in integer tenths (docs/07 §4.2–§4.3) of a shot in the
/// zone of ring `index`, using integer micrometre arithmetic throughout.
/// Rings are ordered innermost first, so ring `i`'s zone is (S_(i−1), S_i]
/// and the top ring's zone is [0, S_0]. `ring_um` gives the radius and the
/// threshold S of a ring. A target has at least two rings.
fn decimal_score(
    target: &Target,
    index: usize,
    distance_um: i64,
    ring_um: impl Fn(usize) -> (i64, i64),
) -> u16 {
    let integer_tenths = i64::from(target.rings[index].score) * 10;
    let top_tenths = i64::from(target.rings[0].score) * 10;
    let (top_radius_um, s_top) = ring_um(0);
    // Uniform ring radius step w (linear) and the borrowed top-band width
    // b_top = S_1 − S_0 (per_band); equal for both gauging directions.
    let step_um = ring_um(1).0 - top_radius_um;
    if step_um <= 0 {
        return integer_tenths as u16;
    }
    let linear = || (top_tenths * step_um + 10 * (s_top - distance_um)).div_euclid(step_um);
    let tenths = match target.decimal.model.as_str() {
        // Q-SCO-1: the top zone [0, S_top] is split into ten equal parts.
        "equal_tenths_of_10band" if index == 0 => {
            top_tenths + (10 * (s_top - distance_um)).div_euclid(s_top.max(1)).min(9)
        }
        "equal_tenths_of_10band" => linear(),
        "per_band" => {
            let outer = ring_um(index).1;
            let width = if index == 0 {
                step_um
            } else {
                outer - ring_um(index - 1).1
            };
            if width <= 0 {
                return integer_tenths as u16;
            }
            integer_tenths + (10 * (outer - distance_um)).div_euclid(width)
        }
        _ => linear(),
    };
    // The decimal score stays in the ring of the integer score, also for a
    // highest ring below 10, skipped ring scores and steps in the tolerance.
    tenths
        .clamp(integer_tenths, integer_tenths + 9)
        .min(i64::from(target.decimal.max_tenths)) as u16
}

#[cfg(test)]
mod tests {
    use super::{
        camera_to_aim, ring_score_limit_mm, scale_from_black_diameter, score_shot, Score, Target,
    };
    use serde::Deserialize;

    const AP: &str = include_str!("../../../data/targets/issf_10m_air_pistol.json");
    const AR: &str = include_str!("../../../data/targets/issf_10m_air_rifle.json");
    const P25: &str = include_str!("../../../data/targets/issf_25m_precision_pistol.json");
    const RF25: &str = include_str!("../../../data/targets/issf_25m_rapid_fire_pistol.json");
    const R50: &str = include_str!("../../../data/targets/issf_50m_rifle.json");
    const VECTORS: &str = include_str!("../../../data/scoring-test-vectors.json");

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
    fn fr_sco_002_fr_sco_003_nfr_acc_004_match_all_spec_scoring_vectors() {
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

    /// Appendix B.2: points where a floating-point `floor` of the decimal
    /// formula gives one tenth too little. The integer micrometre scoring
    /// (docs/07 §4.2) gives the correct tenths.
    #[test]
    fn fr_sco_003_nfr_acc_004_b2_floating_point_traps() {
        // The trap is real: the double formula is 30.999999999999996.
        let naive = libm::floor((10.0 + (2.5 - 19.75) / 2.5) * 10.0);
        assert_eq!(naive, 30.0);
        for (id, d_mm, tenths) in [
            ("issf_10m_air_rifle", 19.75, 31),
            ("issf_10m_air_rifle", 21.0, 26),
            ("issf_10m_air_pistol", 63.2, 31),
        ] {
            let score = score_shot(&target(id), d_mm, 0.0, 4.5).expect("valid inputs");
            assert_eq!(score.score_tenths, tenths, "{id} at {d_mm} mm");
        }
    }

    #[test]
    fn fr_coach_004_ring_limit_is_the_last_distance_of_the_score() {
        for id in [
            "issf_10m_air_pistol",
            "issf_10m_air_rifle",
            "issf_25m_precision_pistol",
            "issf_50m_rifle",
        ] {
            let target = target(id);
            let projectile = target.default_projectile_diameter_mm;
            for score in [10, 9] {
                let limit = ring_score_limit_mm(&target, score, projectile).expect("ring");
                let at = score_shot(&target, limit, 0.0, projectile).expect("score");
                let past = score_shot(&target, limit + 0.001, 0.0, projectile).expect("score");
                assert_eq!(at.score_int, score, "{id} {score} at {limit} mm");
                assert!(past.score_int < score, "{id} {score} past {limit} mm");
            }
        }
        let target = target("issf_10m_air_pistol");
        assert_eq!(ring_score_limit_mm(&target, 10, 4.5), Some(8.0));
        assert_eq!(ring_score_limit_mm(&target, 11, 4.5), None);
        assert_eq!(ring_score_limit_mm(&target, 10, 0.0), None);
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
