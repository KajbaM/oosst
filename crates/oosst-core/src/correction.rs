//! Shot placement correction: last-shot correction (FR-CAL-011) with a
//! retroactive scope (FR-CAL-014), docs/10 §6.6–6.7.
//!
//! The zero offset Z is the last term of the transform (`a = R·a_cam + Z`,
//! docs/10 §4.6), so changing Z by Δ moves every aim point computed with it
//! by exactly Δ. Applying a correction retroactively is therefore a
//! translation of the stored shots and trace samples in scope, followed by
//! re-scoring; it is exact without the raw detections.

use crate::{
    geometry::{last_shot_correction, nudge_zero, NudgeDirection},
    score_shot,
    session::ShotKind,
    session_stats::{SeriesKey, DEFAULT_SERIES_SIZE},
    AimPosition, Score, Target,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

mod lag;
pub use lag::{add, group_zero, subtract, zero_lag, AppliedCorrection, GroupZero};

/// Which recorded shots a last-shot correction repositions. Every scope
/// also applies the new zero to all future samples.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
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
    /// Zero changes only (nudge or numeric entry, FR-CAL-012): nothing
    /// recorded moves; only samples from now on use the new zero
    /// (docs/10 §6.7 "from now"). Not offered for last-shot corrections.
    FromNow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorrectionError {
    NoShot,
    InvalidCoordinate,
    /// `from_now` would leave the corrected shot itself in place.
    InvalidScope,
    /// The nudge step is not one of `calibration.nudge_step_mm`.
    InvalidStep,
}

/// A manual zero change (FR-CAL-012, docs/10 §6.6).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ZeroChange {
    /// `Z += step·dir` with `step_mm` from `calibration.nudge_step_mm`.
    Nudge { direction: NudgeArrow, step_mm: f64 },
    /// Direct numeric entry of (Zx, Zy).
    Set { x_mm: f64, y_mm: f64 },
}

/// Nudge arrow; Up = (0, +step), Right = (+step, 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NudgeArrow {
    Up,
    Down,
    Left,
    Right,
}

impl From<NudgeArrow> for NudgeDirection {
    fn from(arrow: NudgeArrow) -> Self {
        match arrow {
            NudgeArrow::Up => Self::Up,
            NudgeArrow::Down => Self::Down,
            NudgeArrow::Left => Self::Left,
            NudgeArrow::Right => Self::Right,
        }
    }
}

/// The new zero for a manual change (FR-CAL-012): a nudge goes through
/// [`nudge_zero`]; steps and entered values are checked against the
/// settings schema (`calibration.nudge_step_mm`, `calibration.zero_mm`).
pub fn zero_after_change(
    zero_old: AimPosition,
    change: ZeroChange,
) -> Result<AimPosition, CorrectionError> {
    let zero = match change {
        ZeroChange::Nudge { direction, step_mm } => {
            crate::settings::Settings::validate_leaf(
                "calibration.nudge_step_mm",
                &serde_json::json!(step_mm),
            )
            .map_err(|_| CorrectionError::InvalidStep)?;
            nudge_zero(zero_old, step_mm, direction.into())
        }
        ZeroChange::Set { x_mm, y_mm } => AimPosition { x_mm, y_mm },
    };
    valid_zero(zero)
}

/// `zero` when it is finite and in the range of `calibration.zero_mm`. Each
/// new zero has this test, so a stored zero is always a valid setting.
pub fn valid_zero(zero: AimPosition) -> Result<AimPosition, CorrectionError> {
    let value = serde_json::json!([zero.x_mm, zero.y_mm]);
    let valid = zero.x_mm.is_finite()
        && zero.y_mm.is_finite()
        && crate::settings::Settings::validate_leaf("calibration.zero_mm", &value).is_ok();
    valid
        .then_some(zero)
        .ok_or(CorrectionError::InvalidCoordinate)
}

