//! Comparison of a session with the results of international competitions
//! for the share image (FR-REP-011, docs/11 §6.2).
//!
//! `data/comparisons.json` has world records and complete result lists,
//! each with its public source. It has no names of athletes. The rule
//! changes no value of the session. A session with another number of shots
//! than the competition is compared by its average ("pace").
//!
//! The user can import an own document (FR-REP-012). It has the same schema.

use crate::highlights::AVERAGE_MIN_SHOTS;
use crate::session_stats::{session_statistics, SessionShot, SessionStatsOptions};
use crate::settings::ScoreMode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const DATA: &str = include_str!("../../../data/comparisons.json");
pub const SCHEMA: &str = "oosst.comparisons.v1";
/// The limits of a document, so that an import stays small.
const MAX_RESULTS: usize = 5000;
const MAX_SCORES: usize = 1000;
const MAX_SHOTS: u32 = 1000;
const MAX_TEXT: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonKind {
    /// One score, for example a world record.
    Record,
    /// All scores of a competition.
    Field,
}

/// One result of `data/comparisons.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceResult {
    pub id: String,
    pub kind: ComparisonKind,
    pub discipline_id: String,
    /// The target that gives the discipline of a session without one. Only
    /// for a target that one discipline uses.
    #[serde(default)]
    pub target_id: Option<String>,
    /// The words after "of the" or "in the", in English.
    pub name: String,
    pub year: u16,
    pub shots: u32,
    pub scoring: ScoreMode,
    /// The totals, the highest one first, tenths (A16).
    pub scores_tenths: Vec<u32>,
    /// The public address of the result list.
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceResults {
    pub schema: String,
    pub name: String,
    pub updated: String,
    pub results: Vec<ReferenceResult>,
}

impl ReferenceResults {
    /// Reads and checks a document.
    pub fn parse(json: &str) -> Result<Self, String> {
        let document: Self = serde_json::from_str(json).map_err(|error| error.to_string())?;
        document.check()?;
        Ok(document)
    }

    /// Checks the values of a document that is already typed.
    pub fn check(&self) -> Result<(), String> {
        if self.schema != SCHEMA {
            return Err(format!("The schema must be {SCHEMA}"));
        }
        let text = |text: &str| !text.trim().is_empty() && text.chars().count() <= MAX_TEXT;
        if !text(&self.name) {
            return Err(format!("name: 1 to {MAX_TEXT} characters"));
        }
        if self.results.is_empty() || self.results.len() > MAX_RESULTS {
            return Err(format!("results: 1 to {MAX_RESULTS} results"));
        }
        let mut ids = BTreeSet::new();
        for result in &self.results {
            let highest = result.shots.saturating_mul(match result.scoring {
                ScoreMode::Integer => 100,
                ScoreMode::Decimal => 109,
            });
            let scores = &result.scores_tenths;
            let problem = if !text(&result.id) || !text(&result.name) {
                "id and name need 1 to 120 characters"
            } else if !ids.insert(&result.id) {
                "two results have this id"
            } else if result.shots == 0 || result.shots > MAX_SHOTS {
                "shots must be from 1 to 1000"
            } else if scores.len() > MAX_SCORES {
                "more than 1000 scores"
            } else if scores.is_empty() {
                "no scores"
            } else if result.kind == ComparisonKind::Record && scores.len() != 1 {
                "a record has one score"
            } else if scores.iter().any(|score| *score == 0 || *score > highest) {
                "a score is not possible"
            } else if result.scoring == ScoreMode::Integer && scores.iter().any(|s| s % 10 != 0) {
                "an integer score has tenths"
            } else if scores.windows(2).any(|pair| pair[1] > pair[0]) {
                "the highest score is not first"
            } else {
                continue;
            };
            return Err(format!("{}: {problem}", result.id));
        }
        Ok(())
    }
}

/// The session and its result shots.
#[derive(Clone, Debug, Deserialize)]
pub struct ComparisonInput {
    #[serde(default)]
    pub discipline_id: Option<String>,
    pub target_id: String,
    pub shots: Vec<SessionShot>,
    /// The document that the user imported (FR-REP-012).
    #[serde(default)]
    pub imported: Option<ReferenceResults>,
}

