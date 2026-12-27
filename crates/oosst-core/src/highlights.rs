//! The highlights of a session for the share image (FR-REP-010, docs/11
//! §6.1). The rule finds what went well in this session and puts the
//! strongest point first, so a beginner and a champion both get a good
//! image. Each highlight is a fact from the stored shots: the rule changes
//! no value and leaves out a value that says little good.
//!
//! Each highlight has a weight from 0 to 100. The weight only sorts; it is
//! not a value for the user.

use crate::progress::ProgressEntry;
use crate::session_stats::{
    session_statistics, MetricRow, SessionShot, SessionStatistics, SessionStatsOptions,
};
use serde::{Deserialize, Serialize};

/// The other sessions that a personal best needs. A best of two sessions
/// says little.
pub const BEST_MIN_SESSIONS: usize = 3;
/// The shots that an average, a personal best and "each shot" need.
pub const AVERAGE_MIN_SHOTS: usize = 10;
/// The shortest run of tens that is a highlight.
pub const RUN_MIN_SHOTS: usize = 3;
/// The highlights of the image: the headline and the others.
pub const MAX_HIGHLIGHTS: usize = 5;
/// The second half is better than the first by this mean, tenths.
const FINISH_MIN_TENTHS: f64 = 2.0;
/// Below this score, the best shot is not a point to show, tenths.
const BEST_SHOT_MIN_TENTHS: u16 = 50;
/// The highest score of a shot, tenths.
const PERFECT_TENTHS: u16 = 109;

/// What a highlight tells. The page has the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HighlightKind {
    /// The best mean per shot of all sessions, tenths.
    BestAverageEver,
    /// The best series of all sessions, tenths.
    BestSeriesEver,
    /// A shot with 10.9, tenths.
    PerfectShot,
    /// The best shot, tenths.
    BestShot,
    /// Tens one after the other, shots.
    TensInARow,
    /// Each shot has the ring of `value` or a higher one.
    EachShotAtLeast,
    /// Tens, shots.
    Tens,
    /// Inner tens, shots.
    InnerTens,
    /// The best series, tenths.
    BestSeries,
    /// The mean per shot, tenths.
    Average,
    /// The mean time in the 10.0 zone in the control time, percent.
    Hold,
    /// The second half against the first half, tenths per shot.
    StrongFinish,
    /// The shots of the session.
    Shots,
}

/// One highlight. The unit of `value` is in [`HighlightKind`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Highlight {
    pub kind: HighlightKind,
    pub value: f64,
    #[serde(skip)]
    weight: f64,
}

/// The input: the result shots in shot order, their metric rows, and the
/// progress entries of the same shooter.
#[derive(Clone, Debug, Deserialize)]
pub struct HighlightsInput {
    pub session_id: String,
    pub shots: Vec<SessionShot>,
    #[serde(default)]
    pub rows: Vec<MetricRow>,
    #[serde(default)]
    pub history: Vec<ProgressEntry>,
}

/// The highlights, the strongest one first, and the shot of the image.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Highlights {
    pub highlights: Vec<Highlight>,
    /// The record number of the best shot. The earliest one of equal shots.
    pub best_shot: u32,
    /// The score of the best shot, tenths.
    pub best_tenths: u16,
}

