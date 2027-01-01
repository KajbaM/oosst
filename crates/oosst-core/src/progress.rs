//! History and progress across sessions (FR-HIST-002…004, docs/11 §6):
//! date grouping, personal bests and the training volume.

use crate::metrics::angles;
use crate::settings::ScoreMode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Days from 1970-01-01 of a `YYYY-MM-DD` date (proleptic Gregorian).
fn days(date: &str) -> Option<i64> {
    let mut parts = date.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// The `YYYY-MM-DD` date of a day number.
fn date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// One value of one session. `started_utc` (ISO-8601 UTC) and `id` give
/// the order of the sessions of one day (FR-HIST-002 "Time order").
#[derive(Clone, Debug, Deserialize)]
pub struct ProgressPoint {
    pub date: String,
    pub value: f64,
    #[serde(default)]
    pub started_utc: Option<String>,
    #[serde(default)]
    pub id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grouping {
    Session,
    Week,
    Month,
}

/// One point of the progress chart: the start day of the group, the
/// start time of the session (grouping `session` only), the number of
/// sessions and the mean value.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ProgressGroup {
    pub start: String,
    pub started_utc: Option<String>,
    pub n: usize,
    pub mean: f64,
}

/// Groups the values per session, ISO week (Monday) or month
/// (FR-HIST-002). The sessions are in the order of the day, the start time
/// and the id. Points with a date that does not parse are left out. `key`
/// is the value: the mean of a direction is a mean direction (docs/11 §4),
/// and a group whose directions cancel out is left out.
pub fn group(points: &[ProgressPoint], grouping: Grouping, key: &str) -> Vec<ProgressGroup> {
    let mut dated: Vec<(i64, &ProgressPoint)> = points
        .iter()
        .filter(|p| p.value.is_finite())
        .filter_map(|p| days(&p.date).map(|d| (d, p)))
        .collect();
    // ISO-8601 UTC times of one format sort as text (A15: total order).
    dated.sort_by(|(da, a), (db, b)| {
        (da, a.started_utc.as_deref(), a.id.as_deref()).cmp(&(
            db,
            b.started_utc.as_deref(),
            b.id.as_deref(),
        ))
    });
    if grouping == Grouping::Session {
        return dated
            .into_iter()
            .map(|(d, p)| ProgressGroup {
                start: date(d),
                started_utc: p.started_utc.clone(),
                n: 1,
                mean: p.value,
            })
            .collect();
    }
    let mut groups: BTreeMap<i64, Vec<f64>> = BTreeMap::new();
    for (d, p) in dated {
        let first_day = match grouping {
            // 1970-01-01 is a Thursday: Monday = (d + 3) mod 7 = 0.
            Grouping::Week => d - (d + 3).rem_euclid(7),
            _ => {
                let text = date(d);
                days(&format!("{}-01", &text[..7])).unwrap_or(d)
            }
        };
        groups.entry(first_day).or_default().push(p.value);
    }
    groups
        .into_iter()
        .filter_map(|(first_day, values)| {
            Some(ProgressGroup {
                start: date(first_day),
                started_utc: None,
                n: values.len(),
                mean: angles::mean(&values, angles::period_deg(key))?,
            })
        })
        .collect()
}

/// One saved session as the station's progress route gives it.
#[derive(Clone, Debug, Deserialize)]
pub struct ProgressEntry {
    pub id: String,
    pub date: String,
    #[serde(default)]
    pub discipline_id: Option<String>,
    #[serde(default)]
    pub preset_id: Option<String>,
    #[serde(default)]
    pub preset_name: Option<String>,
    #[serde(default)]
    pub fire_mode: Option<String>,
    /// The dry shots of `shots` (FR-SHOT-015). `None` for an entry without
    /// this field: then the session fire mode counts for all shots.
    #[serde(default)]
    pub dry_shots: Option<u32>,
    /// Each shot fired that counts, with the sighters (the training volume).
    pub shots: u32,
    /// The shots of `total_tenths` and `series_tenths`: match shots, else
    /// practice shots (FR-HIST-003). `None` in an entry without this field:
    /// then `shots`.
    #[serde(default)]
    pub result_shots: Option<u32>,
    pub total_tenths: u64,
    #[serde(default)]
    pub series_tenths: Vec<u64>,
    /// The same totals in whole points (FR-SCO-010). `None` in an entry
    /// without these fields: it has no integer best.
    #[serde(default)]
    pub total_int: Option<u64>,
    #[serde(default)]
    pub series_int: Option<Vec<u64>>,
    #[serde(default)]
    pub complete: bool,
}

impl ProgressEntry {
    /// The total and the series totals in the score mode, in tenths. In the
    /// integer mode they are ten times the whole points.
    pub fn totals(&self, mode: ScoreMode) -> (Option<u64>, Vec<u64>) {
        match mode {
            ScoreMode::Decimal => (Some(self.total_tenths), self.series_tenths.clone()),
            ScoreMode::Integer => (
                self.total_int.map(|total| total * 10),
                self.series_int
                    .iter()
                    .flatten()
                    .map(|total| total * 10)
                    .collect(),
            ),
        }
    }
}

/// A best value with its session.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Best {
    pub tenths: f64,
    pub session_id: String,
    pub date: String,
}

