//! Live-fire hole detection (FR-CAL-013, docs/10 §6.6a).
//!
//! The camera moves with the gun, so the target moves in the image. The
//! module puts the pixels of a steady frame into a grid that is fixed to
//! the target, in nominal mm, and averages the frames before and after a
//! shot. [`find_hole`] compares the two averages:
//!
//! 1. A least-squares fit removes the change of the light (gain, offset)
//!    and a small registration error (shift, rotation, scale).
//! 2. A disc of the projectile diameter finds the largest change.
//! 3. The change must fill the disc, must have the size of the disc and
//!    must be the only one. The confidence shows how well this is true.
//!
//! A hole is dark on the paper and can be light or dark in the black, so
//! the sign of the change is not used.

use super::LumaFrame;
use crate::geometry::{AimTransform, TransformError};
use crate::AimPosition;

/// Cells in the projectile diameter.
const CELLS_PER_DIAMETER: f64 = 7.0;
/// Largest number of cells on one side of the grid.
const MAX_SIDE: usize = 641;
/// Fewest frames in a cell on each side of the shot.
pub const MIN_FRAMES: u16 = 5;
/// A changed cell differs by at least this many grey levels.
const MIN_CONTRAST: f64 = 12.0;
/// A changed cell differs by at least this multiple of its noise.
const MIN_SIGMAS: f64 = 4.0;
/// The registration error that the fit can leave, in cells. At an edge it
/// gives a change of this value times the gradient.
const REGISTRATION_CELLS: f64 = 0.35;
/// A change with at least this ratio of its two axes is a full disc. The
/// edge of the black takes a line out of a hole.
const FULL_ROUNDNESS: f64 = 0.8;
/// Rounds of the robust fit.
const FIT_ROUNDS: usize = 10;
/// The residual with half weight in the first and in the last round, grey
/// levels.
const FIRST_LIMIT: f64 = 60.0;
const LAST_LIMIT: f64 = 4.0;
/// Largest movement of the grid in one round, cells.
const MAX_STEP_CELLS: f64 = 2.0;
/// The lowest confidence that is "high" (docs/10 §6.6a). Only such a hole
/// changes the zero.
pub const HIGH_CONFIDENCE: f64 = 0.6;

/// Maps an offset from the target centre in nominal mm (x right, y up) to
/// an offset from the disc centre in raw pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TargetToImage {
    m: [[f64; 2]; 2],
}

impl TargetToImage {
    /// The inverse of the linear part of the aim transform. The zero does
    /// not apply: a hole is a point of the target, not an aim.
    pub fn new(transform: &AimTransform) -> Result<Self, TransformError> {
        let origin = transform.raw_to_aim(0.0, 0.0)?;
        let along_u = transform.raw_to_aim(1.0, 0.0)?;
        let along_v = transform.raw_to_aim(0.0, 1.0)?;
        // The aim moves against the disc.
        let (a, c) = (origin.x_mm - along_u.x_mm, origin.y_mm - along_u.y_mm);
        let (b, d) = (origin.x_mm - along_v.x_mm, origin.y_mm - along_v.y_mm);
        let det = a * d - b * c;
        if !det.is_finite() || det.abs() < 1e-12 {
            return Err(TransformError::InvalidScale);
        }
        Ok(Self {
            m: [[d / det, -b / det], [-c / det, a / det]],
        })
    }

    pub fn pixels(&self, x_mm: f64, y_mm: f64) -> (f64, f64) {
        (
            self.m[0][0] * x_mm + self.m[0][1] * y_mm,
            self.m[1][0] * x_mm + self.m[1][1] * y_mm,
        )
    }
}

/// The average of steady frames on a grid that is fixed to the target.
#[derive(Clone, Debug)]
pub struct TargetPatch {
    side: usize,
    pitch_mm: f64,
    frames: u16,
    count: Vec<u16>,
    sum: Vec<f32>,
    square: Vec<f32>,
}

