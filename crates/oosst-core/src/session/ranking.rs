//! Ranking of several sessions (FR-HUB-009, docs/12 §7a).
//!
//! The order of equal totals follows rule 6.15.1 of the general technical
//! rules of the ISSF:
//!
//! - Full-ring scores: the inner tens, then the 10-shot series from the last
//!   one back, then each shot from the last one back (an inner ten is
//!   better than another ten), then the decimal score of each shot from the
//!   last one back.
//! - Decimal scores: the 10-shot series from the last one back, then each
//!   shot from the last one back.
//!
//! Results that are equal in all steps have the same rank.

use super::{ShotKind, ShotStatus};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// The shots of one series of the tie rule. It does not depend on the
/// series size of the preset.
const TIE_SERIES: usize = 10;

/// The scores that decide the order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RankBy {
    Integer,
    Decimal,
}

/// One shot of a result. The fields are those of the session snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct RankShot {
    /// The record number: the order of the shots.
    pub number: u32,
    pub kind: ShotKind,
    pub status: ShotStatus,
    pub counted_int: u32,
    pub counted_tenths: u32,
    pub inner_ten: bool,
}

/// One session for the ranking: its shots of `kind` count.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct RankEntry {
    pub id: String,
    pub kind: ShotKind,
    pub shots: Vec<RankShot>,
}

/// The sessions of one ranking, as the UI sends them.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct RankInput {
    pub by: RankBy,
    pub entries: Vec<RankEntry>,
}

/// The step of the rule that decides between two results.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RankStep {
    Total,
    InnerTens,
    Series,
    Shots,
    DecimalShots,
}

/// The place of one session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Ranked {
    pub id: String,
    /// From 1. Equal results have the same rank, and the next rank is free.
    pub rank: usize,
    /// The step that puts this result behind the result before it. `None`
    /// for the first result and for an equal result.
    pub decided_by: Option<RankStep>,
}

/// The values of one result for the comparison, from the last shot back.
struct Key {
    total: u32,
    inner_tens: u32,
    series: Vec<u32>,
    shots: Vec<u32>,
    decimal_shots: Vec<u32>,
}

impl Key {
    fn new(entry: &RankEntry, by: RankBy) -> Self {
        let mut shots: Vec<&RankShot> = entry
            .shots
            .iter()
            .filter(|shot| shot.kind == entry.kind && shot.status.counts_in_statistics())
            .collect();
        shots.sort_by_key(|shot| shot.number);
        let value = |shot: &RankShot| match by {
            RankBy::Integer => shot.counted_int,
            RankBy::Decimal => shot.counted_tenths,
        };
        // As in `Totals`: a shot that counts 0 is no inner ten.
        let inner = |shot: &RankShot| u32::from(shot.inner_ten && shot.counted_int > 0);
        let back = shots.iter().rev();
        Self {
            total: shots.iter().map(|shot| value(shot)).sum(),
            inner_tens: shots.iter().map(|shot| inner(shot)).sum(),
            series: shots
                .rchunks(TIE_SERIES)
                .map(|series| series.iter().map(|shot| value(shot)).sum())
                .collect(),
            shots: back
                .clone()
                .map(|shot| match by {
                    RankBy::Integer => shot.counted_int * 2 + inner(shot),
                    RankBy::Decimal => shot.counted_tenths,
                })
                .collect(),
            decimal_shots: back.map(|shot| shot.counted_tenths).collect(),
        }
    }

    /// `Less` when `self` is the better result, with the deciding step.
    fn compare(&self, other: &Self, by: RankBy) -> (Ordering, Option<RankStep>) {
        let steps = [
            (RankStep::Total, other.total.cmp(&self.total)),
            (
                RankStep::InnerTens,
                match by {
                    RankBy::Integer => other.inner_tens.cmp(&self.inner_tens),
                    RankBy::Decimal => Ordering::Equal,
                },
            ),
            (RankStep::Series, back(&other.series, &self.series)),
            (RankStep::Shots, back(&other.shots, &self.shots)),
            (
                RankStep::DecimalShots,
                back(&other.decimal_shots, &self.decimal_shots),
            ),
        ];
        steps
            .into_iter()
            .find(|(_, order)| order.is_ne())
            .map_or((Ordering::Equal, None), |(step, order)| (order, Some(step)))
    }
}

/// Compares two lists value by value. A missing value counts as 0.
fn back(a: &[u32], b: &[u32]) -> Ordering {
    (0..a.len().max(b.len()))
        .map(|index| {
            let value = |list: &[u32]| list.get(index).copied().unwrap_or(0);
            value(a).cmp(&value(b))
        })
        .find(|order| order.is_ne())
        .unwrap_or(Ordering::Equal)
}

