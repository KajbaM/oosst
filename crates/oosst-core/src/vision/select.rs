//! Candidate selection when several blobs qualify (FR-DET-006,
//! docs/08 §5): `score = 0.4·confidence + 0.3·size_score +
//! 0.3·proximity_score`. Shared by the detectors and the fusion stage.

use super::types::{Candidate, Hints};
use core::cmp::Ordering;

const W_CONFIDENCE: f64 = 0.4;
const W_SIZE: f64 = 0.3;
const W_PROXIMITY: f64 = 0.3;
/// Relative radius error up to which the size score is 1: the shooter moves
/// towards and away from the target (docs/08 §4.1).
const SIZE_FULL: f64 = 0.10;
/// Relative radius error at which the size score reaches 0 (docs/08 §4.1).
const SIZE_ZERO: f64 = 0.30;
/// Proximity score without a prediction (docs/08 §5).
const NO_PREDICTION_PROXIMITY: f64 = 0.5;

/// 1 for a relative radius error of at most 0.10, then linear to 0 at
/// 0.30, or 1 when the expected radius is unknown (docs/08 §4.1 step 9). Implements FR-DET-006.
pub fn size_score(r: f64, r_expected: Option<f64>) -> f64 {
    match r_expected {
        Some(expected) if expected > 0.0 && r.is_finite() => {
            let error = (r - expected).abs() / expected;
            1.0 - ((error - SIZE_FULL) / (SIZE_ZERO - SIZE_FULL)).clamp(0.0, 1.0)
        }
        Some(_) => 0.0,
        None => 1.0,
    }
}

/// `1 − min(1, ‖c − c_pred‖ / (2·r_expected))`, or 0.5 without a
/// prediction (docs/08 §5). Without `r_expected` the candidate's own
/// radius scales the distance (Q-DET-3). Implements FR-DET-006.
pub fn proximity_score(candidate: &Candidate, hints: &Hints) -> f64 {
    let Some((pu, pv)) = hints.predicted else {
        return NO_PREDICTION_PROXIMITY;
    };
    let scale = 2.0 * hints.r_expected.unwrap_or(candidate.r);
    if scale.is_nan() || scale <= 0.0 {
        return 0.0;
    }
    let (du, dv) = (candidate.u - pu, candidate.v - pv);
    let distance = libm::sqrt(du * du + dv * dv);
    if !distance.is_finite() {
        return 0.0;
    }
    1.0 - (distance / scale).min(1.0)
}

/// The docs/08 §5 selection score in [0, 1]. Implements FR-DET-006.
pub fn selection_score(candidate: &Candidate, hints: &Hints) -> f64 {
    W_CONFIDENCE * candidate.confidence.clamp(0.0, 1.0)
        + W_SIZE * size_score(candidate.r, hints.r_expected)
        + W_PROXIMITY * proximity_score(candidate, hints)
}

/// Look of a blob that the image border cuts: its shape is not known.
const LOOK_BORDER: f64 = 0.5;

/// How much a blob of D1 looks like the black disc, in [0, 1]:
/// axis_ratio^16 · √(contrast / 255) (docs/08 §3). The camera looks along
/// the barrel, so the disc is almost a circle: a tilt of 5° gives 0.94 and
/// an axis ratio of 0.9 gives 0.19. The contrast has less weight, because an
/// object in the room can be darker than a disc in dim light. Implements
/// FR-DET-018.
pub fn disc_look(blob: &Candidate) -> f64 {
    let shape = blob.quality.axis_ratio.map_or(LOOK_BORDER, |ratio| {
        (0..4).fold(ratio.clamp(0.0, 1.0), |power, _| power * power)
    });
    let contrast = blob.quality.contrast.unwrap_or(0.0) / 255.0;
    shape * libm::sqrt(contrast.clamp(0.0, 1.0))
}

/// Sorts candidates best first by [`selection_score`]. Ties keep the
/// input order (stable sort), so the result is deterministic (A15).
/// Implements FR-DET-006.
pub fn rank_candidates(candidates: &mut [Candidate], hints: &Hints) {
    candidates.sort_by(|a, b| {
        selection_score(b, hints)
            .partial_cmp(&selection_score(a, hints))
            .unwrap_or(Ordering::Equal)
    });
}

