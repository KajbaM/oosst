//! The robust circle fit of D2: seeded RANSAC, then a refinement on the
//! inliers (FR-DET-002, docs/08 §4.2 step 4).

use super::D2;
use crate::vision::circle::{self, Circle};
use rand_chacha::ChaCha8Rng;
use rand_core::{Rng, SeedableRng};

/// Gauss–Newton iterations of the geometric fit (§4.2 step 4).
const GAUSS_NEWTON_ITERS: u32 = 3;
/// Fixed RANSAC seed: the same frame always gives the same fit (A15).
const RANSAC_SEED: u64 = 0x0D2_5EED;
/// Inlier re-selection rounds after RANSAC (refit on the refined circle).
const REFIT_ROUNDS: usize = 2;

impl D2 {
    /// RANSAC hypothesis search then Taubin + Gauss–Newton refinement on
    /// the inliers (§4.2 step 4). `tol` is the inlier tolerance in px.
    pub(super) fn robust_fit(
        &self,
        points: &[(f64, f64)],
        c0: (f64, f64),
        r0: f64,
        fixed: Option<f64>,
        tol: f64,
    ) -> Option<Circle> {
        let band = self.settings.search_band;
        let (r_lo, r_hi) = (r0 * (1.0 - band), r0 * (1.0 + band));
        let n = points.len();
        let mut rng = ChaCha8Rng::seed_from_u64(RANSAC_SEED);
        let mut best: Option<(Circle, usize, f64)> = None;
        for _ in 0..self.settings.ransac_iters {
            let [a, b, c] = distinct3(&mut rng, n);
            let hypothesis = match fixed {
                Some(r) => circle::through_2_fixed(points[a], points[b], r, c0),
                None => circle::through_3(points[a], points[b], points[c])
                    .filter(|h| h.r >= r_lo && h.r <= r_hi),
            };
            let Some(h) = hypothesis else { continue };
            let former = best.as_ref().map(|&(_, count, sum)| (count, sum));
            if let Some((count, sum)) = score(points, &h, tol, former) {
                best = Some((h, count, sum));
            }
        }
        let mut current = match best {
            Some((h, _, _)) => h,
            None => match fixed {
                Some(r) => Circle {
                    u: c0.0,
                    v: c0.1,
                    r,
                },
                None => circle::taubin(points, None)?,
            },
        };
        let mut inliers = Vec::with_capacity(n);
        for _ in 0..REFIT_ROUNDS {
            inliers.clear();
            inliers.extend(
                points
                    .iter()
                    .copied()
                    .filter(|p| current.residual(*p).abs() <= tol),
            );
            if inliers.len() < 3 {
                break;
            }
            current = match fixed {
                Some(r) => circle::gauss_newton(&inliers, current, Some(r), GAUSS_NEWTON_ITERS),
                None => {
                    let start = circle::taubin(&inliers, None).unwrap_or(current);
                    circle::gauss_newton(&inliers, start, None, GAUSS_NEWTON_ITERS)
                }
            };
        }
        (current.u.is_finite() && current.v.is_finite() && current.r > 0.0).then_some(current)
    }
}

/// The number of inliers of a circle and the sum of their residuals. `None`
/// when `best` has more inliers, or as many with a sum that is not larger.
/// The function stops as soon as this is sure: the sum only grows.
pub(super) fn score(
    points: &[(f64, f64)],
    circle: &Circle,
    tol: f64,
    best: Option<(usize, f64)>,
) -> Option<(usize, f64)> {
    let mut count = 0;
    let mut sum = 0.0;
    for (rest, p) in (0..points.len()).rev().zip(points) {
        let e = circle.residual(*p).abs();
        if e <= tol {
            count += 1;
            sum += e;
        }
        if best.is_some_and(|(most, least)| {
            count + rest < most || (count + rest == most && sum >= least)
        }) {
            return None;
        }
    }
    Some((count, sum))
}

/// Three distinct indices in 0..n (n ≥ 2; the third may repeat for n = 2,
/// which only the fixed-radius path uses and ignores).
fn distinct3(rng: &mut ChaCha8Rng, n: usize) -> [usize; 3] {
    let n64 = n as u64;
    let a = (rng.next_u64() % n64) as usize;
    let b = (a + 1 + (rng.next_u64() % (n64 - 1).max(1)) as usize) % n;
    let mut c = (rng.next_u64() % n64) as usize;
    for _ in 0..8 {
        if n < 3 || (c != a && c != b) {
            break;
        }
        c = (rng.next_u64() % n64) as usize;
    }
    [a, b, c]
}
