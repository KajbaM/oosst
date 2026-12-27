//! The highlights of a session for the share image (FR-REP-010, docs/11
//! §6.1). The rule finds what went well in this session and puts the
//! strongest point first, so a beginner and a champion both get a good
//! image. Each highlight is a fact from the stored shots: the rule changes
//! no value. The user can select the facts; the automatic selection leaves
//! out a value that says little good.
//!
//! Each highlight has a weight from 0 to 100. The weight only sorts; it is
//! not a value for the user. Weight 0 is a fact that only the user selects.

use crate::progress::ProgressEntry;
use crate::session_stats::{
    session_statistics, MetricRow, SessionShot, SessionStatistics, SessionStatsOptions,
};
use crate::settings::ScoreMode;
use serde::{Deserialize, Serialize};

/// The other sessions that a personal best needs. A best of two sessions
/// says little.
pub const BEST_MIN_SESSIONS: usize = 3;
/// The shots that an average, a personal best and "each shot" need.
pub const AVERAGE_MIN_SHOTS: usize = 10;
/// The shortest run of tens that is a highlight.
pub const RUN_MIN_SHOTS: usize = 3;
/// The automatic highlights: the headline and the others. The last one is
/// always the number of shots.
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
    /// The sum of the scores, tenths.
    Total,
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
    /// The same fact in whole points, in tenths, for example 940 for 94
    /// points. Only for a fact that is a score.
    pub points: Option<f64>,
    /// The rule selects this fact when the user selects none.
    pub automatic: bool,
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
    /// `Integer` counts whole points (FR-SCO-010): the facts, their order
    /// and the personal bests are then the ones of integer scoring.
    #[serde(default)]
    pub score_mode: ScoreMode,
}

/// All facts of the session, the strongest one first, and the shot of the
/// image.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Highlights {
    pub highlights: Vec<Highlight>,
    /// The record number of the best shot. The earliest one of equal shots.
    pub best_shot: u32,
    /// The score of the best shot, tenths.
    pub best_tenths: u16,
}

/// Collects the facts.
#[derive(Default)]
struct Facts(Vec<Highlight>);

impl Facts {
    fn add(&mut self, kind: HighlightKind, value: f64, weight: f64) {
        self.push(kind, value, None, weight);
    }

    /// A score in tenths, with the same score in whole points.
    fn score(&mut self, kind: HighlightKind, value: f64, points: f64, weight: f64) {
        self.push(kind, value, Some(points * 10.0), weight);
    }

    fn push(&mut self, kind: HighlightKind, value: f64, points: Option<f64>, weight: f64) {
        self.0.push(Highlight {
            kind,
            value,
            points,
            automatic: false,
            weight,
        });
    }

    /// The strongest fact first, with the automatic selection.
    fn sorted(mut self) -> Vec<Highlight> {
        // A stable sort: equal weights keep the order of the calls.
        self.0.sort_by(|a, b| b.weight.total_cmp(&a.weight));
        let mut free = MAX_HIGHLIGHTS - 1;
        for fact in &mut self.0 {
            let shots = fact.kind == HighlightKind::Shots;
            fact.automatic = shots || (fact.weight > 0.0 && free > 0);
            free -= usize::from(fact.automatic && !shots);
        }
        self.0
    }
}