/// The ranking of `entries`, the best result first (FR-HUB-009). Equal
/// results keep the order of `entries`.
pub fn rank(entries: &[RankEntry], by: RankBy) -> Vec<Ranked> {
    let mut keyed: Vec<(&RankEntry, Key)> = entries
        .iter()
        .map(|entry| (entry, Key::new(entry, by)))
        .collect();
    keyed.sort_by(|(_, a), (_, b)| a.compare(b, by).0);
    let mut out: Vec<Ranked> = Vec::with_capacity(keyed.len());
    for (index, (entry, key)) in keyed.iter().enumerate() {
        let decided_by = index
            .checked_sub(1)
            .and_then(|before| keyed[before].1.compare(key, by).1);
        let rank = match (decided_by, out.last()) {
            (None, Some(before)) => before.rank,
            _ => index + 1,
        };
        out.push(Ranked {
            id: entry.id.clone(),
            rank,
            decided_by,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shots from decimal tenths. 104 and more is an inner ten here.
    fn entry(id: &str, tenths: &[u32]) -> RankEntry {
        RankEntry {
            id: id.to_owned(),
            kind: ShotKind::Match,
            shots: (1..)
                .zip(tenths)
                .map(|(number, &tenths)| RankShot {
                    number,
                    kind: ShotKind::Match,
                    status: ShotStatus::Valid,
                    counted_int: tenths / 10,
                    counted_tenths: tenths,
                    inner_ten: tenths >= 104,
                })
                .collect(),
        }
    }

    fn places(entries: &[RankEntry], by: RankBy) -> Vec<(String, usize, Option<RankStep>)> {
        rank(entries, by)
            .into_iter()
            .map(|place| (place.id, place.rank, place.decided_by))
            .collect()
    }

    fn check(best: &[u32], next: &[u32], by: RankBy, step: RankStep) {
        for entries in [
            [entry("best", best), entry("next", next)],
            [entry("next", next), entry("best", best)],
        ] {
            assert_eq!(
                places(&entries, by),
                [("best".into(), 1, None), ("next".into(), 2, Some(step))]
            );
        }
    }

    /// `count` shots of 9.0 with the `changes` (index, tenths).
    fn series(count: usize, changes: &[(usize, u32)]) -> Vec<u32> {
        let mut shots = vec![90; count];
        for &(index, tenths) in changes {
            shots[index] = tenths;
        }
        shots
    }

    #[test]
    fn fr_hub_009_full_ring_ties_follow_the_steps_of_the_rule() {
        use RankBy::Integer;
        // The total, also when the other one has more inner tens.
        check(&[100, 100], &[109, 95], Integer, RankStep::Total);
        // a) The inner tens, also when the other one has the better end.
        check(&[104, 90], &[90, 103], Integer, RankStep::InnerTens);
        // b) The last series: 10 + 9 against 9 + 10 in the first series.
        check(
            &series(20, &[(12, 100)]),
            &series(20, &[(2, 100)]),
            Integer,
            RankStep::Series,
        );
        // b) The last series is equal, the one before it decides.
        check(
            &series(30, &[(15, 100), (25, 100)]),
            &series(30, &[(5, 100), (25, 100)]),
            Integer,
            RankStep::Series,
        );
        // c) Shot by shot from the last one: an inner ten beats a ten.
        check(&[100, 104], &[104, 100], Integer, RankStep::Shots);
        check(&[90, 100], &[100, 90], Integer, RankStep::Shots);
        // d) The decimal score of the last shot.
        check(&[95, 97], &[97, 95], Integer, RankStep::DecimalShots);
    }

    #[test]
    fn fr_hub_009_decimal_ties_do_not_use_the_inner_tens() {
        use RankBy::Decimal;
        check(&[95, 95], &[104, 85], Decimal, RankStep::Total);
        // Equal totals: `a` has the inner ten, `b` has the better last shot.
        check(&[95, 100], &[104, 91], Decimal, RankStep::Shots);
        check(
            &series(20, &[(12, 100)]),
            &series(20, &[(2, 100)]),
            Decimal,
            RankStep::Series,
        );
    }

    #[test]
    fn fr_hub_009_equal_results_have_one_rank_and_the_next_rank_is_free() {
        let entries = [
            entry("a", &[95]),
            entry("b", &[100]),
            entry("c", &[95]),
            entry("d", &[80]),
        ];
        assert_eq!(
            places(&entries, RankBy::Integer),
            [
                ("b".into(), 1, None),
                ("a".into(), 2, Some(RankStep::Total)),
                ("c".into(), 2, None),
                ("d".into(), 4, Some(RankStep::Total)),
            ]
        );
        assert!(rank(&[], RankBy::Decimal).is_empty());
    }

    #[test]
    fn fr_hub_009_only_valid_shots_of_the_kind_count() {
        let mut a = entry("a", &[90, 109, 109, 109]);
        a.shots[1].kind = ShotKind::Sighter;
        a.shots[2].status = ShotStatus::Deleted;
        a.shots[3].status = ShotStatus::Excluded;
        // The list of the shots can have each order.
        let mut b = entry("b", &[80, 95]);
        b.shots.reverse();
        let mut c = entry("c", &[95, 80]);
        c.shots.reverse();
        assert_eq!(
            places(&[a, c, b], RankBy::Integer),
            [
                ("b".into(), 1, None),
                ("c".into(), 2, Some(RankStep::Shots)),
                ("a".into(), 3, Some(RankStep::Total)),
            ]
        );
    }
}