impl TargetPatch {
    /// An empty grid that covers ±`half_mm` about the target centre, for
    /// holes of `diameter_mm` (nominal mm).
    pub fn new(half_mm: f64, diameter_mm: f64) -> Self {
        let fine = diameter_mm.max(0.1) / CELLS_PER_DIAMETER;
        let half_cells =
            (libm::ceil(half_mm.max(diameter_mm) / fine) as usize).clamp(1, (MAX_SIDE - 1) / 2);
        let side = 2 * half_cells + 1;
        let pitch_mm = (half_mm.max(diameter_mm) / half_cells as f64).max(fine);
        Self {
            side,
            pitch_mm,
            frames: 0,
            count: vec![0; side * side],
            sum: vec![0.0; side * side],
            square: vec![0.0; side * side],
        }
    }

    pub fn frames(&self) -> u16 {
        self.frames
    }

    /// Removes all frames and keeps the memory.
    pub fn clear(&mut self) {
        self.frames = 0;
        self.count.fill(0);
        self.sum.fill(0.0);
        self.square.fill(0.0);
    }

    fn mm(&self, index: usize) -> f64 {
        (index as f64 - (self.side / 2) as f64) * self.pitch_mm
    }

    /// Adds a frame whose disc centre is at (`u_px`, `v_px`). Cells outside
    /// the frame do not count.
    pub fn add(&mut self, frame: &LumaFrame<'_>, u_px: f64, v_px: f64, map: &TargetToImage) {
        if self.frames == u16::MAX || !u_px.is_finite() || !v_px.is_finite() {
            return;
        }
        self.frames += 1;
        let (width, height) = (frame.width as usize, frame.height as usize);
        let stride = frame.stride as usize;
        if width < 2 || height < 2 {
            return;
        }
        let (step_u, step_v) = map.pixels(self.pitch_mm, 0.0);
        for row in 0..self.side {
            let (du, dv) = map.pixels(self.mm(0), -self.mm(row));
            for column in 0..self.side {
                let u = u_px + du + step_u * column as f64;
                let v = v_px + dv + step_v * column as f64;
                if !(u >= 0.0 && v >= 0.0 && u < (width - 1) as f64 && v < (height - 1) as f64) {
                    continue;
                }
                let (x, y) = (u as usize, v as usize);
                let (fx, fy) = (u - x as f64, v - y as f64);
                let at = |x: usize, y: usize| f64::from(frame.data[y * stride + x]);
                let value = (at(x, y) * (1.0 - fx) + at(x + 1, y) * fx) * (1.0 - fy)
                    + (at(x, y + 1) * (1.0 - fx) + at(x + 1, y + 1) * fx) * fy;
                let cell = row * self.side + column;
                self.count[cell] += 1;
                self.sum[cell] += value as f32;
                self.square[cell] += (value * value) as f32;
            }
        }
    }

    /// Adds the frames of another grid of the same size.
    pub fn merge(&mut self, other: &Self) {
        if self.side != other.side {
            return;
        }
        self.frames = self.frames.saturating_add(other.frames);
        for cell in 0..self.count.len() {
            self.count[cell] = self.count[cell].saturating_add(other.count[cell]);
            self.sum[cell] += other.sum[cell];
            self.square[cell] += other.square[cell];
        }
    }

    /// Mean and variance of the mean of a cell.
    fn mean(&self, cell: usize) -> Option<(f64, f64)> {
        let n = self.count[cell];
        if n < MIN_FRAMES {
            return None;
        }
        let n = f64::from(n);
        let mean = f64::from(self.sum[cell]) / n;
        let variance = (f64::from(self.square[cell]) / n - mean * mean).max(0.0);
        Some((mean, variance / (n - 1.0)))
    }
}

/// A new hole in the target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoundHole {
    /// The centre of the hole on the target, nominal mm.
    pub position: AimPosition,
    /// 0 to 1; see [`HIGH_CONFIDENCE`].
    pub confidence: f64,
}