/// The personal bests of one discipline and preset (FR-HIST-003).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PersonalBests {
    pub discipline_id: Option<String>,
    pub preset_id: Option<String>,
    pub preset_name: Option<String>,
    pub best_total: Option<Best>,
    pub best_series: Option<Best>,
    pub best_average_10: Option<Best>,
}

fn better(best: &mut Option<Best>, tenths: f64, entry: &ProgressEntry) {
    let earlier = |b: &Best| (days(&entry.date), &entry.id) < (days(&b.date), &b.session_id);
    if best
        .as_ref()
        .is_none_or(|b| tenths > b.tenths || (tenths == b.tenths && earlier(b)))
    {
        *best = Some(Best {
            tenths,
            session_id: entry.id.clone(),
            date: entry.date.clone(),
        });
    }
}

/// The best total (complete sessions), best series and best average per
/// 10 shots per discipline and preset, in the score mode (FR-SCO-010); ties
/// keep the earliest session.
pub fn personal_bests(entries: &[ProgressEntry], mode: ScoreMode) -> Vec<PersonalBests> {
    let mut groups: BTreeMap<(Option<String>, Option<String>), PersonalBests> = BTreeMap::new();
    for entry in entries {
        let key = (entry.discipline_id.clone(), entry.preset_id.clone());
        let bests = groups.entry(key).or_insert_with(|| PersonalBests {
            discipline_id: entry.discipline_id.clone(),
            preset_id: entry.preset_id.clone(),
            preset_name: entry.preset_name.clone(),
            best_total: None,
            best_series: None,
            best_average_10: None,
        });
        let shots = entry.result_shots.unwrap_or(entry.shots);
        let (total, series_totals) = entry.totals(mode);
        if let Some(series) = series_totals.iter().max() {
            better(&mut bests.best_series, *series as f64, entry);
        }
        let Some(total) = total else { continue };
        if entry.complete && shots > 0 {
            better(&mut bests.best_total, total as f64, entry);
        }
        if shots >= 10 {
            better(
                &mut bests.best_average_10,
                total as f64 * 10.0 / f64::from(shots),
                entry,
            );
        }
    }
    groups.into_values().collect()
}

/// Shots of one day.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DayShots {
    pub date: String,
    pub shots: u32,
}

/// The training volume of the last weeks (FR-HIST-004).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TrainingVolume {
    pub from: String,
    pub to: String,
    /// Days with shots, in date order.
    pub days: Vec<DayShots>,
    pub dry_pct: f64,
    pub live_pct: f64,
}

