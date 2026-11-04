//! Shot placement correction: last-shot correction (FR-CAL-011) with a
//! retroactive scope (FR-CAL-014), docs/10 §6.6–6.7.
//!
//! The zero offset Z is the last term of the transform (`a = R·a_cam + Z`,
//! docs/10 §4.6), so changing Z by Δ moves every aim point computed with it
//! by exactly Δ. Applying a correction retroactively is therefore a
//! translation of the stored shots and trace samples in scope, followed by
//! re-scoring; it is exact without the raw detections.

use crate::{geometry::last_shot_correction, score_shot, AimPosition, Score, Target};
use serde::{Deserialize, Serialize};

/// Which recorded shots a last-shot correction repositions. Every scope
/// also applies the new zero to all future samples.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CorrectionScope {
    /// The corrected shot and everything after it (earlier shots keep
    /// their positions).
    #[default]
    FromShot,
    /// Every shot of the corrected shot's series, and everything after.
    Series,
    /// Every shot and trace of the session.
    Session,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorrectionError {
    NoShot,
    InvalidCoordinate,
    InvalidSeriesSize,
}

/// A recorded shot as seen by the correction planner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CorrectionShot {
    pub number: usize,
    /// Start of the aiming episode that produced the shot (µs).
    pub episode_start_us: i64,
    pub x_mm: f64,
    pub y_mm: f64,
}

/// The effect of one correction.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct CorrectionPlan {
    pub scope: CorrectionScope,
    /// The corrected (last) shot.
    pub shot_number: usize,
    /// Δ = p_click − p_last, added to everything in scope (mm).
    pub dx_mm: f64,
    pub dy_mm: f64,
    /// The new zero `Z_new = Z_old + Δ`.
    pub zero_x_mm: f64,
    pub zero_y_mm: f64,
    /// First repositioned shot number.
    pub first_shot: usize,
    /// Samples at or after this time move; `None` = the whole session.
    pub from_us: Option<i64>,
    /// |Δ| exceeds the ring-8 scoring radius S_8: the mount may have moved
    /// and the calibration wizard is recommended (FR-PAR-012).
    pub large: bool,
}

impl CorrectionPlan {
    pub fn moves_shot(&self, number: usize) -> bool {
        number >= self.first_shot
    }

    pub fn moves_sample(&self, t_us: i64) -> bool {
        self.from_us.is_none_or(|from| t_us >= from)
    }

    pub fn apply(&self, position: AimPosition) -> AimPosition {
        AimPosition {
            x_mm: position.x_mm + self.dx_mm,
            y_mm: position.y_mm + self.dy_mm,
        }
    }
}

/// Ring-8 scoring radius S_8 (ring-8 radius widened or narrowed by the
/// projectile radius per the target's gauging), mm.
pub fn large_correction_limit_mm(target: &Target) -> f64 {
    let projectile_radius = target.default_projectile_diameter_mm / 2.0;
    let ring = target
        .rings
        .iter()
        .find(|ring| ring.score == 8)
        .map_or(0.0, |ring| ring.diameter_mm / 2.0);
    if target.gauging == "outward" {
        ring + projectile_radius
    } else {
        (ring - projectile_radius).max(0.0)
    }
}

/// Plans the correction of the last shot to `click` (FR-CAL-011) with
/// `scope` (FR-CAL-014). `shots` are in shot-number order; `series_size`
/// groups them into series.
pub fn plan_last_shot_correction(
    target: &Target,
    zero_old: AimPosition,
    shots: &[CorrectionShot],
    click: AimPosition,
    scope: CorrectionScope,
    series_size: usize,
) -> Result<CorrectionPlan, CorrectionError> {
    if series_size == 0 {
        return Err(CorrectionError::InvalidSeriesSize);
    }
    let last = shots.last().ok_or(CorrectionError::NoShot)?;
    let last_position = AimPosition {
        x_mm: last.x_mm,
        y_mm: last.y_mm,
    };
    if !click.x_mm.is_finite()
        || !click.y_mm.is_finite()
        || click.x_mm.abs() > 500.0
        || click.y_mm.abs() > 500.0
    {
        return Err(CorrectionError::InvalidCoordinate);
    }
    let zero = last_shot_correction(zero_old, last_position, click)
        .map_err(|_| CorrectionError::InvalidCoordinate)?;
    let (dx, dy) = (click.x_mm - last.x_mm, click.y_mm - last.y_mm);
    let first_shot = match scope {
        CorrectionScope::FromShot => last.number,
        CorrectionScope::Series => (last.number.max(1) - 1) / series_size * series_size + 1,
        CorrectionScope::Session => 1,
    };
    let from_us = match scope {
        CorrectionScope::Session => None,
        _ => Some(
            shots
                .iter()
                .find(|shot| shot.number >= first_shot)
                .map_or(last.episode_start_us, |shot| shot.episode_start_us),
        ),
    };
    Ok(CorrectionPlan {
        scope,
        shot_number: last.number,
        dx_mm: dx,
        dy_mm: dy,
        zero_x_mm: zero.x_mm,
        zero_y_mm: zero.y_mm,
        first_shot,
        from_us,
        large: libm::sqrt(dx * dx + dy * dy) > large_correction_limit_mm(target),
    })
}