/// Why [`find_hole`] has no result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoHole {
    /// Fewer than [`MIN_FRAMES`] steady frames before or after the shot,
    /// or the target is not in the frames.
    FewFrames,
    /// The two averages do not differ in a disc of the projectile size.
    NoChange,
}

/// Finds the hole of `diameter_mm` that `after` has and `before` does not
/// have. The two grids have the same size.
pub fn find_hole(
    before: &TargetPatch,
    after: &TargetPatch,
    diameter_mm: f64,
) -> Result<FoundHole, NoHole> {
    if before.side != after.side || before.frames < MIN_FRAMES || after.frames < MIN_FRAMES {
        return Err(NoHole::FewFrames);
    }
    let (from, to) = (Average::new(before), Average::new(after));
    let mut fit = Fit::default();
    let mut limit = FIRST_LIMIT;
    for _ in 0..FIT_ROUNDS {
        if !fit.improve(&from, &to, limit) {
            return Err(NoHole::FewFrames);
        }
        limit = (limit * 0.6).max(LAST_LIMIT);
    }
    let changed = fit.changed(&from, &to);
    let mut hole = search(before, &changed, diameter_mm)?;
    // The hole on the target as the camera saw it before the shot: the
    // cant of the gun at the shot is the cant of the calibration.
    let middle = (before.side / 2) as f64;
    let (x, y) = (
        hole.position.x_mm / before.pitch_mm,
        -hole.position.y_mm / before.pitch_mm,
    );
    let (dx, dy) = fit.shift(x, y, middle);
    hole.position = AimPosition {
        x_mm: (x + dx) * before.pitch_mm,
        y_mm: -(y + dy) * before.pitch_mm,
    };
    Ok(hole)
}

/// The mean of each cell and the variance of the mean. NaN without
/// sufficient frames.
struct Average {
    side: usize,
    mean: Vec<f64>,
    variance: Vec<f64>,
}

impl Average {
    fn new(patch: &TargetPatch) -> Self {
        let (mean, variance) = (0..patch.side * patch.side)
            .map(|cell| patch.mean(cell).unwrap_or((f64::NAN, f64::NAN)))
            .unzip();
        Self {
            side: patch.side,
            mean,
            variance,
        }
    }

    /// Value, gradient (grey levels per cell) and variance at a point of
    /// the grid. `None` outside the grid and near a cell without a mean.
    fn at(&self, x: f64, y: f64) -> Option<[f64; 4]> {
        let last = (self.side - 2) as f64;
        if !(x >= 1.0 && y >= 1.0 && x < last && y < last) {
            return None;
        }
        let (column, row) = (x as usize, y as usize);
        let (fx, fy) = (x - column as f64, y - row as f64);
        let index = row * self.side + column;
        let line =
            |values: &[f64], start: usize| values[start] * (1.0 - fx) + values[start + 1] * fx;
        let value = |shift_x: isize, shift_y: isize| {
            let start = index.wrapping_add_signed(shift_y * self.side as isize + shift_x);
            line(&self.mean, start) * (1.0 - fy) + line(&self.mean, start + self.side) * fy
        };
        let result = [
            value(0, 0),
            (value(1, 0) - value(-1, 0)) / 2.0,
            (value(0, 1) - value(0, -1)) / 2.0,
            self.variance[index],
        ];
        result.iter().all(|v| v.is_finite()).then_some(result)
    }
}

/// Number of terms of the fit: gain, offset, shift x and y, rotation,
/// scale.
const TERMS: usize = 6;

/// The change from `before` to `after` without a hole: the light, and the
/// registration error as a movement of the grid.
struct Fit {
    gain: f64,
    offset: f64,
    /// Shift x and y, rotation and scale, in cells at the grid border.
    motion: [f64; 4],
}

impl Default for Fit {
    fn default() -> Self {
        Self {
            gain: 1.0,
            offset: 0.0,
            motion: [0.0; 4],
        }
    }
}