/// The highlights of a session. `None` without a shot.
pub fn session_highlights(input: &HighlightsInput) -> Option<Highlights> {
    let statistics_in = |score_mode| {
        let options = SessionStatsOptions {
            score_mode,
            ..SessionStatsOptions::default()
        };
        session_statistics(&input.shots, &input.rows, &options).ok()
    };
    // The picture shows the shot with the most tenths in each mode.
    let decimal = statistics_in(ScoreMode::Decimal)?.score?;
    let statistics = statistics_in(input.score_mode)?;
    let score = statistics.score.as_ref()?;
    let mut facts = Facts::default();

    personal_bests(input, &statistics, &mut facts);
    shots_in_the_ten(&input.shots, &mut facts);

    let best = f64::from(score.best_tenths);
    let best_points = input.shots.iter().map(|shot| shot.score_int).max()?;
    let (kind, weight) = if score.best_tenths >= PERFECT_TENTHS {
        (HighlightKind::PerfectShot, 90.0)
    } else if score.best_tenths >= BEST_SHOT_MIN_TENTHS {
        // 9.0 gives 30, 10.8 gives 66.
        (HighlightKind::BestShot, ramp(best, 90.0, 108.0, 30.0, 66.0))
    } else {
        (HighlightKind::BestShot, 0.0)
    };
    facts.score(kind, best, f64::from(best_points), weight);

    let shots = input.shots.len();
    let many = shots >= AVERAGE_MIN_SHOTS;
    // Below 8.0 the average and the total are not points to show.
    let good = |mean: f64, low: f64, high: f64| {
        if mean >= 80.0 {
            ramp(mean, 80.0, 104.0, low, high)
        } else {
            0.0
        }
    };
    let weight_of = |low, high| {
        if many {
            good(score.mean_tenths, low, high)
        } else {
            0.0
        }
    };
    facts.score(
        HighlightKind::Average,
        score.mean_tenths,
        score.mean_int,
        weight_of(34.0, 86.0),
    );
    facts.score(
        HighlightKind::Total,
        statistics.total_tenths as f64,
        statistics.total_int as f64,
        weight_of(32.0, 50.0),
    );
    let trend = &statistics.trend;
    if let (Some(first), Some(second)) = (trend.first_half_avg_tenths, trend.second_half_avg_tenths)
    {
        let gain = second - first;
        if many && gain >= FINISH_MIN_TENTHS {
            let weight = ramp(gain, FINISH_MIN_TENTHS, 10.0, 52.0, 68.0);
            facts.add(HighlightKind::StrongFinish, gain, weight);
        }
    }
    if let Some(hold) = mean_hold(input) {
        let weight = if hold >= 50.0 {
            ramp(hold, 50.0, 95.0, 45.0, 80.0)
        } else {
            0.0
        };
        facts.add(HighlightKind::Hold, hold, weight);
    }
    // The best of one series is the total, so it needs two of them.
    let complete = statistics.series.iter().filter(|series| series.complete);
    if complete.clone().count() >= 2 {
        // Of equal series, the first one is the best.
        let best = complete
            .rev()
            .max_by(|a, b| a.average_tenths.total_cmp(&b.average_tenths));
        if let Some(series) = best {
            facts.score(
                HighlightKind::BestSeries,
                series.total_tenths as f64,
                series.total_int as f64,
                good(series.average_tenths, 36.0, 82.0),
            );
        }
    }
    facts.add(
        HighlightKind::Shots,
        shots as f64,
        ramp(shots as f64, 1.0, 120.0, 20.0, 60.0),
    );

    Some(Highlights {
        highlights: facts.sorted(),
        best_shot: decimal.best_shot,
        best_tenths: decimal.best_tenths,
    })
}

/// A straight line from (`from`, `low`) to (`to`, `high`), with limits.
fn ramp(value: f64, from: f64, to: f64, low: f64, high: f64) -> f64 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    low + part * (high - low)
}