/// Plans a manual zero change from `zero_old` to `zero_new` (FR-CAL-012)
/// with a calibration scope (FR-CAL-014, docs/10 §6.7): `from_now` moves
/// nothing recorded and cuts at `now_us`; `series` moves the current
/// series (`next_series`, the series of the next shot) from its first
/// episode; `session` moves everything. The plan is applied exactly like a
/// last-shot correction, so both share one application path in the station.
pub fn plan_zero_change(
    target: &Target,
    zero_old: AimPosition,
    zero_new: AimPosition,
    shots: &[CorrectionShot],
    scope: CorrectionScope,
    next_series: Option<SeriesKey>,
    now_us: i64,
) -> Result<CorrectionPlan, CorrectionError> {
    if !zero_old.x_mm.is_finite() || !zero_old.y_mm.is_finite() {
        return Err(CorrectionError::InvalidCoordinate);
    }
    let zero_new = valid_zero(zero_new)?;
    let (dx, dy) = (zero_new.x_mm - zero_old.x_mm, zero_new.y_mm - zero_old.y_mm);
    let last = shots.last().map_or(0, |shot| shot.number);
    let next_number = shots.iter().map(|shot| shot.number).max().unwrap_or(0) + 1;
    let scope = if scope == CorrectionScope::FromShot {
        CorrectionScope::FromNow
    } else {
        scope
    };
    let start = match scope {
        CorrectionScope::Series => series_start(shots, next_series, shots.len()),
        _ => None,
    };
    let (first_shot, first_t_us, from_us) = match (scope, start) {
        (CorrectionScope::Session, _) => (1, None, None),
        (_, Some(shot)) => (shot.number, Some(shot.t_us), Some(shot.episode_start_us)),
        // No recorded shot is in the scope: the first one comes later.
        _ => {
            let last_us = shots.last().map_or(now_us, |shot| shot.t_us.max(now_us));
            (next_number, Some(last_us), Some(now_us))
        }
    };
    Ok(CorrectionPlan {
        scope,
        shot_number: last,
        dx_mm: dx,
        dy_mm: dy,
        zero_x_mm: zero_new.x_mm,
        zero_y_mm: zero_new.y_mm,
        first_shot,
        first_t_us,
        from_us,
        large: libm::sqrt(dx * dx + dy * dy) > large_correction_limit_mm(target),
    })
}

/// The series of a shot: run, kind and `series_index` (docs/12 §4).
fn series_key(shot: &CorrectionShot) -> Option<SeriesKey> {
    shot.series_index.map(|index| (shot.run, shot.kind, index))
}

/// The first recorded shot of a series (FR-SES-007): the first shot in
/// the list with the session actor's series `key`. When `key` is unknown
/// or a shot has no `series_index`, it is the first shot of the
/// `DEFAULT_SERIES_SIZE` chunk at list position `position`. `None` when no
/// recorded shot is in the series.
fn series_start(
    shots: &[CorrectionShot],
    key: Option<SeriesKey>,
    position: usize,
) -> Option<&CorrectionShot> {
    match key {
        Some(key) if shots.iter().all(|shot| shot.series_index.is_some()) => {
            shots.iter().find(|shot| series_key(shot) == Some(key))
        }
        _ => shots.get(position / DEFAULT_SERIES_SIZE * DEFAULT_SERIES_SIZE),
    }
}

/// A recorded shot as seen by the correction planner. The JSON form is a
/// station shot (`number`, `t_us`, `episode_start_us`, `x_mm`, `y_mm`, `run`,
/// `kind`, `series_index`); other fields are ignored.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct CorrectionShot {
    pub number: usize,
    /// Shot time (µs). A promoted shot has a higher number than the later
    /// shots, so the time gives the order, and not the number. Without the
    /// times of the shots, the number gives the order.
    #[serde(default)]
    pub t_us: i64,
    /// Start of the aiming episode that produced the shot (µs).
    #[serde(default)]
    pub episode_start_us: i64,
    pub x_mm: f64,
    pub y_mm: f64,
    /// The session actor's series (docs/12 §4): run, kind and
    /// `series_index`, as in `session_stats::SessionShot`. When a shot has
    /// no `series_index`, series are `DEFAULT_SERIES_SIZE` chunks in list
    /// order, as in the statistics.
    #[serde(default)]
    pub run: Option<usize>,
    #[serde(default)]
    pub kind: Option<ShotKind>,
    #[serde(default)]
    pub series_index: Option<u32>,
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
    /// The time of the first repositioned shot; `None` = the whole session.
    pub first_t_us: Option<i64>,
    /// Samples at or after this time move; `None` = the whole session.
    pub from_us: Option<i64>,
    /// |Δ| exceeds the ring-8 scoring radius S_8: the mount may have moved
    /// and the calibration wizard is recommended (FR-PAR-012).
    pub large: bool,
}