impl Fit {
    /// The movement of the point (x, y), in cells from the grid centre.
    fn shift(&self, x: f64, y: f64, middle: f64) -> (f64, f64) {
        let [shift_x, shift_y, rotation, scale] = self.motion;
        let (x, y) = (x / middle, y / middle);
        (
            shift_x - rotation * y + scale * x,
            shift_y + rotation * x + scale * y,
        )
    }

    /// Calls `each` with the grid index, the position from the centre
    /// (1 = border), the moved `before` point and the `after` value.
    fn cells(&self, before: &Average, mut each: impl FnMut(usize, f64, f64, [f64; 4])) {
        let side = before.side;
        let middle = (side / 2) as f64;
        for row in 0..side {
            for column in 0..side {
                let (x, y) = (column as f64 - middle, row as f64 - middle);
                let (dx, dy) = self.shift(x, y, middle);
                if let Some(point) = before.at(column as f64 + dx, row as f64 + dy) {
                    each(row * side + column, x / middle, y / middle, point);
                }
            }
        }
    }

    /// One round of the robust least-squares fit. A cell whose difference
    /// is `limit` has half weight: an edge with a registration error keeps
    /// a part of its weight in the first rounds, and a new hole loses its
    /// weight. `false` with too few cells.
    fn improve(&mut self, before: &Average, after: &Average, limit: f64) -> bool {
        let mut normal = [[0.0; TERMS + 1]; TERMS];
        let mut used = 0_usize;
        self.cells(before, |index, x, y, [value, gx, gy, _]| {
            let target = after.mean[index];
            if !target.is_finite() {
                return;
            }
            used += 1;
            let size = (target - self.gain * value - self.offset) / limit;
            let weight = 1.0 / (1.0 + size * size);
            let row = [value / 100.0, 1.0, gx, gy, x * gy - y * gx, x * gx + y * gy];
            for i in 0..TERMS {
                for j in 0..TERMS {
                    normal[i][j] += weight * row[i] * row[j];
                }
                normal[i][TERMS] += weight * row[i] * target;
            }
        });
        if used < 100 {
            return false;
        }
        let Some(solution) = solve(normal) else {
            return true;
        };
        self.gain = solution[0] / 100.0;
        self.offset = solution[1];
        if self.gain > 0.1 {
            for (motion, step) in self.motion.iter_mut().zip(&solution[2..]) {
                *motion += (step / self.gain).clamp(-MAX_STEP_CELLS, MAX_STEP_CELLS);
            }
        }
        true
    }

    /// The size of the difference of each cell that the fit does not
    /// explain, 0 for the other cells; `None` without a value.
    fn changed(&self, before: &Average, after: &Average) -> Vec<Option<f64>> {
        let mut changed = vec![None; before.mean.len()];
        self.cells(before, |index, _, _, [value, gx, gy, variance]| {
            let difference = (after.mean[index] - self.gain * value - self.offset).abs();
            if difference.is_finite() {
                let noise = libm::sqrt(variance + after.variance[index] + 0.25);
                let edge = libm::hypot(gx, gy) * REGISTRATION_CELLS;
                let limit = (MIN_SIGMAS * noise).max(MIN_CONTRAST) + edge;
                changed[index] = Some(if difference > limit { difference } else { 0.0 });
            }
        });
        changed
    }
}

/// Gauss elimination with a pivot search. A term without data (no edge in
/// the frame) gets the coefficient 0.
fn solve(mut a: [[f64; TERMS + 1]; TERMS]) -> Option<[f64; TERMS]> {
    for (i, row) in a.iter_mut().enumerate() {
        // A small ridge keeps a term without data at 0.
        row[i] += 1e-6 * row[i].abs() + 1e-9;
    }
    for i in 0..TERMS {
        let pivot = (i..TERMS).max_by(|&p, &q| a[p][i].abs().total_cmp(&a[q][i].abs()))?;
        a.swap(i, pivot);
        if a[i][i].abs() < 1e-12 {
            return None;
        }
        let source = a[i];
        for (k, row) in a.iter_mut().enumerate() {
            if k != i {
                let factor = row[i] / source[i];
                for (value, from) in row.iter_mut().zip(source) {
                    *value -= factor * from;
                }
            }
        }
    }
    let mut solution = [0.0; TERMS];
    for (i, value) in solution.iter_mut().enumerate() {
        *value = a[i][TERMS] / a[i][i];
    }
    solution
        .iter()
        .all(|value| value.is_finite())
        .then_some(solution)
}