/// The totals of the session, as its statistics show them.
struct Totals {
    shots: u64,
    points: u64,
    tenths: u64,
}

/// One comparison. The page has the words.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Comparison {
    pub id: String,
    pub kind: ComparisonKind,
    pub name: String,
    pub year: u16,
    pub shots: u32,
    pub scoring: ScoreMode,
    /// The session has the number of shots of the result. Else the scores
    /// are the average of the session over `shots`.
    pub same_shots: bool,
    /// The score of the session for this comparison, tenths.
    pub score_tenths: u32,
    /// The record, or the best score of the competition, tenths.
    pub best_tenths: u32,
    /// The mean score of the competition, tenths, rounded. `None` for a record.
    pub average_tenths: Option<u32>,
    /// The lowest score of the competition, tenths. `None` for a record.
    pub lowest_tenths: Option<u32>,
    /// `score_tenths` in percent of `best_tenths`, not rounded up.
    pub percent: f64,
    /// The place in the competition, with equal scores on the same place.
    pub place: Option<usize>,
    /// The athletes of the competition, and this session.
    pub places: Option<usize>,
    /// Positions of the competition scores from 0 (lowest) to 1 (highest).
    pub marks: Vec<f64>,
    /// The position of the average on the same scale.
    pub average_mark: Option<f64>,
    /// The position of the session on the same scale.
    pub mark: f64,
    /// The comparison that shows the session best: see [`strongest`].
    pub strongest: bool,
}

/// The comparisons of a session with the built-in and the imported results,
/// in file order. An imported result replaces the built-in one with its id.
pub fn session_comparisons(input: &ComparisonInput) -> Result<Vec<Comparison>, String> {
    let mut results = ReferenceResults::parse(DATA)?.results;
    if let Some(imported) = &input.imported {
        imported.check()?;
        for result in &imported.results {
            match results.iter_mut().find(|known| known.id == result.id) {
                Some(known) => *known = result.clone(),
                None => results.push(result.clone()),
            }
        }
    }
    Ok(compare(input, &results))
}

/// The comparisons with the `results` of the discipline of the session.
/// Empty with fewer than [`AVERAGE_MIN_SHOTS`] shots.
pub fn compare(input: &ComparisonInput, results: &[ReferenceResult]) -> Vec<Comparison> {
    if input.shots.len() < AVERAGE_MIN_SHOTS {
        return Vec::new();
    }
    let options = SessionStatsOptions::default();
    let Ok(statistics) = session_statistics(&input.shots, &[], &options) else {
        return Vec::new();
    };
    let totals = Totals {
        shots: statistics.shots as u64,
        points: statistics.total_int,
        tenths: statistics.total_tenths,
    };
    let mut comparisons: Vec<_> = results
        .iter()
        .filter(|result| match input.discipline_id.as_deref() {
            Some(id) => id == result.discipline_id,
            None => result.target_id.as_ref() == Some(&input.target_id),
        })
        .filter_map(|result| comparison(&totals, result))
        .collect();
    if let Some(index) = strongest(&comparisons) {
        comparisons[index].strongest = true;
    }
    comparisons
}

/// The index of the competition in which the session has a score equal to
/// or higher than the largest share of the athletes. With equal shares, the
/// larger competition comes first, then the newer one, then the file order.
/// When the session is behind all athletes of each competition, the result
/// is the record with the highest percent.
fn strongest(comparisons: &[Comparison]) -> Option<usize> {
    // Exact fractions, so that the result does not depend on rounding (A15).
    let reached = |c: &Comparison| Some((c.places?.checked_sub(c.place?)?, c.places? - 1));
    let field = comparisons
        .iter()
        .enumerate()
        .filter_map(|(index, c)| Some((index, c, reached(c)?)))
        .filter(|(_, _, (equal_or_lower, _))| *equal_or_lower > 0)
        .max_by(|(i, a, (an, ad)), (j, b, (bn, bd))| {
            (an * bd)
                .cmp(&(bn * ad))
                .then(ad.cmp(bd))
                .then(a.year.cmp(&b.year))
                .then(j.cmp(i))
        })
        .map(|(index, ..)| index);
    field.or_else(|| {
        comparisons
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == ComparisonKind::Record)
            .max_by(|(i, a), (j, b)| a.percent.total_cmp(&b.percent).then(j.cmp(i)))
            .map(|(index, _)| index)
    })
}