impl CorrectionPlan {
    /// True for the first repositioned shot and each shot after it in
    /// time. The number orders the shots of one time, as in the shot list.
    pub fn moves_shot(&self, t_us: i64, number: usize) -> bool {
        self.first_t_us
            .is_none_or(|first| (t_us, number) >= (first, self.first_shot))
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
/// `scope` (FR-CAL-014). `shots` are the recorded shots in time order
/// without deleted shots; the series scope starts at the first shot
/// of the last shot's series.
pub fn plan_last_shot_correction(
    target: &Target,
    zero_old: AimPosition,
    shots: &[CorrectionShot],
    click: AimPosition,
    scope: CorrectionScope,
) -> Result<CorrectionPlan, CorrectionError> {
    if scope == CorrectionScope::FromNow {
        return Err(CorrectionError::InvalidScope);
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
        .map_err(|_| CorrectionError::InvalidCoordinate)
        .and_then(valid_zero)?;
    let (dx, dy) = (click.x_mm - last.x_mm, click.y_mm - last.y_mm);
    let first = match scope {
        CorrectionScope::Series => {
            series_start(shots, series_key(last), shots.len() - 1).unwrap_or(last)
        }
        // `from_now` is refused above.
        CorrectionScope::FromShot | CorrectionScope::FromNow => last,
        CorrectionScope::Session => &shots[0],
    };
    let (first_shot, first_t_us, from_us) = if scope == CorrectionScope::Session {
        (1, None, None)
    } else {
        (first.number, Some(first.t_us), Some(first.episode_start_us))
    };
    Ok(CorrectionPlan {
        scope,
        shot_number: last.number,
        dx_mm: dx,
        dy_mm: dy,
        zero_x_mm: zero.x_mm,
        zero_y_mm: zero.y_mm,
        first_shot,
        first_t_us,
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
            "../../../data/targets/issf_10m_air_pistol.json"
        ))
        .expect("target")
    }

    fn shot_time(number: usize) -> i64 {
        number as i64 * 10_000_000 + 5_000_000
    }

    fn shots(count: usize) -> Vec<CorrectionShot> {
        (1..=count)
            .map(|number| CorrectionShot {
                number,
                t_us: shot_time(number),
                episode_start_us: number as i64 * 10_000_000,
                x_mm: 3.0,
                y_mm: -1.0,
                run: Some(0),
                kind: Some(ShotKind::Match),
                series_index: Some((number as u32 - 1) / 10 + 1),
            })
            .collect()
    }

    /// A zero outside `calibration.zero_mm` could be stored, and then each
    /// manual change of the zero was refused.
    #[test]
    fn fr_cal_011_a_zero_outside_the_settings_range_is_refused() {
        let at = |x_mm| AimPosition { x_mm, y_mm: 0.0 };
        let mut shots = shots(1);
        shots[0].x_mm = -400.0;
        let plan = |zero, click| {
            let scope = CorrectionScope::FromShot;
            plan_last_shot_correction(&target(), at(zero), &shots, at(click), scope)
                .map(|plan| plan.zero_x_mm)
        };
        assert_eq!(plan(0.0, 400.0), Err(CorrectionError::InvalidCoordinate));
        assert_eq!(plan(0.0, 100.0), Ok(500.0));
        assert_eq!(plan(1.0, 100.0), Err(CorrectionError::InvalidCoordinate));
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
            plan_last_shot_correction(&target(), zero, &shots(13), click, scope).expect("plan")
        };
        let from_shot = plan(CorrectionScope::FromShot);
        assert_eq!(from_shot.first_shot, 13);
        assert_eq!(from_shot.from_us, Some(130_000_000));
        assert!(
            from_shot.moves_shot(shot_time(13), 13) && !from_shot.moves_shot(shot_time(12), 12)
        );
        assert!(from_shot.moves_sample(130_000_000) && !from_shot.moves_sample(129_999_999));
        // AT-CAL-07: the current series moves, earlier series do not.
        let series = plan(CorrectionScope::Series);
        assert_eq!(series.first_shot, 11);
        assert_eq!(series.from_us, Some(110_000_000));
        assert!(series.moves_shot(shot_time(11), 11) && !series.moves_shot(shot_time(10), 10));
        let session = plan(CorrectionScope::Session);
        assert_eq!(session.first_shot, 1);
        assert_eq!(session.from_us, None);
        assert!(session.moves_sample(0));
    }

    /// FR-CAL-014, FR-SES-007: the series scope follows the session
    /// actor's series. Record 3 of series 1 is deleted (callers leave it
    /// out), so series 1 ends at record 11 and series 2 starts at record 12.
    #[test]
    fn fr_cal_014_series_scope_follows_the_session_actor_series_after_a_delete() {
        let zero = AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        };
        let mut recorded: Vec<CorrectionShot> = shots(13)
            .into_iter()
            .filter(|shot| shot.number != 3)
            .collect();
        for shot in &mut recorded {
            shot.series_index = Some(if shot.number <= 11 { 1 } else { 2 });
        }
        let series = |shots: &[CorrectionShot]| {
            plan_last_shot_correction(&target(), zero, shots, zero, CorrectionScope::Series)
                .expect("plan")
        };
        let plan = series(&recorded);
        assert_eq!(plan.first_shot, 12);
        assert_eq!(plan.from_us, Some(120_000_000));
        assert!(plan.moves_shot(shot_time(12), 12) && !plan.moves_shot(shot_time(11), 11));
        // Sighter series 1 and match series 1 are different series.
        let mut sighters = shots(2);
        for shot in &mut sighters {
            shot.kind = Some(ShotKind::Sighter);
        }
        let mut mixed = sighters;
        mixed.extend(shots(5).into_iter().map(|shot| CorrectionShot {
            number: shot.number + 2,
            ..shot
        }));
        assert_eq!(series(&mixed).first_shot, 3);
        // Without `series_index`, series are chunks of the shots in list
        // order, as in the statistics.
        for shot in &mut recorded {
            shot.series_index = None;
        }
        assert_eq!(series(&recorded).first_shot, 12);
        // The last shot of a full chunk is in this chunk.
        for (count, first) in [(1, 1), (10, 1), (11, 11), (20, 11), (21, 21)] {
            let mut list = shots(count);
            list.iter_mut().for_each(|shot| shot.series_index = None);
            assert_eq!(series(&list).first_shot, first, "{count} shots");
        }
        // The same when only some shots have one: the third ten of 25 shots.
        let mut some = shots(25);
        for shot in &mut some {
            shot.series_index = (shot.number == 25).then_some(3);
        }
        assert_eq!(series(&some).first_shot, 21);
        // A zero change moves the series of the next shot.
        let new = AimPosition {
            x_mm: 0.5,
            y_mm: 0.0,
        };
        let mut recorded = shots(13);
        for shot in &mut recorded {
            shot.series_index = Some(if shot.number <= 11 { 1 } else { 2 });
        }
        let zero_change = |next| {
            plan_zero_change(
                &target(),
                zero,
                new,
                &recorded,
                CorrectionScope::Series,
                next,
                999,
            )
            .expect("plan")
        };
        assert_eq!(
            zero_change(Some((Some(0), Some(ShotKind::Match), 2))).first_shot,
            12
        );
        let fresh = zero_change(Some((Some(0), Some(ShotKind::Match), 3)));
        assert_eq!((fresh.first_shot, fresh.from_us), (14, Some(999)));
    }