/// The highlights of a session. `None` without a shot.
pub fn session_highlights(input: &HighlightsInput) -> Option<Highlights> {
    let options = SessionStatsOptions::default();
    let statistics = session_statistics(&input.shots, &input.rows, &options).ok()?;
    let score = statistics.score.as_ref()?;
    let mut found = Vec::new();
    let mut add = |kind, value: f64, weight: f64| {
        found.push(Highlight {
            kind,
            value,
            weight,
        });
    };

    personal_bests(input, &statistics, &mut add);
    shots_in_the_ten(&input.shots, &mut add);

    let best = f64::from(score.best_tenths);
    if score.best_tenths >= PERFECT_TENTHS {
        add(HighlightKind::PerfectShot, best, 90.0);
    } else if score.best_tenths >= BEST_SHOT_MIN_TENTHS {
        // 9.0 gives 30, 10.8 gives 66.
        add(
            HighlightKind::BestShot,
            best,
            ramp(best, 90.0, 108.0, 30.0, 66.0),
        );
    }

    let shots = input.shots.len();
    if shots >= AVERAGE_MIN_SHOTS {
        // Below 8.0 the average is not a point to show.
        if score.mean_tenths >= 80.0 {
            let weight = ramp(score.mean_tenths, 80.0, 104.0, 34.0, 86.0);
            add(HighlightKind::Average, score.mean_tenths, weight);
        }
        let trend = &statistics.trend;
        if let (Some(first), Some(second)) =
            (trend.first_half_avg_tenths, trend.second_half_avg_tenths)
        {
            let gain = second - first;
            if gain >= FINISH_MIN_TENTHS {
                let weight = ramp(gain, FINISH_MIN_TENTHS, 10.0, 52.0, 68.0);
                add(HighlightKind::StrongFinish, gain, weight);
            }
        }
        if let Some(hold) = mean_hold(input).filter(|pct| *pct >= 50.0) {
            add(
                HighlightKind::Hold,
                hold,
                ramp(hold, 50.0, 95.0, 45.0, 80.0),
            );
        }
    }
    // The best of one series is the total, so it needs two of them.
    let complete = statistics.series.iter().filter(|series| series.complete);
    if complete.clone().count() >= 2 {
        let best = complete.max_by(|a, b| a.average_tenths.total_cmp(&b.average_tenths));
        if let Some(series) = best.filter(|series| series.average_tenths >= 80.0) {
            let weight = ramp(series.average_tenths, 80.0, 104.0, 36.0, 82.0);
            add(
                HighlightKind::BestSeries,
                series.total_tenths as f64,
                weight,
            );
        }
    }
    add(
        HighlightKind::Shots,
        shots as f64,
        ramp(shots as f64, 1.0, 120.0, 20.0, 60.0),
    );

    // A stable sort: equal weights keep the order above.
    found.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    found.truncate(MAX_HIGHLIGHTS);
    Some(Highlights {
        highlights: found,
        best_shot: score.best_shot,
        best_tenths: score.best_tenths,
    })
}

/// A straight line from (`from`, `low`) to (`to`, `high`), with limits.
fn ramp(value: f64, from: f64, to: f64, low: f64, high: f64) -> f64 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    low + part * (high - low)
}

