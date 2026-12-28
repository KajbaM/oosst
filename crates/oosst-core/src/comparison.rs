//! Comparison of a session with the results of international competitions
//! for the share image (FR-REP-011, docs/11 §6.2).
//!
//! `data/comparisons.json` has world records and complete result lists,
//! each with its public source. It has no names of athletes. The rule
//! changes no value of the session. A session with another number of shots
//! than the competition is compared by its average ("pace").

use crate::highlights::AVERAGE_MIN_SHOTS;
use crate::session_stats::{session_statistics, SessionShot, SessionStatsOptions};
use crate::settings::ScoreMode;
use serde::{Deserialize, Serialize};

const DATA: &str = include_str!("../../../data/comparisons.json");
pub const SCHEMA: &str = "oosst.comparisons.v1";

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
        if document.schema != SCHEMA {
            return Err(format!("The schema must be {SCHEMA}"));
        }
        for result in &document.results {
            let highest = result.shots.saturating_mul(match result.scoring {
                ScoreMode::Integer => 100,
                ScoreMode::Decimal => 109,
            });
            let scores = &result.scores_tenths;
            let problem = if result.shots == 0 {
                "no shots"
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
        Ok(document)
    }
}

/// The session and its result shots.
#[derive(Clone, Debug, Deserialize)]
pub struct ComparisonInput {
    #[serde(default)]
    pub discipline_id: Option<String>,
    pub target_id: String,
    pub shots: Vec<SessionShot>,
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
    /// `score_tenths` in percent of `best_tenths`, not rounded up.
    pub percent: f64,
    /// The place in the competition, with equal scores on the same place.
    pub place: Option<usize>,
    /// The athletes of the competition, and this session.
    pub places: Option<usize>,
    /// Positions of the competition scores from 0 (lowest) to 1 (highest).
    pub marks: Vec<f64>,
    /// The position of the session on the same scale.
    pub mark: f64,
}

/// The comparisons of a session with the built-in results, in file order.
pub fn session_comparisons(input: &ComparisonInput) -> Result<Vec<Comparison>, String> {
    Ok(compare(input, &ReferenceResults::parse(DATA)?.results))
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
    results
        .iter()
        .filter(|result| match input.discipline_id.as_deref() {
            Some(id) => id == result.discipline_id,
            None => result.target_id.as_ref() == Some(&input.target_id),
        })
        .filter_map(|result| comparison(&totals, result))
        .collect()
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
        percent: (u64::from(score) * 1000 / u64::from(best)) as f64 / 10.0,
        place: field.then_some(better + 1),
        places: field.then_some(result.scores_tenths.len() + 1),
        marks: result.scores_tenths.iter().map(|s| position(*s)).collect(),
        mark: position(score),
    })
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
        assert_eq!((field.marks.len(), field.marks[0]), (33, 1.0));
        assert_eq!(field.marks[32], 0.0);
        assert!((field.mark - 0.7).abs() < 1e-9);
        let record = find(&session(60, 575, 6011), "world_record_10m_air_pistol_men");
        assert_eq!((record.place, record.percent), (None, 96.8));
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
        assert!(with("\"shots\": 60", "\"shots\": 0").contains("no shots"));
    }
}