    /// FR-CAL-014, FR-SHOT-011: a promoted shot has the highest number and
    /// an earlier time. The scope follows the time.
    #[test]
    fn fr_cal_014_scopes_follow_the_time_of_a_promoted_shot() {
        let zero = AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        };
        // Record 13 is a promoted shot between the shots 4 and 5.
        let mut recorded = shots(12);
        let promoted = CorrectionShot {
            number: 13,
            t_us: 47_000_000,
            episode_start_us: 46_000_000,
            ..recorded[0]
        };
        recorded.insert(4, promoted);
        let plan = |shots: &[CorrectionShot], scope| {
            plan_last_shot_correction(&target(), zero, shots, zero, scope).expect("plan")
        };
        let last = plan(&recorded, CorrectionScope::FromShot);
        assert_eq!(last.shot_number, 12);
        assert!(!last.moves_shot(promoted.t_us, 13));
        assert!(last.moves_shot(shot_time(12), 12));
        let series = plan(&recorded, CorrectionScope::Series);
        assert!(!series.moves_shot(promoted.t_us, 13), "series 2 only");
        // The promoted shot is the corrected one: the later shots move.
        let own = plan(&recorded[..5], CorrectionScope::FromShot);
        assert_eq!((own.shot_number, own.from_us), (13, Some(46_000_000)));
        assert!(own.moves_shot(shot_time(5), 5) && !own.moves_shot(shot_time(4), 4));
    }

    #[test]
    fn fr_cal_012_nudge_and_numeric_entry_follow_the_schema() {
        let zero = AimPosition {
            x_mm: 1.0,
            y_mm: -1.0,
        };
        let nudge =
            |direction, step_mm| zero_after_change(zero, ZeroChange::Nudge { direction, step_mm });
        let up = nudge(NudgeArrow::Up, 0.5).expect("nudge");
        assert_eq!((up.x_mm, up.y_mm), (1.0, -0.5));
        let right = nudge(NudgeArrow::Right, 2.0).expect("nudge");
        assert_eq!((right.x_mm, right.y_mm), (3.0, -1.0));
        assert_eq!(
            nudge(NudgeArrow::Left, 0.3),
            Err(CorrectionError::InvalidStep)
        );
        let set = zero_after_change(
            zero,
            ZeroChange::Set {
                x_mm: -4.0,
                y_mm: 2.5,
            },
        )
        .expect("set");
        assert_eq!((set.x_mm, set.y_mm), (-4.0, 2.5));
        for x_mm in [600.0, f64::NAN] {
            assert_eq!(
                zero_after_change(zero, ZeroChange::Set { x_mm, y_mm: 0.0 }),
                Err(CorrectionError::InvalidCoordinate)
            );
        }
        let parsed: ZeroChange =
            serde_json::from_str(r#"{"kind":"nudge","direction":"down","step_mm":0.1}"#)
                .expect("json");
        assert_eq!(
            parsed,
            ZeroChange::Nudge {
                direction: NudgeArrow::Down,
                step_mm: 0.1
            }
        );
    }

    #[test]
    fn fr_cal_014_zero_change_scopes_from_now_series_and_session() {
        // Not 0: the plan has the difference of the two zeros.
        let old = AimPosition {
            x_mm: -1.0,
            y_mm: 0.25,
        };
        let new = AimPosition {
            x_mm: -0.5,
            y_mm: -0.5,
        };
        let plan = |scope, count| {
            let next = Some((Some(0), Some(ShotKind::Match), count as u32 / 10 + 1));
            plan_zero_change(&target(), old, new, &shots(count), scope, next, 999_000_000)
                .expect("plan")
        };
        let now = plan(CorrectionScope::FromNow, 13);
        assert_eq!((now.dx_mm, now.dy_mm), (0.5, -0.75));
        assert_eq!((now.zero_x_mm, now.zero_y_mm), (-0.5, -0.5));
        assert_eq!(now.first_shot, 14);
        assert!(!now.moves_shot(shot_time(13), 13) && now.moves_sample(999_000_000));
        assert!(!now.moves_sample(998_999_999));
        // The current series is the series of the next shot (14 → 11..20).
        let series = plan(CorrectionScope::Series, 13);
        assert_eq!(series.first_shot, 11);
        assert_eq!(series.from_us, Some(110_000_000));
        // After a completed series nothing recorded is in the next series.
        let fresh = plan(CorrectionScope::Series, 10);
        assert_eq!(fresh.first_shot, 11);
        assert_eq!(fresh.from_us, Some(999_000_000));
        let session = plan(CorrectionScope::Session, 3);
        assert_eq!((session.first_shot, session.from_us), (1, None));
        assert_eq!(
            plan(CorrectionScope::FromShot, 2).scope,
            CorrectionScope::FromNow
        );
        assert_eq!(plan(CorrectionScope::FromNow, 0).shot_number, 0);
        assert!(!plan(CorrectionScope::Session, 1).large);
        // A change is large above the limit, in each direction.
        let limit = large_correction_limit_mm(&target());
        let centre = AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        };
        for (x_mm, y_mm, large) in [
            (30.0, 0.0, true),
            (-30.0, 0.0, true),
            (0.0, 30.0, true),
            (0.0, -30.0, true),
            (limit, 0.0, false),
            (18.0, 18.0, true),
        ] {
            let new = AimPosition { x_mm, y_mm };
            let plan = plan_zero_change(
                &target(),
                centre,
                new,
                &[],
                CorrectionScope::FromNow,
                None,
                0,
            )
            .expect("plan");
            assert_eq!(plan.large, large, "{x_mm} {y_mm}");
        }
        for (x_mm, y_mm) in [(f64::NAN, 0.0), (0.0, f64::INFINITY)] {
            let old = AimPosition { x_mm, y_mm };
            let plan =
                plan_zero_change(&target(), old, new, &[], CorrectionScope::FromNow, None, 0);
            assert_eq!(plan, Err(CorrectionError::InvalidCoordinate));
        }
        assert_eq!(
            plan_last_shot_correction(&target(), old, &shots(1), old, CorrectionScope::FromNow),
            Err(CorrectionError::InvalidScope)
        );
    }

    #[test]
    fn fr_par_012_large_corrections_beyond_ring_8_are_flagged() {
        // AP: ring 8 Ø 43.5 mm, outward gauging, 4.5 mm pellet → S_8 = 24.0.
        assert!((large_correction_limit_mm(&target()) - 24.0).abs() < 1e-9);
        // The same rings with inward gauging: 21.75 mm - 2.25 mm.
        let inward = Target {
            gauging: "inward".into(),
            ..target()
        };
        assert!((large_correction_limit_mm(&inward) - 19.5).abs() < 1e-9);
        let zero = AimPosition {
            x_mm: 0.0,
            y_mm: 0.0,
        };
        let far = AimPosition {
            x_mm: 3.0 + 24.5,
            y_mm: -1.0,
        };
        let plan =
            plan_last_shot_correction(&target(), zero, &shots(1), far, CorrectionScope::FromShot)
                .expect("plan");
        assert!(plan.large);
        // The distance of the click from the shot counts, in each direction.
        let shot = shots(1)[0];
        for (dx, dy, large) in [
            (0.0, 24.5, true),
            (0.0, -24.5, true),
            (-24.5, 0.0, true),
            (18.0, 18.0, true),
            (0.0, 23.5, false),
            (0.0, 24.0, false),
            (16.0, -16.0, false),
        ] {
            let click = AimPosition {
                x_mm: shot.x_mm + dx,
                y_mm: shot.y_mm + dy,
            };
            let scope = CorrectionScope::FromShot;
            let plan =
                plan_last_shot_correction(&target(), zero, &shots(1), click, scope).expect("plan");
            assert!((plan.dx_mm - dx).abs() < 1e-9 && (plan.dy_mm - dy).abs() < 1e-9);
            assert_eq!(plan.large, large, "{dx} {dy}");
        }
        // A click can have up to 500 mm in each direction. The old zero keeps
        // the new zero in its own range, so only the click is refused.
        let plan_click = |x_mm: f64, y_mm: f64| {
            let zero = AimPosition {
                x_mm: if x_mm > 0.0 { -100.0 } else { 100.0 },
                y_mm: if y_mm > 0.0 { -100.0 } else { 100.0 },
            };
            let click = AimPosition { x_mm, y_mm };
            let scope = CorrectionScope::Session;
            plan_last_shot_correction(&target(), zero, &shots(1), click, scope)
        };
        for (x_mm, y_mm) in [
            (f64::NAN, 0.0),
            (0.0, f64::NAN),
            (500.1, 0.0),
            (-500.1, 0.0),
            (0.0, 500.1),
            (0.0, -500.1),
        ] {
            let refused = Err(CorrectionError::InvalidCoordinate);
            assert_eq!(plan_click(x_mm, y_mm), refused, "{x_mm} {y_mm}");
        }
        for (x_mm, y_mm) in [(500.0, 0.0), (-500.0, 0.0), (0.0, 500.0), (0.0, -500.0)] {
            assert!(plan_click(x_mm, y_mm).is_ok(), "{x_mm} {y_mm}");
        }
        assert_eq!(
            plan_last_shot_correction(&target(), zero, &[], zero, CorrectionScope::Session),
            Err(CorrectionError::NoShot)
        );
    }
}