fn comparison(session: &Totals, result: &ReferenceResult) -> Option<Comparison> {
    let (total, unit) = match result.scoring {
        ScoreMode::Integer => (session.points, 10),
        ScoreMode::Decimal => (session.tenths, 1),
    };
    // Whole points or tenths, not rounded up: the image does not flatter.
    let score = total * u64::from(result.shots) / session.shots * unit;
    let score = u32::try_from(score).ok()?;
    let best = *result.scores_tenths.first()?;
    let field = result.kind == ComparisonKind::Field;
    let low = result
        .scores_tenths
        .last()
        .filter(|_| field)
        .map_or(0, |lowest| (*lowest).min(score));
    let span = f64::from(best.max(score) - low).max(1.0);
    let position = |value: u32| f64::from(value - low) / span;
    let average = field.then(|| mean(&result.scores_tenths));
    let better = result.scores_tenths.iter().filter(|s| **s > score).count();
    Some(Comparison {
        id: result.id.clone(),
        kind: result.kind,
        name: result.name.clone(),
        year: result.year,
        shots: result.shots,
        scoring: result.scoring,
        same_shots: session.shots == u64::from(result.shots),
        score_tenths: score,
        best_tenths: best,
        average_tenths: average,
        lowest_tenths: result.scores_tenths.last().copied().filter(|_| field),
        percent: (u64::from(score) * 1000 / u64::from(best)) as f64 / 10.0,
        place: field.then_some(better + 1),
        places: field.then_some(result.scores_tenths.len() + 1),
        marks: result.scores_tenths.iter().map(|s| position(*s)).collect(),
        average_mark: average.map(position),
        mark: position(score),
        strongest: false,
    })
}

