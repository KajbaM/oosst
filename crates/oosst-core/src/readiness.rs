//! Readiness checklist rules (FR-PRO-003, FR-CAL-016; docs/13 §3). The
//! station collects the facts (device states, the calibration version, the
//! free space) and this module decides each item. The core has no clock,
//! so the caller gives the current time.

use crate::settings::ScaleMode;
use serde::Serialize;

/// One warning of the calibration item (FR-CAL-016).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CalibrationWarning {
    /// The equipment has no calibration version for the target.
    Missing,
    /// The current version is older than `ui.footer.calibration_age_warn_days`.
    Old { age_days: u32 },
    /// The equipment has a calibration for another target, but not for this
    /// one: the target changed since the last calibration.
    TargetChanged,
    /// The camera has no scale for the target at its image size, so it
    /// gives no aim and the station refuses a camera session.
    ScaleMissing,
    /// The scale mode is not `locked` (or `manual`) with a scale.
    ScaleNotLocked,
    /// The black of the target does not have the diameter of the scale lock,
    /// so all positions have a wrong size.
    TargetSize,
}

impl CalibrationWarning {
    /// The camera session cannot run, or its positions are wrong.
    pub fn is_failure(&self) -> bool {
        !matches!(self, Self::Old { .. } | Self::ScaleNotLocked)
    }
}

/// The facts of the calibration item.
#[derive(Clone, Debug, PartialEq)]
pub struct CalibrationFacts {
    /// Creation time of the current version, Unix seconds. `None` without a
    /// version.
    pub version_created_s: Option<i64>,
    pub scale_mode: ScaleMode,
    pub s_locked: Option<f64>,
    /// The equipment has a calibration version for another target.
    pub other_target_calibrated: bool,
    /// The camera has a scale for the target at its image size. True
    /// without a selected camera.
    pub has_scale: bool,
    /// The radius of the black at the scale lock, mm.
    pub r_ref_mm: Option<f64>,
    /// The radius of the black of the target now, mm.
    pub black_radius_mm: Option<f64>,
}

/// A smaller difference of the two radii is not a change of the target, mm.
const TARGET_SIZE_TOLERANCE_MM: f64 = 0.01;

/// The warnings of the calibration item at `now_s` (Unix seconds), in the
/// order missing or target changed, old, scale missing or not locked, target
/// size.
pub fn calibration_warnings(
    facts: &CalibrationFacts,
    now_s: i64,
    max_age_days: u32,
) -> Vec<CalibrationWarning> {
    let mut out = Vec::new();
    let Some(created_s) = facts.version_created_s else {
        out.push(if facts.other_target_calibrated {
            CalibrationWarning::TargetChanged
        } else {
            CalibrationWarning::Missing
        });
        return out;
    };
    let age_days =
        u32::try_from(now_s.saturating_sub(created_s).max(0) / 86_400).unwrap_or(u32::MAX);
    if age_days > max_age_days {
        out.push(CalibrationWarning::Old { age_days });
    }
    let locked = matches!(facts.scale_mode, ScaleMode::Locked | ScaleMode::Manual)
        && facts.s_locked.is_some_and(|s| s.is_finite() && s > 0.0);
    if !facts.has_scale {
        out.push(CalibrationWarning::ScaleMissing);
    } else if !locked {
        out.push(CalibrationWarning::ScaleNotLocked);
    }
    if let (true, Some(locked_mm), Some(black_mm)) = (locked, facts.r_ref_mm, facts.black_radius_mm)
    {
        if (locked_mm - black_mm).abs() > TARGET_SIZE_TOLERANCE_MM {
            out.push(CalibrationWarning::TargetSize);
        }
    }
    out
}

/// True when the free space is below `storage.min_free_mb` (FR-PRO-003).
pub fn disk_low(free_bytes: u64, min_free_mb: u32) -> bool {
    free_bytes < u64::from(min_free_mb) * 1024 * 1024
}

/// The station stops the recording below this room (NFR-REL-014). The rest
/// is for the end of the session, for deletes and for the settings.
pub const STOP_ROOM_BYTES: u64 = 64 * 1024 * 1024;

/// The station records again from this room (NFR-REL-014). The difference
/// prevents a session that starts and stops again after some seconds.
pub const START_ROOM_BYTES: u64 = 96 * 1024 * 1024;

/// True when the disk has no room to record (NFR-REL-014). `was_low` is
/// the last result.
pub fn room_low(room_bytes: u64, was_low: bool) -> bool {
    room_bytes
        < if was_low {
            START_ROOM_BYTES
        } else {
            STOP_ROOM_BYTES
        }
}