/// Finds the disc with the most changed cells and its confidence.
fn search(
    patch: &TargetPatch,
    changed: &[Option<f64>],
    diameter_mm: f64,
) -> Result<FoundHole, NoHole> {
    let side = patch.side;
    let radius = diameter_mm / 2.0 / patch.pitch_mm;
    let reach = libm::ceil(radius) as isize;
    // (changed, valid) cells within `r` cells of (x, y), from `inner`.
    let count = |x: f64, y: f64, inner: f64, r: f64| {
        let span = libm::ceil(r) as isize + 1;
        let (cx, cy) = (libm::round(x) as isize, libm::round(y) as isize);
        let (mut hits, mut valid) = (0_u32, 0_u32);
        for row in (cy - span).max(0)..=(cy + span).min(side as isize - 1) {
            for column in (cx - span).max(0)..=(cx + span).min(side as isize - 1) {
                let distance = libm::hypot(column as f64 - x, row as f64 - y);
                if distance > r || distance <= inner {
                    continue;
                }
                if let Some(hit) = changed[row as usize * side + column as usize] {
                    valid += 1;
                    hits += u32::from(hit > 0.0);
                }
            }
        }
        (hits, valid)
    };
    // Only discs about a changed cell can be the best disc.
    let mut discs: Vec<(u32, usize)> = changed
        .iter()
        .enumerate()
        .filter(|(_, hit)| hit.is_some_and(|size| size > 0.0))
        .map(|(index, _)| {
            let (x, y) = ((index % side) as f64, (index / side) as f64);
            (count(x, y, -1.0, radius).0, index)
        })
        .collect();
    discs.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let (_, first) = *discs.first().ok_or(NoHole::NoChange)?;
    let (mut x, mut y) = ((first % side) as f64, (first / side) as f64);
    // The centre of the changed cells in a slightly larger disc.
    for _ in 0..5 {
        let span = reach + 2;
        let (cx, cy) = (libm::round(x) as isize, libm::round(y) as isize);
        let (mut n, mut sum_x, mut sum_y) = (0.0, 0.0, 0.0);
        for row in (cy - span).max(0)..=(cy + span).min(side as isize - 1) {
            for column in (cx - span).max(0)..=(cx + span).min(side as isize - 1) {
                let near = libm::hypot(column as f64 - x, row as f64 - y) <= radius * 1.3;
                if near
                    && changed[row as usize * side + column as usize].is_some_and(|size| size > 0.0)
                {
                    n += 1.0;
                    sum_x += column as f64;
                    sum_y += row as f64;
                }
            }
        }
        if n == 0.0 {
            return Err(NoHole::NoChange);
        }
        (x, y) = (sum_x / n, sum_y / n);
    }
    (x, y) = covering_disc(side, changed, (x, y), radius);
    let share = |(hits, valid): (u32, u32)| {
        if valid == 0 {
            0.0
        } else {
            f64::from(hits) / f64::from(valid)
        }
    };
    let area = std::f64::consts::PI * radius * radius;
    let (hits, valid) = count(x, y, -1.0, radius);
    // The hole must be in the grid as a whole.
    let filled = share((hits, valid)) * (f64::from(valid) / area).min(1.0);
    let around = share(count(x, y, radius * 1.4, radius * 2.2));
    // A new hole that is partly in an old hole changes only a crescent.
    let round = roundness(side, changed, (x, y), radius * 1.4);
    // The largest change at another place.
    let other = discs
        .iter()
        .find(|(_, index)| {
            let (ox, oy) = ((index % side) as f64, (index / side) as f64);
            libm::hypot(ox - x, oy - y) > radius * 3.0
        })
        .map_or(0.0, |(hits, _)| f64::from(*hits) / area);
    if filled < 0.3 {
        return Err(NoHole::NoChange);
    }
    let round = (round / FULL_ROUNDNESS).min(1.0);
    let alone = 1.0 - (other / filled).min(1.0);
    let confidence = filled * (1.0 - around) * alone * round * round;
    Ok(FoundHole {
        position: AimPosition {
            x_mm: (x - (side / 2) as f64) * patch.pitch_mm,
            y_mm: -(y - (side / 2) as f64) * patch.pitch_mm,
        },
        confidence: confidence.clamp(0.0, 1.0),
    })
}