/// The runs and the numbers of tens, and the lowest ring of the session.
fn shots_in_the_ten(shots: &[SessionShot], facts: &mut Facts) {
    // A shot out of the window can count 0 (docs/12 §3.2): it is then no ten.
    let points = |shot: &SessionShot| match shot.counted_int {
        Some(0) => 0,
        _ => shot.score_int,
    };
    let (mut run, mut longest) = (0_usize, 0_usize);
    for shot in shots {
        run = if points(shot) >= 10 { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    if longest >= RUN_MIN_SHOTS {
        let weight = ramp(longest as f64, 3.0, 10.0, 60.0, 92.0);
        facts.add(HighlightKind::TensInARow, longest as f64, weight);
    }
    let tens = shots.iter().filter(|shot| points(shot) >= 10).count();
    let share = tens as f64 / shots.len().max(1) as f64;
    // All tens are the run of tens already.
    if tens > 0 {
        let new = tens >= RUN_MIN_SHOTS && tens > longest;
        let weight = if new {
            ramp(share, 0.0, 0.8, 42.0, 78.0)
        } else {
            0.0
        };
        facts.add(HighlightKind::Tens, tens as f64, weight);
    }
    let inner = shots
        .iter()
        .filter(|shot| shot.inner_ten && points(shot) > 0)
        .count();
    if inner > 0 {
        let share = inner as f64 / shots.len() as f64;
        let weight = if inner >= RUN_MIN_SHOTS {
            ramp(share, 0.0, 0.5, 40.0, 76.0)
        } else {
            0.0
        };
        facts.add(HighlightKind::InnerTens, inner as f64, weight);
    }
    let lowest = shots.iter().map(points).min().unwrap_or(0);
    if shots.len() >= AVERAGE_MIN_SHOTS && (7..10).contains(&lowest) {
        let weight = ramp(f64::from(lowest), 7.0, 9.0, 44.0, 84.0);
        facts.add(HighlightKind::EachShotAtLeast, f64::from(lowest), weight);
    }
}

/// The average and the best series against the other sessions with the same
/// discipline, preset and fire mode.
fn personal_bests(input: &HighlightsInput, statistics: &SessionStatistics, facts: &mut Facts) {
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
        // Without the total of each other session, no best is sure.
        let best = others.iter().try_fold(0.0, |best: f64, entry| {
            let total = entry.totals(input.score_mode).0?;
            Some(best.max(total as f64 / shots_of(entry) as f64))
        });
        if best.is_some_and(|best| score.mean_tenths > best) {
            facts.score(
                HighlightKind::BestAverageEver,
                score.mean_tenths,
                score.mean_int,
                100.0,
            );
        }
    }
    let known = |entry: &&ProgressEntry| entry.totals(input.score_mode).0.is_some();
    let before = others
        .iter()
        .flat_map(|entry| entry.totals(input.score_mode).1)
        .max()
        .filter(|_| others.iter().all(known));
    let series = statistics.series.iter().filter(|series| series.complete);
    if let (Some(best), Some(before)) = (series.max_by_key(|s| s.total_tenths), before) {
        if best.total_tenths > before {
            let (total, points) = (best.total_tenths as f64, best.total_int as f64);
            facts.score(HighlightKind::BestSeriesEver, total, points, 96.0);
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

    /// The automatic selection.
    fn automatic(result: &Highlights) -> impl Iterator<Item = &Highlight> {
        result.highlights.iter().filter(|h| h.automatic)
    }

    fn kinds(result: &Highlights) -> Vec<HighlightKind> {
        automatic(result).map(|h| h.kind).collect()
    }

    fn value(result: &Highlights, kind: HighlightKind) -> Option<f64> {
        automatic(result).find(|h| h.kind == kind).map(|h| h.value)
    }

    /// A fact that the user can select: the value and the whole points.
    fn fact(result: &Highlights, kind: HighlightKind) -> Option<(f64, Option<f64>)> {
        let found = result.highlights.iter().find(|h| h.kind == kind);
        found.map(|h| (h.value, h.points))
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
        assert_eq!(automatic(&result).count(), MAX_HIGHLIGHTS);
        assert_eq!(value(&result, HighlightKind::Shots), Some(20.0));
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
        // The user can select the average and the total all the same.
        assert_eq!(
            fact(&result, HighlightKind::Average),
            Some((61.0, Some(58.0)))
        );
        assert_eq!(
            fact(&result, HighlightKind::Total),
            Some((610.0, Some(580.0)))
        );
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

    /// FR-REP-010 "Integer scores in the image": the facts of integer
    /// scoring, also the personal bests.
    #[test]
    fn fr_rep_010_integer_scores() {
        let mut session = input(&[[99_u16; 10], [100; 10]].concat());
        session.score_mode = ScoreMode::Integer;
        let result = session_highlights(&session).expect("highlights");
        assert_eq!(
            fact(&result, HighlightKind::Total),
            Some((1900.0, Some(1900.0)))
        );
        assert_eq!(
            fact(&result, HighlightKind::Average),
            Some((95.0, Some(95.0)))
        );
        assert_eq!(
            fact(&result, HighlightKind::BestSeries),
            Some((1000.0, Some(1000.0)))
        );
        // 10.9 has no name in integer scoring; the picture keeps that shot.
        let mut session = input(&[104, 109]);
        session.score_mode = ScoreMode::Integer;
        let result = session_highlights(&session).expect("highlights");
        assert_eq!(fact(&result, HighlightKind::PerfectShot), None);
        assert_eq!(
            fact(&result, HighlightKind::BestShot),
            Some((100.0, Some(100.0)))
        );
        assert_eq!((result.best_shot, result.best_tenths), (2, 109));

        // 9.7 is the best decimal average, and 9.0 is not the best integer average.
        let whole = |id: &str, total: u64| {
            let mut other = entry(id, &[96; 20]);
            (other.total_int, other.series_int) = (Some(total), Some(vec![total / 2; 2]));
            other
        };
        let mut session = input(&[97; 20]);
        session.history = vec![
            whole("this", 180),
            whole("a", 184),
            whole("b", 170),
            whole("c", 170),
        ];
        let best = |session: &HighlightsInput| {
            fact(
                &session_highlights(session).expect("highlights"),
                HighlightKind::BestAverageEver,
            )
        };
        assert_eq!(best(&session), Some((97.0, Some(90.0))));
        session.score_mode = ScoreMode::Integer;
        assert_eq!(best(&session), None);
        session.history[1] = whole("a", 178);
        assert_eq!(best(&session), Some((90.0, Some(90.0))));
        // The integer total of one session is not known.
        session.history[1].total_int = None;
        assert_eq!(best(&session), None);
    }

    /// FR-SES-007: the series of a 25 m match have 5 shots.
    #[test]
    fn fr_rep_010_series_of_five_shots_give_a_best_series() {
        let mut input = input(&[90, 90, 90, 90, 90, 100, 100, 100, 100, 100, 109]);
        for (index, shot) in input.shots.iter_mut().enumerate() {
            shot.series_index = Some(index as u32 / 5 + 1);
        }
        let best = |input: &HighlightsInput| {
            let result = session_highlights(input).expect("highlights");
            fact(&result, HighlightKind::BestSeries)
        };
        assert_eq!(best(&input), None, "no series of 10");
        for shot in &mut input.shots {
            shot.series_size = Some(5);
        }
        assert_eq!(best(&input), Some((500.0, Some(500.0))));
    }

    /// docs/12 §3.2: a shot out of the window can count 0.
    #[test]
    fn fr_rep_010_a_shot_that_counts_zero_is_no_ten() {
        let mut input = input(&[105, 105, 105, 105]);
        for shot in &mut input.shots {
            shot.counted_int = Some(10);
            shot.counted_tenths = Some(105);
        }
        input.shots[1].counted_int = Some(0);
        input.shots[1].counted_tenths = Some(0);
        let result = session_highlights(&input).expect("highlights");
        let value = |kind| fact(&result, kind).map(|(value, _)| value);
        assert_eq!(value(HighlightKind::Tens), Some(3.0));
        assert_eq!(value(HighlightKind::InnerTens), Some(3.0));
        assert_eq!(value(HighlightKind::TensInARow), None, "2 and then 1");
    }
}