/// The mean of the scores, rounded to a tenth. The scores are not empty.
fn mean(scores: &[u32]) -> u32 {
    let count = scores.len() as u64;
    let sum: u64 = scores.iter().map(|score| u64::from(*score)).sum();
    ((sum + count / 2) / count) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A session of `shots` shots with these totals.
    fn session(shots: u32, total_int: u32, total_tenths: u32) -> ComparisonInput {
        let share = |total: u32, index: u32| total / shots + u32::from(index < total % shots);
        let shots: Vec<_> = (0..shots)
            .map(|index| {
                serde_json::json!({"number": index + 1, "x_mm": 0.0, "y_mm": 0.0,
                    "score_int": share(total_int, index), "score_tenths": share(total_tenths, index),
                    "inner_ten": false, "kind": "match", "series_index": index / 10 + 1})
            })
            .collect();
        serde_json::from_value(serde_json::json!({"discipline_id": "10m_air_pistol",
            "target_id": "issf_10m_air_pistol", "shots": shots}))
        .expect("input")
    }

    fn find(input: &ComparisonInput, id: &str) -> Comparison {
        let all = session_comparisons(input).expect("built-in data");
        all.into_iter().find(|c| c.id == id).expect(id)
    }

    const PARIS: &str = "paris_2024_10m_air_pistol_men";

    /// Scenario "Complete qualification".
    #[test]
    fn fr_rep_011_a_complete_match_gives_the_place_and_the_percent() {
        let field = find(&session(60, 575, 6011), PARIS);
        // 13 athletes had more than 575 points, and 4 had 575.
        assert_eq!((field.place, field.places), (Some(14), Some(34)));
        assert!(field.same_shots);
        assert_eq!((field.score_tenths, field.best_tenths), (5750, 5840));
        assert_eq!(field.percent, 98.4);
        assert_eq!(field.average_tenths, Some(5726));
        assert_eq!((field.marks.len(), field.marks[0]), (33, 1.0));
        assert_eq!((field.marks[32], field.lowest_tenths), (0.0, Some(5540)));
        assert!((field.average_mark.unwrap() - (5726.0 - 5540.0) / 300.0).abs() < 1e-9);
        assert!((field.mark - 0.7).abs() < 1e-9);
        let record = find(&session(60, 575, 6011), "world_record_10m_air_pistol_men");
        assert_eq!((record.place, record.percent), (None, 96.8));
        assert_eq!(record.average_tenths, None);
        assert!((record.mark - 5750.0 / 5940.0).abs() < 1e-9);
    }

    /// Scenario "Short training": the average over 60 shots, rounded down.
    #[test]
    fn fr_rep_011_a_short_session_is_compared_by_its_average() {
        // 289 / 30 × 60 = 578.
        let field = find(&session(30, 289, 3051), PARIS);
        assert!(!field.same_shots);
        assert_eq!((field.score_tenths, field.place), (5780, Some(7)));
        // 383 / 40 × 60 = 574.5, that is 574 whole points.
        assert_eq!(find(&session(40, 383, 4000), PARIS).score_tenths, 5740);
        assert!(session_comparisons(&session(9, 90, 950))
            .unwrap()
            .is_empty());
    }

    /// The id of the strongest comparison with these own results.
    fn strongest_id(input: &ComparisonInput, results: &[(&str, &str, u16, &[u32])]) -> String {
        let results: Vec<_> = results
            .iter()
            .map(|(id, kind, year, scores)| {
                serde_json::from_value(serde_json::json!({"id": id, "kind": kind,
                    "discipline_id": "10m_air_pistol", "name": id, "year": year, "shots": 60,
                    "scoring": "integer", "scores_tenths": scores, "source": "test"}))
                .expect("result")
            })
            .collect();
        let all = compare(input, &results);
        assert!(all.iter().filter(|c| c.strongest).count() <= 1);
        let found = all.into_iter().find(|c| c.strongest);
        found.map(|c| c.id).unwrap_or_default()
    }

    /// Scenario "Strongest comparison".
    #[test]
    fn fr_rep_011_the_strongest_comparison_has_the_largest_share_of_athletes() {
        let input = session(60, 570, 5900);
        let half: (&str, &str, u16, &[u32]) = ("half", "field", 2026, &[5800, 5600]);
        let most: (&str, &str, u16, &[u32]) = ("most", "field", 2020, &[5800, 5700, 5600]);
        let record: (&str, &str, u16, &[u32]) = ("record", "record", 2024, &[5900]);
        assert_eq!(strongest_id(&input, &[record, half, most]), "most");
        // Equal shares: the larger one, then the newer one, then the first one.
        let large: (&str, &str, u16, &[u32]) = ("large", "field", 2010, &[5800, 5750, 5600, 5500]);
        assert_eq!(strongest_id(&input, &[half, large]), "large");
        let older = ("older", "field", 2025, half.3);
        assert_eq!(strongest_id(&input, &[older, half]), "half");
        assert_eq!(
            strongest_id(&input, &[half, ("same", "field", 2026, half.3)]),
            "half"
        );
    }

    #[test]
    fn fr_rep_011_a_session_behind_all_athletes_has_a_record_as_the_strongest() {
        let input = session(60, 500, 5200);
        let field: (&str, &str, u16, &[u32]) = ("field", "field", 2026, &[5800, 5600]);
        let high: (&str, &str, u16, &[u32]) = ("high", "record", 2024, &[5900]);
        let low: (&str, &str, u16, &[u32]) = ("low", "record", 2024, &[5500]);
        assert_eq!(strongest_id(&input, &[field, high, low]), "low");
        assert_eq!(strongest_id(&input, &[field]), "");
    }

    /// Scores outside the range of the competition.
    #[test]
    fn fr_rep_011_the_first_and_the_last_place() {
        let first = find(&session(60, 590, 6200), PARIS);
        assert_eq!((first.place, first.mark), (Some(1), 1.0));
        assert!(first.percent > 100.0 && first.marks[0] < 1.0);
        let last = find(&session(60, 400, 4300), PARIS);
        assert_eq!((last.place, last.mark), (Some(34), 0.0));
        assert!(last.marks[32] > 0.0);
        assert_eq!(find(&session(60, 0, 0), PARIS).percent, 0.0);
    }

    /// Scenario "Discipline": rifle uses decimal scores, and a session
    /// without a discipline uses its target.
    #[test]
    fn fr_rep_011_the_discipline_selects_the_results() {
        let mut rifle = session(60, 590, 6300);
        rifle.discipline_id = None;
        rifle.target_id = "issf_10m_air_rifle".into();
        let all = session_comparisons(&rifle).unwrap();
        assert!(all.iter().all(|c| c.scoring == ScoreMode::Decimal));
        let men = find(&rifle, "paris_2024_10m_air_rifle_men");
        assert_eq!((men.score_tenths, men.place), (6300, Some(8)));
        // Three disciplines use this target, so nothing fits.
        rifle.target_id = "issf_25m_precision_pistol".into();
        assert!(session_comparisons(&rifle).unwrap().is_empty());
        rifle.discipline_id = Some("50m_pistol".into());
        assert!(session_comparisons(&rifle).unwrap().is_empty());
    }

    #[test]
    fn fr_rep_011_the_built_in_results_are_valid() {
        let data = ReferenceResults::parse(DATA).expect("valid");
        let mut ids: Vec<_> = data.results.iter().map(|r| r.id.clone()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), data.results.len());
        assert!(data
            .results
            .iter()
            .all(|r| r.source.starts_with("https://")));
    }

    #[test]
    fn fr_rep_011_a_wrong_document_is_refused() {
        let with = |from: &str, to: &str| {
            let text = DATA.replacen(from, to, 1);
            assert_ne!(text, DATA);
            ReferenceResults::parse(&text).unwrap_err()
        };
        assert!(with("comparisons.v1", "comparisons.v9").contains("schema"));
        assert!(with("[5940]", "[5940, 5930]").contains("one score"));
        assert!(with("[5940]", "[5945]").contains("tenths"));
        assert!(with("[5940]", "[6010]").contains("not possible"));
        assert!(with("[5940]", "[]").contains("no scores"));
        assert!(with("[5840, 5810", "[5810, 5840").contains("not first"));
        assert!(with("\"shots\": 60", "\"shots\": 0").contains("shots must be"));
        let second = "paris_2024_10m_air_pistol_men";
        assert!(with(second, "world_record_10m_air_pistol_men").contains("two results"));
        assert!(with("\"world record, men\"", "\" \"").contains("120 characters"));
    }

    /// Scenario "Own results": a new result is added, and a result with a
    /// known id replaces the built-in one.
    #[test]
    fn fr_rep_012_imported_results_are_added_or_replace_known_ones() {
        let club = |id: &str| ReferenceResult {
            id: id.into(),
            kind: ComparisonKind::Field,
            discipline_id: "10m_air_pistol".into(),
            target_id: None,
            name: "club championship".into(),
            year: 2026,
            shots: 40,
            scoring: ScoreMode::Integer,
            scores_tenths: vec![3800, 3700, 3600],
            source: "The result list of the club".into(),
        };
        let mut input = session(40, 372, 3900);
        let built_in = session_comparisons(&input).unwrap().len();
        input.imported = Some(ReferenceResults {
            schema: SCHEMA.into(),
            name: "Our club".into(),
            updated: "2026-12-28".into(),
            results: vec![club("club_2026"), club(PARIS)],
        });
        assert_eq!(session_comparisons(&input).unwrap().len(), built_in + 1);
        let own = find(&input, "club_2026");
        assert_eq!(
            (own.place, own.places, own.same_shots),
            (Some(2), Some(4), true)
        );
        assert_eq!(find(&input, PARIS).name, "club championship");
        input.imported.as_mut().unwrap().results[0].shots = 0;
        assert!(session_comparisons(&input).is_err());
    }
}