/// Unix seconds of an RFC 3339 UTC time such as `2026-11-24T10:00:00Z` or
/// `2026-11-24T10:00:00.123Z`. `None` for another form.
pub fn unix_seconds(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    if bytes.len() < 20 || bytes[4] != b'-' || bytes[7] != b'-' || bytes[10] != b'T' {
        return None;
    }
    if bytes[13] != b':' || bytes[16] != b':' || !text.ends_with('Z') {
        return None;
    }
    let number = |range: std::ops::Range<usize>| text.get(range)?.parse::<i64>().ok();
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    let fraction = &text[19..text.len() - 1];
    if !(fraction.is_empty()
        || (fraction.starts_with('.')
            && fraction.len() > 1
            && fraction[1..].bytes().all(|b| b.is_ascii_digit())))
    {
        return None;
    }
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    // Days from 1970-01-01 (civil-from-days inverse, proleptic Gregorian).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400;

    fn facts(
        created: Option<i64>,
        mode: ScaleMode,
        s: Option<f64>,
        other: bool,
    ) -> CalibrationFacts {
        CalibrationFacts {
            version_created_s: created,
            scale_mode: mode,
            s_locked: s,
            other_target_calibrated: other,
            has_scale: true,
            r_ref_mm: None,
            black_radius_mm: None,
        }
    }

    /// The image size changed after the scale lock, or the camera has no
    /// scale: the station refuses a camera session, so the item fails.
    #[test]
    fn fr_cal_016_a_missing_scale_and_another_target_size_fail() {
        let locked = CalibrationFacts {
            r_ref_mm: Some(29.75),
            black_radius_mm: Some(29.75),
            ..facts(Some(0), ScaleMode::Locked, Some(1.7), false)
        };
        assert!(calibration_warnings(&locked, 0, 14).is_empty());
        let no_scale = CalibrationFacts {
            has_scale: false,
            ..locked.clone()
        };
        assert_eq!(
            calibration_warnings(&no_scale, 0, 14),
            [CalibrationWarning::ScaleMissing]
        );
        let corrected_target = CalibrationFacts {
            black_radius_mm: Some(15.0),
            ..locked
        };
        assert_eq!(
            calibration_warnings(&corrected_target, 0, 14),
            [CalibrationWarning::TargetSize]
        );
        assert!(CalibrationWarning::ScaleMissing.is_failure());
        assert!(CalibrationWarning::TargetSize.is_failure());
        assert!(!CalibrationWarning::ScaleNotLocked.is_failure());
    }

    #[test]
    fn fr_cal_016_fresh_locked_calibration_has_no_warning() {
        let now = 100 * DAY;
        let fresh = facts(Some(now - 14 * DAY), ScaleMode::Locked, Some(1.7), false);
        assert!(calibration_warnings(&fresh, now, 14).is_empty());
    }

    #[test]
    fn fr_cal_016_old_calibration_and_unlocked_scale_warn() {
        let now = 100 * DAY;
        let old = facts(Some(now - 15 * DAY), ScaleMode::Auto, None, false);
        assert_eq!(
            calibration_warnings(&old, now, 14),
            vec![
                CalibrationWarning::Old { age_days: 15 },
                CalibrationWarning::ScaleNotLocked
            ]
        );
        let locked_without_scale = facts(Some(now), ScaleMode::Locked, None, false);
        assert_eq!(
            calibration_warnings(&locked_without_scale, now, 14),
            vec![CalibrationWarning::ScaleNotLocked]
        );
        let manual = facts(Some(now), ScaleMode::Manual, Some(2.0), false);
        assert!(calibration_warnings(&manual, now, 14).is_empty());
    }

    #[test]
    fn fr_cal_016_missing_and_target_changed() {
        let none = facts(None, ScaleMode::Auto, None, false);
        assert_eq!(
            calibration_warnings(&none, 0, 14),
            vec![CalibrationWarning::Missing]
        );
        let other = facts(None, ScaleMode::Auto, None, true);
        assert_eq!(
            calibration_warnings(&other, 0, 14),
            vec![CalibrationWarning::TargetChanged]
        );
    }

    #[test]
    fn fr_pro_003_disk_low_below_the_limit() {
        assert!(disk_low(1023 * 1024 * 1024, 1024));
        assert!(!disk_low(1024 * 1024 * 1024, 1024));
        assert!(!disk_low(0, 0));
    }

    /// NFR-REL-014: the recording stops below 64 MB and starts from 96 MB.
    #[test]
    fn nfr_rel_014_room_low_has_a_stop_and_a_start_limit() {
        assert!(!room_low(STOP_ROOM_BYTES, false));
        assert!(room_low(STOP_ROOM_BYTES - 1, false));
        assert!(room_low(START_ROOM_BYTES - 1, true));
        assert!(!room_low(START_ROOM_BYTES, true));
    }

    #[test]
    fn fr_cal_016_parses_rfc_3339_utc_times() {
        assert_eq!(unix_seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(unix_seconds("2000-03-01T00:00:00Z"), Some(951_868_800));
        assert_eq!(
            unix_seconds("2026-11-24T10:00:00.123Z"),
            Some(1_795_514_400)
        );
        assert_eq!(unix_seconds("2026-11-24 10:00:00Z"), None);
        assert_eq!(unix_seconds("2026-11-24T10:00:00+01:00"), None);
        assert_eq!(unix_seconds("2026-13-24T10:00:00Z"), None);
        assert_eq!(unix_seconds("2026-11-24T10:00:00.Z"), None);
    }
}