/// The runs and the numbers of tens, and the lowest ring of the session.
fn shots_in_the_ten(shots: &[SessionShot], add: &mut impl FnMut(HighlightKind, f64, f64)) {
    let (mut run, mut longest) = (0_usize, 0_usize);
    for shot in shots {
        run = if shot.score_int >= 10 { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    if longest >= RUN_MIN_SHOTS {
        let weight = ramp(longest as f64, 3.0, 10.0, 60.0, 92.0);
        add(HighlightKind::TensInARow, longest as f64, weight);
    }
    let tens = shots.iter().filter(|shot| shot.score_int >= 10).count();
    let share = tens as f64 / shots.len().max(1) as f64;
    // All tens are the run of tens already.
    if tens >= RUN_MIN_SHOTS && tens > longest {
        add(
            HighlightKind::Tens,
            tens as f64,
            ramp(share, 0.0, 0.8, 42.0, 78.0),
        );
    }
    let inner = shots.iter().filter(|shot| shot.inner_ten).count();
    if inner >= RUN_MIN_SHOTS {
        let share = inner as f64 / shots.len() as f64;
        add(
            HighlightKind::InnerTens,
            inner as f64,
            ramp(share, 0.0, 0.5, 40.0, 76.0),
        );
    }
    let lowest = shots.iter().map(|shot| shot.score_int).min().unwrap_or(0);
    if shots.len() >= AVERAGE_MIN_SHOTS && (7..10).contains(&lowest) {
        let weight = ramp(f64::from(lowest), 7.0, 9.0, 44.0, 84.0);
        add(HighlightKind::EachShotAtLeast, f64::from(lowest), weight);
    }
}

/// The average and the best series against the other sessions with the same
/// discipline, preset and fire mode.
fn personal_bests(
    input: &HighlightsInput,
    statistics: &SessionStatistics,
    add: &mut impl FnMut(HighlightKind, f64, f64),
) {
    let shots_of = |entry: &ProgressEntry| entry.result_shots.unwrap_or(entry.shots) as usize;
    let Some(this) = input.history.iter().find(|e| e.id == input.session_id) else {
        return;
    };
    let others: Vec<&ProgressEntry> = input
        .history
        .iter()
        .filter(|entry| {
            entry.id != this.id
                && entry.discipline_id == this.discipline_id
                && entry.preset_id == this.preset_id
                && entry.fire_mode == this.fire_mode
                && shots_of(entry) >= AVERAGE_MIN_SHOTS
        })
        .collect();
    // Sighters are not a result, so a session with only sighters has no best.
    if others.len() < BEST_MIN_SESSIONS || shots_of(this) < AVERAGE_MIN_SHOTS {
        return;
    }
    if let Some(score) = &statistics.score {
        let best = others
            .iter()
            .map(|entry| entry.total_tenths as f64 / shots_of(entry) as f64)
            .fold(0.0, f64::max);
        if score.mean_tenths > best {
            add(HighlightKind::BestAverageEver, score.mean_tenths, 100.0);
        }
    }
    let series = statistics.series.iter().filter(|series| series.complete);
    let before = others.iter().flat_map(|entry| &entry.series_tenths).max();
    if let (Some(best), Some(before)) = (series.map(|s| s.total_tenths).max(), before) {
        if best > *before {
            add(HighlightKind::BestSeriesEver, best as f64, 96.0);
        }
    }
}

/// The mean time in the 10.0 zone of the shots with this metric, percent.
fn mean_hold(input: &HighlightsInput) -> Option<f64> {
    let numbers: std::collections::BTreeSet<u32> =
        input.shots.iter().map(|shot| shot.number).collect();
    let values: Vec<f64> = input
        .rows
        .iter()
        .filter(|row| numbers.contains(&row.number))
        .filter_map(|row| row.metrics.get("p10_0")?.as_f64())
        .collect();
    (values.len() >= AVERAGE_MIN_SHOTS).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A session with the given scores in tenths, as practice shots.
    fn input(tenths: &[u16]) -> HighlightsInput {
        let shots: Vec<_> = tenths
            .iter()
            .enumerate()
            .map(|(index, &tenths)| {
                json!({"number": index + 1, "x_mm": 0.0, "y_mm": 0.0, "score_int": tenths / 10,
                    "score_tenths": tenths, "inner_ten": tenths >= 104, "kind": "practice",
                    "series_index": index / 10 + 1})
            })
            .collect();
        serde_json::from_value(json!({"session_id": "this", "shots": shots})).expect("input")
    }

    fn entry(id: &str, tenths: &[u64]) -> ProgressEntry {
        serde_json::from_value(json!({
            "id": id, "date": "2026-12-01", "discipline_id": "ap10", "preset_id": "free",
            "fire_mode": "dry", "shots": tenths.len(), "total_tenths": tenths.iter().sum::<u64>(),
            "series_tenths": tenths.chunks(10).map(|s| s.iter().sum::<u64>()).collect::<Vec<_>>(),
        }))
        .expect("entry")
    }

    fn kinds(result: &Highlights) -> Vec<HighlightKind> {
        result.highlights.iter().map(|h| h.kind).collect()
    }

    fn value(result: &Highlights, kind: HighlightKind) -> Option<f64> {
        let found = result.highlights.iter().find(|h| h.kind == kind);
        found.map(|h| h.value)
    }

    #[test]
    fn fr_rep_010_a_personal_best_is_the_headline() {
        let tenths = [96_u16; 20];
        let mut input = input(&tenths);
        input.history = vec![
            entry("this", &[96; 20]),
            entry("a", &[90; 20]),
            entry("b", &[95; 20]),
            entry("c", &[93; 20]),
        ];
        let result = session_highlights(&input).expect("highlights");
        assert_eq!(
            kinds(&result)[..2],
            [
                HighlightKind::BestAverageEver,
                HighlightKind::BestSeriesEver
            ]
        );
        assert_eq!(result.highlights[0].value, 96.0);
        assert_eq!(result.highlights[1].value, 960.0);

        // Two other sessions are too few, and an equal value is no new best.
        let best_ever = |input: &HighlightsInput| {
            value(
                &session_highlights(input).expect("highlights"),
                HighlightKind::BestAverageEver,
            )
        };
        let mut few = input.clone();
        few.history.pop();
        assert_eq!(best_ever(&few), None);
        input.history[2] = entry("b", &[96; 20]);
        assert_eq!(best_ever(&input), None);
        // A session with only sighters has no result.
        let mut sighters = input.clone();
        sighters.history[0].result_shots = Some(0);
        sighters.history[2] = entry("b", &[90; 20]);
        assert_eq!(best_ever(&sighters), None);
        // A session with a different fire mode does not count.
        input.history[2].fire_mode = Some("live".to_owned());
        assert_eq!(best_ever(&input), None, "only two dry sessions are left");
    }

    #[test]
    fn fr_rep_010_a_strong_session_shows_its_tens() {
        let mut tenths = vec![103_u16, 105, 101, 104, 106, 102, 105, 98, 97, 101];
        tenths.extend([102, 99, 104, 95, 103, 101, 100, 96, 104, 108]);
        let result = session_highlights(&input(&tenths)).expect("highlights");
        assert_eq!(result.highlights.len(), MAX_HIGHLIGHTS);
        assert_eq!(value(&result, HighlightKind::TensInARow), Some(7.0));
        assert_eq!(value(&result, HighlightKind::EachShotAtLeast), Some(9.0));
        assert_eq!((result.best_shot, result.best_tenths), (20, 108));
        assert_eq!(kinds(&result)[0], HighlightKind::EachShotAtLeast);
    }

    #[test]
    fn fr_rep_010_a_beginner_gets_the_good_points_without_the_average() {
        let tenths = [31, 52, 44, 60, 38, 71, 66, 82, 75, 91_u16];
        let result = session_highlights(&input(&tenths)).expect("highlights");
        assert_eq!(value(&result, HighlightKind::Average), None);
        assert_eq!(kinds(&result)[0], HighlightKind::StrongFinish);
        assert_eq!(value(&result, HighlightKind::BestShot), Some(91.0));
        assert_eq!(value(&result, HighlightKind::Shots), Some(10.0));
    }

    #[test]
    fn fr_rep_010_a_perfect_shot_and_the_hold() {
        let mut input = input(&[109, 85, 87, 86, 88, 85, 90, 84, 86, 85]);
        input.rows = (1..=10)
            .map(|number| {
                serde_json::from_value(json!({"number": number, "metrics": {"p10_0": 80.0}}))
                    .expect("row")
            })
            .collect();
        let result = session_highlights(&input).expect("highlights");
        assert_eq!(kinds(&result)[0], HighlightKind::PerfectShot);
        assert_eq!(value(&result, HighlightKind::Hold), Some(80.0));
        assert_eq!(result.best_shot, 1);
    }

    #[test]
    fn fr_rep_010_small_sessions_have_facts_and_no_shots_have_none() {
        let result = session_highlights(&input(&[72])).expect("highlights");
        assert_eq!(
            kinds(&result),
            [HighlightKind::BestShot, HighlightKind::Shots]
        );
        // A shot outside the rings is no best shot.
        let result = session_highlights(&input(&[0, 31])).expect("highlights");
        assert_eq!(kinds(&result), [HighlightKind::Shots]);
        assert_eq!(session_highlights(&input(&[])), None);
    }
}