/// Re-scores a repositioned shot with the core scorer (A2).
pub fn rescore(target: &Target, position: AimPosition) -> Result<Score, crate::ScoringError> {
    score_shot(
        target,
        position.x_mm,
        position.y_mm,
        target.default_projectile_diameter_mm,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target() -> Target {
        serde_json::from_str(include_str!(
            "../../../oosst-spec/data/targets/issf_10m_air_pistol.json"
        ))
        .expect("target")
    }

    fn shots(count: usize) -> Vec<CorrectionShot> {
        (1..=count)
            .map(|number| CorrectionShot {
                number,
                episode_start_us: number as i64 * 10_000_000,
                x_mm: 3.0,
                y_mm: -1.0,
            })
            .collect()
    }

    #[test]
    fn fr_cal_011_at_cal_05_last_shot_correction_sets_zero_and_delta() {
        let plan = plan_last_shot_correction(
            &target(),
            AimPosition {
                x_mm: 0.5,
                y_mm: 0.5,
            },
            &shots(3),
            AimPosition {
                x_mm: 0.0,
                y_mm: 0.0,
            },
            CorrectionScope::FromShot,
            10,
        )
        .expect("plan");
        assert_eq!((plan.zero_x_mm, plan.zero_y_mm), (-2.5, 1.5));
        assert_eq!((plan.dx_mm, plan.dy_mm), (-3.0, 1.0));
        assert!(!plan.large);
        let moved = plan.apply(AimPosition {
            x_mm: 3.0,
            y_mm: -1.0,
        });
        assert_eq!((moved.x_mm, moved.y_mm), (0.0, 0.0));
        let score = rescore(&target(), moved).expect("score");
        assert_eq!(score.score_tenths, 109);
    }

    #[test]
    fn fr_cal_014_scopes_select_the_corrected_shot_series_or_session() {
        let click = AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        };
        let zero = AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        };
        let plan = |scope| {
            plan_last_shot_correction(&target(), zero, &shots(13), click, scope, 10).expect("plan")
        };
        let from_shot = plan(CorrectionScope::FromShot);
        assert_eq!(from_shot.first_shot, 13);
        assert_eq!(from_shot.from_us, Some(130_000_000));
        assert!(from_shot.moves_shot(13) && !from_shot.moves_shot(12));
        assert!(from_shot.moves_sample(130_000_000) && !from_shot.moves_sample(129_999_999));
        // AT-CAL-07: the current series moves, earlier series do not.
        let series = plan(CorrectionScope::Series);
        assert_eq!(series.first_shot, 11);
        assert_eq!(series.from_us, Some(110_000_000));
        assert!(series.moves_shot(11) && !series.moves_shot(10));
        let session = plan(CorrectionScope::Session);
        assert_eq!(session.first_shot, 1);
        assert_eq!(session.from_us, None);
        assert!(session.moves_sample(0));
    }

    #[test]
    fn fr_par_012_large_corrections_beyond_ring_8_are_flagged() {
        // AP: ring 8 Ø 43.5 mm, outward gauging, 4.5 mm pellet → S_8 = 24.0.
        assert!((large_correction_limit_mm(&target()) - 24.0).abs() < 1e-9);
        let zero = AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        };
        let far = AimPosition {
            x_mm: 3.0 + 24.5,
            y_mm: -1.0,
        };
        let plan = plan_last_shot_correction(
            &target(),
            zero,
            &shots(1),
            far,
            CorrectionScope::FromShot,
            10,
        )
        .expect("plan");
        assert!(plan.large);
        for click in [
            AimPosition {
                x_mm: f64::NAN,
                y_mm: 0.0,
            },
            AimPosition {
                x_mm: 600.0,
                y_mm: 0.0,
            },
        ] {
            assert_eq!(
                plan_last_shot_correction(
                    &target(),
                    zero,
                    &shots(1),
                    click,
                    CorrectionScope::Session,
                    10
                ),
                Err(CorrectionError::InvalidCoordinate)
            );
        }
        assert_eq!(
            plan_last_shot_correction(&target(), zero, &[], zero, CorrectionScope::Session, 10),
            Err(CorrectionError::NoShot)
        );
        assert_eq!(
            plan_last_shot_correction(
                &target(),
                zero,
                &shots(1),
                zero,
                CorrectionScope::Session,
                0
            ),
            Err(CorrectionError::InvalidSeriesSize)
        );
    }
}