/// Shots per day from `today` back `weeks` weeks, and the dry and live
/// share of the shots with a fire mode. A session with `dry_shots` counts
/// each shot by its label; another session counts all its shots with its
/// fire mode (FR-SHOT-015).
pub fn training_volume(entries: &[ProgressEntry], today: &str, weeks: u32) -> TrainingVolume {
    let end = days(today).unwrap_or(0);
    let start = end - i64::from(weeks) * 7;
    let mut per_day: BTreeMap<i64, u32> = BTreeMap::new();
    let (mut dry, mut live) = (0_u64, 0_u64);
    for entry in entries {
        let Some(day) = days(&entry.date).filter(|d| (start..=end).contains(d)) else {
            continue;
        };
        *per_day.entry(day).or_insert(0) += entry.shots;
        match (entry.dry_shots, entry.fire_mode.as_deref()) {
            (_, None) => {}
            (Some(dry_shots), Some(_)) => {
                let dry_shots = dry_shots.min(entry.shots);
                dry += u64::from(dry_shots);
                live += u64::from(entry.shots - dry_shots);
            }
            (None, Some("dry")) => dry += u64::from(entry.shots),
            (None, Some("air" | "cartridge")) => live += u64::from(entry.shots),
            (None, Some(_)) => {}
        }
    }
    let total = (dry + live).max(1) as f64;
    TrainingVolume {
        from: date(start),
        to: date(end),
        days: per_day
            .into_iter()
            .filter(|(_, shots)| *shots > 0)
            .map(|(day, shots)| DayShots {
                date: date(day),
                shots,
            })
            .collect(),
        dry_pct: 100.0 * dry as f64 / total,
        live_pct: 100.0 * live as f64 / total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(date: &str, value: f64) -> ProgressPoint {
        ProgressPoint {
            date: date.into(),
            value,
            started_utc: None,
            id: None,
        }
    }

    fn session(id: &str, started_utc: &str, value: f64) -> ProgressPoint {
        ProgressPoint {
            date: started_utc[..10].into(),
            value,
            started_utc: Some(started_utc.into()),
            id: Some(id.into()),
        }
    }

    /// FR-HIST-002 "Time order": the station lists the sessions newest
    /// first; the points are in start-time order, then in id order.
    #[test]
    fn fr_hist_002_session_points_in_start_time_order() {
        let points = [
            session("c", "2026-11-04T18:00:00.000Z", 3.0),
            session("b", "2026-11-04T09:00:00.000Z", 2.0),
            session("a", "2026-11-03T12:00:00.000Z", 1.0),
        ];
        let groups = group(&points, Grouping::Session, "average");
        assert_eq!(
            groups
                .iter()
                .map(|g| (g.start.as_str(), g.started_utc.as_deref(), g.mean))
                .collect::<Vec<_>>(),
            vec![
                ("2026-11-03", Some("2026-11-03T12:00:00.000Z"), 1.0),
                ("2026-11-04", Some("2026-11-04T09:00:00.000Z"), 2.0),
                ("2026-11-04", Some("2026-11-04T18:00:00.000Z"), 3.0),
            ]
        );
        // The same start time: the session id decides.
        let tie = [
            session("y", "2026-11-04T09:00:00.000Z", 2.0),
            session("x", "2026-11-04T09:00:00.000Z", 1.0),
        ];
        let means: Vec<f64> = group(&tie, Grouping::Session, "average")
            .iter()
            .map(|g| g.mean)
            .collect();
        assert_eq!(means, vec![1.0, 2.0]);
        // A week or a month group has no start time.
        assert!(group(&points, Grouping::Week, "average")
            .iter()
            .all(|g| g.started_utc.is_none()));
    }

    #[test]
    fn fr_hist_002_mean_of_directions() {
        let points = [point("2026-11-02", 350.0), point("2026-11-03", 20.0)];
        let week = &group(&points, Grouping::Week, "dir_deg")[0];
        assert!((week.mean - 5.0).abs() < 1e-9);
        let opposite = [point("2026-11-02", 0.0), point("2026-11-03", 180.0)];
        assert!(group(&opposite, Grouping::Week, "dir_deg").is_empty());
    }

    #[test]
    fn fr_hist_002_group_by_week_and_month() {
        let points = [
            point("2026-11-04", 10.2),
            point("2026-11-02", 9.8),
            point("2026-11-09", 10.0),
        ];
        let weeks = group(&points, Grouping::Week, "average");
        let rows: Vec<(String, usize, f64)> = weeks
            .iter()
            .map(|g| (g.start.clone(), g.n, g.mean))
            .collect();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].0.as_str(), rows[0].1), ("2026-11-02", 2));
        assert!((rows[0].2 - 10.0).abs() < 1e-9);
        assert_eq!((rows[1].0.as_str(), rows[1].1), ("2026-11-09", 1));
        let months = group(&points, Grouping::Month, "average");
        assert_eq!(months.len(), 1);
        assert_eq!(months[0].start, "2026-11-01");
        let sessions = group(&points, Grouping::Session, "average");
        assert_eq!(
            sessions
                .iter()
                .map(|g| g.start.as_str())
                .collect::<Vec<_>>(),
            vec!["2026-11-02", "2026-11-04", "2026-11-09"]
        );
        // A Sunday belongs to the week of the Monday before it.
        assert_eq!(
            group(&[point("2026-11-08", 1.0)], Grouping::Week, "average")[0].start,
            "2026-11-02"
        );
        assert!(group(&[point("bad", 1.0)], Grouping::Week, "average").is_empty());
    }

    fn entry(
        id: &str,
        date: &str,
        total: u64,
        shots: u32,
        series: &[u64],
        complete: bool,
    ) -> ProgressEntry {
        ProgressEntry {
            id: id.into(),
            date: date.into(),
            discipline_id: Some("ap10".into()),
            preset_id: Some("issf_ap_qual".into()),
            preset_name: Some("ISSF AP qualification".into()),
            fire_mode: Some("air".into()),
            dry_shots: None,
            result_shots: None,
            shots,
            total_tenths: total,
            series_tenths: series.to_vec(),
            total_int: None,
            series_int: None,
            complete,
        }
    }

    /// FR-HIST-003: the average uses the shots of the total. The sighters
    /// are only in the training volume.
    #[test]
    fn fr_hist_003_sighters_do_not_change_the_bests() {
        let mut session = entry("a", "2026-12-20", 950, 25, &[950], true);
        session.result_shots = Some(10);
        let bests = personal_bests(&[session.clone()], ScoreMode::Decimal);
        let average = bests[0].best_average_10.as_ref().expect("average");
        assert!((average.tenths - 950.0).abs() < 1e-9);
        assert_eq!(
            training_volume(&[session.clone()], "2026-12-21", 1).days[0].shots,
            25
        );
        // A session with only sighters has no best.
        session.result_shots = Some(0);
        session.series_tenths.clear();
        let bests = personal_bests(&[session], ScoreMode::Decimal);
        assert_eq!(bests[0].best_total, None);
        assert_eq!(bests[0].best_average_10, None);
    }

    #[test]
    fn fr_hist_003_personal_bests() {
        let entries = [
            entry(
                "a",
                "2026-11-02",
                5704,
                60,
                &[986, 950, 940, 942, 943, 943],
                true,
            ),
            entry(
                "b",
                "2026-11-09",
                5751,
                60,
                &[960, 961, 955, 958, 957, 960],
                true,
            ),
            // An incomplete session never gives the best total.
            entry("c", "2026-11-10", 5900, 60, &[980], false),
        ];
        let bests = personal_bests(&entries, ScoreMode::Decimal);
        assert_eq!(bests.len(), 1);
        let b = &bests[0];
        assert_eq!(
            b.best_total
                .as_ref()
                .map(|t| (t.tenths, t.session_id.as_str())),
            Some((5751.0, "b"))
        );
        assert_eq!(
            b.best_series
                .as_ref()
                .map(|t| (t.tenths, t.session_id.as_str())),
            Some((986.0, "a"))
        );
        let average = b.best_average_10.as_ref().expect("average");
        assert!(
            (average.tenths - 5900.0 / 6.0).abs() < 1e-9,
            "{}",
            average.tenths
        );
        assert_eq!(average.session_id, "c");
    }

    /// FR-SCO-010 "Integer bests": the whole points decide, so the best
    /// session can be another one than in the decimal mode.
    #[test]
    fn fr_sco_010_integer_bests() {
        let mut a = entry("a", "2026-11-02", 1959, 20, &[983, 976], true);
        (a.total_int, a.series_int) = (Some(188), Some(vec![95, 93]));
        let mut b = entry("b", "2026-11-09", 1950, 20, &[975, 975], true);
        (b.total_int, b.series_int) = (Some(190), Some(vec![94, 96]));
        // An entry without the integer values has no integer best.
        let c = entry("c", "2026-11-10", 2100, 20, &[1050, 1050], true);
        let best = |best: &Option<Best>| best.as_ref().map(|b| (b.tenths, b.session_id.clone()));
        let entries = [a, b, c];
        let bests = &personal_bests(&entries[..2], ScoreMode::Decimal)[0];
        assert_eq!(best(&bests.best_total), Some((1959.0, "a".into())));
        let bests = &personal_bests(&entries, ScoreMode::Integer)[0];
        assert_eq!(best(&bests.best_total), Some((1900.0, "b".into())));
        assert_eq!(best(&bests.best_series), Some((960.0, "b".into())));
        assert_eq!(best(&bests.best_average_10), Some((950.0, "b".into())));
    }

    #[test]
    fn fr_hist_004_training_volume() {
        let mut entries = vec![
            entry("a", "2026-11-02", 0, 40, &[], true),
            entry("b", "2026-11-02", 0, 20, &[], true),
            entry("c", "2026-11-04", 0, 30, &[], true),
            // Older than 26 weeks: left out.
            entry("d", "2025-01-01", 0, 99, &[], true),
        ];
        entries[0].fire_mode = Some("dry".into());
        entries[1].fire_mode = Some("dry".into());
        let volume = training_volume(&entries, "2026-11-20", 26);
        assert_eq!(
            volume
                .days
                .iter()
                .map(|d| (d.date.as_str(), d.shots))
                .collect::<Vec<_>>(),
            vec![("2026-11-02", 60), ("2026-11-04", 30)]
        );
        assert!((volume.dry_pct - 200.0 / 3.0).abs() < 1e-9);
        assert!((volume.live_pct - 100.0 / 3.0).abs() < 1e-9);
        assert_eq!(volume.from, "2026-05-22");
    }

    /// FR-SHOT-015: an entry with `dry_shots` counts each shot by its
    /// label; an entry without it counts with the session fire mode.
    #[test]
    fn fr_shot_015_training_volume_counts_each_shot_label() {
        let mut entries = vec![
            entry("a", "2026-11-02", 0, 40, &[], true),
            entry("b", "2026-11-03", 0, 20, &[], true),
            entry("c", "2026-11-04", 0, 10, &[], true),
        ];
        entries[0].fire_mode = Some("mixed".into());
        entries[0].dry_shots = Some(30);
        entries[2].fire_mode = None;
        let volume = training_volume(&entries, "2026-11-20", 26);
        // 30 dry; 10 live of `a` and 20 of the older `air` session `b`.
        // `c` has no fire mode and counts only in the days.
        assert!((volume.dry_pct - 50.0).abs() < 1e-9, "{volume:?}");
        assert!((volume.live_pct - 50.0).abs() < 1e-9, "{volume:?}");
        assert_eq!(volume.days.len(), 3);
    }
}