/// The ratio of the short and the long axis of the changed cells within
/// `r` cells of `centre`: 1 for a disc.
fn roundness(side: usize, changed: &[Option<f64>], centre: (f64, f64), r: f64) -> f64 {
    let (mut n, mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0, 0.0);
    for (index, _) in changed
        .iter()
        .enumerate()
        .filter(|(_, hit)| hit.is_some_and(|size| size > 0.0))
    {
        let (x, y) = (
            (index % side) as f64 - centre.0,
            (index / side) as f64 - centre.1,
        );
        if libm::hypot(x, y) <= r {
            n += 1.0;
            xx += x * x;
            yy += y * y;
            xy += x * y;
        }
    }
    if n == 0.0 {
        return 0.0;
    }
    let half = (xx + yy) / 2.0;
    let spread = libm::sqrt((xx - yy) * (xx - yy) / 4.0 + xy * xy);
    if half + spread <= 0.0 {
        0.0
    } else {
        libm::sqrt(((half - spread) / (half + spread)).max(0.0))
    }
}

/// The centre of the disc of the projectile diameter that covers the most
/// changed cells near `centre`. A hole that is partly in an old hole
/// changes a crescent. Its outer arc is more than a half circle, so only
/// one disc covers the crescent, and its centre is the centre of the hole.
fn covering_disc(
    side: usize,
    changed: &[Option<f64>],
    centre: (f64, f64),
    radius: f64,
) -> (f64, f64) {
    /// Steps of the centre in one cell.
    const STEPS: i32 = 4;
    let near: Vec<(f64, f64, f64)> = changed
        .iter()
        .enumerate()
        .filter_map(|(index, hit)| hit.map(|size| (index, size)))
        .map(|(index, size)| {
            (
                (index % side) as f64 - centre.0,
                (index / side) as f64 - centre.1,
                size,
            )
        })
        .filter(|(x, y, size)| *size > 0.0 && libm::hypot(*x, *y) <= radius * 2.0)
        .collect();
    // The blur makes the changed area larger than the hole. The edge of the
    // hole is at half of the contrast.
    let mut sizes: Vec<f64> = near.iter().map(|(_, _, size)| *size).collect();
    sizes.sort_unstable_by(f64::total_cmp);
    let half = sizes
        .get(sizes.len() * 3 / 4)
        .map_or(0.0, |size| size / 2.0);
    let cells: Vec<(f64, f64)> = near
        .iter()
        .filter(|(_, _, size)| *size >= half)
        .map(|(x, y, _)| (*x, *y))
        .collect();
    let reach = (radius * f64::from(STEPS)) as i32;
    let (mut best, mut n, mut sum_x, mut sum_y) = (0_usize, 0.0, 0.0, 0.0);
    for j in -reach..=reach {
        for i in -reach..=reach {
            let (x, y) = (
                f64::from(i) / f64::from(STEPS),
                f64::from(j) / f64::from(STEPS),
            );
            let covered = cells
                .iter()
                .filter(|(cx, cy)| libm::hypot(cx - x, cy - y) <= radius)
                .count();
            if covered > best {
                (best, n, sum_x, sum_y) = (covered, 0.0, 0.0, 0.0);
            }
            if covered == best {
                n += 1.0;
                sum_x += x;
                sum_y += y;
            }
        }
    }
    (centre.0 + sum_x / n, centre.1 + sum_y / n)
}