/// The highest-scoring candidate, if any (first one on ties).
/// Implements FR-DET-006.
pub fn select_best<'a>(candidates: &'a [Candidate], hints: &Hints) -> Option<&'a Candidate> {
    candidates
        .iter()
        .fold(None, |best: Option<&Candidate>, c| match best {
            Some(b) if selection_score(b, hints) >= selection_score(c, hints) => Some(b),
            _ => Some(c),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vision::types::{Method, Quality};

    fn candidate(u: f64, v: f64, r: f64, confidence: f64) -> Candidate {
        Candidate {
            u,
            v,
            r,
            confidence,
            method: Method::D1,
            quality: Quality::default(),
        }
    }

    #[test]
    fn fr_det_006_component_scores_follow_the_spec() {
        assert_eq!(size_score(50.0, None), 1.0);
        assert_eq!(size_score(50.0, Some(50.0)), 1.0);
        assert_eq!(size_score(54.9, Some(50.0)), 1.0);
        assert!((size_score(60.0, Some(50.0)) - 0.5).abs() < 1e-12);
        assert_eq!(size_score(70.0, Some(50.0)), 0.0);
        let c = candidate(110.0, 100.0, 50.0, 1.0);
        let mut hints = Hints::default();
        assert_eq!(proximity_score(&c, &hints), 0.5);
        hints.predicted = Some((100.0, 100.0));
        hints.r_expected = Some(40.0);
        assert!((proximity_score(&c, &hints) - (1.0 - 10.0 / 80.0)).abs() < 1e-12);
        hints.r_expected = None;
        assert!((proximity_score(&c, &hints) - 0.9).abs() < 1e-12);
        let far = candidate(400.0, 100.0, 50.0, 1.0);
        assert_eq!(proximity_score(&far, &hints), 0.0);
        hints.r_expected = Some(50.0);
        let score = selection_score(&candidate(100.0, 100.0, 50.0, 0.8), &hints);
        assert!((score - (0.4 * 0.8 + 0.3 + 0.3)).abs() < 1e-12);
    }

    #[test]
    fn fr_det_006_ranking_prefers_the_predicted_and_expected_disk() {
        let hints = Hints {
            r_expected: Some(50.0),
            predicted: Some((300.0, 200.0)),
            ..Hints::default()
        };
        let number = candidate(100.0, 100.0, 45.0, 0.95);
        let disk = candidate(302.0, 199.0, 50.5, 0.9);
        let mut list = [number, disk];
        rank_candidates(&mut list, &hints);
        assert_eq!(list[0], disk);
        assert_eq!(select_best(&[number, disk], &hints), Some(&disk));
        assert_eq!(select_best(&[], &hints), None);
        // Equal scores keep the input order.
        let left = candidate(298.0, 200.0, 50.0, 0.9);
        let right = candidate(302.0, 200.0, 50.0, 0.9);
        let mut ties = [right, left];
        rank_candidates(&mut ties, &hints);
        assert_eq!(ties, [right, left]);
        assert_eq!(select_best(&[left, right], &hints), Some(&left));
    }

    #[test]
    fn fr_det_018_the_look_prefers_a_round_shape_to_a_high_contrast() {
        let look = |axis_ratio: Option<f64>, contrast: f64| {
            let quality = Quality {
                axis_ratio,
                contrast: Some(contrast),
                ..Quality::default()
            };
            disc_look(&Candidate {
                quality,
                ..candidate(0.0, 0.0, 50.0, 1.0)
            })
        };
        assert_eq!(look(Some(1.0), 255.0), 1.0);
        assert!((look(Some(0.9), 255.0) - libm::pow(0.9, 16.0)).abs() < 1e-12);
        assert!((look(Some(1.0), 63.75) - 0.5).abs() < 1e-12);
        // A dim disc and a dark object that is not round.
        assert!(look(Some(0.99), 35.0) > look(Some(0.9), 140.0));
        // The image border cuts the blob, or the blob is not dark.
        assert_eq!(look(None, 255.0), 0.5);
        assert_eq!(look(Some(1.0), -10.0), 0.0);
        assert_eq!(disc_look(&candidate(0.0, 0.0, 50.0, 1.0)), 0.0);
    }
}
