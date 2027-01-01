//! The pixel coverage of the black disk with its white ring lines, for the
//! frames of the simulated camera (FR-SIM-001, docs/19 §4.3).
//!
//! The coverage is bit-equal to the coverage of the vision test renderer
//! (`vision::synth`): the same sample points, the same squared distances and
//! the same comparisons. Only the work is smaller:
//! - a ring line is an interval of the squared distance, so a sample needs
//!   no square root;
//! - a table of the distance gives the lines near a pixel, so a sample does
//!   not compare with the other lines;
//! - the squared distances of the sample columns and rows are shared by the
//!   pixels of the patch.

use crate::vision::synth::{RingLine, EDGE_MARGIN_PX, SUPERSAMPLE};

const SAMPLES: usize = SUPERSAMPLE as usize;

/// One white ring line, as the closed interval of the squared distance from
/// the disk centre that it covers.
#[derive(Clone, Copy, Debug)]
struct Line {
    radius_px: f64,
    half_width_px: f64,
    low: f64,
    high: f64,
}

/// The disk of one scenario. It does not depend on the disk position.
#[derive(Clone, Debug)]
pub(super) struct Disk {
    radius_px: f64,
    lines: Vec<Line>,
    /// For each whole pixel of distance: the first line that can be near
    /// this distance, and the line after the last one.
    near: Vec<(usize, usize)>,
}

/// The smallest squared distance that `reached` accepts. `reached` is false
/// below a limit and true from the limit on.
fn smallest(reached: impl Fn(f64) -> bool) -> f64 {
    // The order of the bits of positive floats is the order of the floats.
    let (mut low, mut high) = (0, f64::INFINITY.to_bits());
    while low < high {
        let middle = low + (high - low) / 2;
        if reached(f64::from_bits(middle)) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    f64::from_bits(low)
}

/// The squared distances from `centre` to the samples of the pixels
/// `first..first + out.len()` on one axis.
fn sample_squares(first: i64, centre: f64, out: &mut Vec<[f64; SAMPLES]>, count: usize) {
    let step = 1.0 / f64::from(SUPERSAMPLE);
    out.clear();
    out.extend((first..).take(count).map(|pixel| {
        let mut squares = [0.0; SAMPLES];
        for (sample, square) in squares.iter_mut().enumerate() {
            let at = pixel as f64 - 0.5 + (sample as f64 + 0.5) * step;
            let offset = at - centre;
            *square = offset * offset;
        }
        squares
    }));
}

/// The sample buffers that [`Disk::coverage`] reuses (NFR-REL-002).
#[derive(Clone, Debug, Default)]
pub(super) struct DiskScratch {
    columns: Vec<[f64; SAMPLES]>,
    rows: Vec<[f64; SAMPLES]>,
    /// The fractions of one pixel row.
    dark: Vec<f64>,
}

impl Disk {
    pub(super) fn new(radius_px: f64, ring_lines: &[RingLine]) -> Self {
        let mut lines: Vec<Line> = ring_lines
            .iter()
            .map(|line| {
                let half_width_px = line.width_px * 0.5;
                let from_line = |square: f64| libm::sqrt(square) - line.radius_px;
                Line {
                    radius_px: line.radius_px,
                    half_width_px,
                    low: smallest(|square| from_line(square) >= -half_width_px),
                    // The samples below the first one that is too far.
                    high: smallest(|square| from_line(square) > half_width_px),
                }
            })
            .collect();
        lines.sort_by(|a, b| a.radius_px.total_cmp(&b.radius_px));
        // One pixel more than the margin, so the table has no rounding case.
        let can_be_near = |line: &Line, pixel: f64| {
            let reach = line.half_width_px + EDGE_MARGIN_PX + 1.0;
            line.radius_px + reach >= pixel && line.radius_px - reach <= pixel + 1.0
        };
        let pixels = libm::ceil(radius_px + EDGE_MARGIN_PX) as usize + 2;
        let near = (0..pixels)
            .map(|pixel| {
                let pixel = pixel as f64;
                let first = lines.iter().position(|line| can_be_near(line, pixel));
                let last = lines.iter().rposition(|line| can_be_near(line, pixel));
                first.zip(last).map_or((0, 0), |(a, b)| (a, b + 1))
            })
            .collect();
        Self {
            radius_px,
            lines,
            near,
        }
    }

    /// Adds the covered fraction of each pixel to `out`: the pixels from
    /// (`x0`, `y0`), `width` pixels in a row, for the disk centre (u, v).
    /// `change` can change one row of fractions before the addition: it gets
    /// the row number and the row.
    pub(super) fn add_coverage(
        &self,
        (x0, y0): (i64, i64),
        width: usize,
        (u, v): (f64, f64),
        scratch: &mut DiskScratch,
        out: &mut [f64],
        mut change: impl FnMut(i64, &mut [f64]),
    ) {
        sample_squares(x0, u, &mut scratch.columns, width);
        sample_squares(y0, v, &mut scratch.rows, out.len() / width.max(1));
        let row = &mut scratch.dark;
        row.clear();
        row.resize(width, 0.0);
        for ((y, rows), out) in (y0..)
            .zip(&scratch.rows)
            .zip(out.chunks_exact_mut(width.max(1)))
        {
            let dy = y as f64 - v;
            for ((x, columns), dark) in (x0..).zip(&scratch.columns).zip(&mut *row) {
                let dx = x as f64 - u;
                *dark = self.pixel(dx * dx + dy * dy, columns, rows);
            }
            change(y, row);
            for (sum, dark) in out.iter_mut().zip(&*row) {
                *sum += dark;
            }
        }
    }

    /// The covered fraction of one pixel. `square` is the squared distance
    /// of its centre from the disk centre.
    fn pixel(&self, square: f64, columns: &[f64; SAMPLES], rows: &[f64; SAMPLES]) -> f64 {
        let distance = libm::sqrt(square);
        if distance - self.radius_px > EDGE_MARGIN_PX {
            return 0.0;
        }
        let (first, last) = self.near.get(distance as usize).copied().unwrap_or((0, 0));
        let is_near =
            |line: &&Line| (distance - line.radius_px).abs() <= line.half_width_px + EDGE_MARGIN_PX;
        let mut near = self.lines[first..last].iter().filter(is_near);
        let limit = self.radius_px * self.radius_px;
        let hits = match (near.next(), near.next()) {
            (None, _) => {
                if (distance - self.radius_px).abs() > EDGE_MARGIN_PX {
                    return if square <= limit { 1.0 } else { 0.0 };
                }
                count(columns, rows, |square| square <= limit)
            }
            (Some(line), None) => count(columns, rows, |square| {
                (square <= limit) & !((square >= line.low) & (square < line.high))
            }),
            _ => count(columns, rows, |square| {
                square <= limit
                    && !self.lines[first..last]
                        .iter()
                        .any(|line| square >= line.low && square < line.high)
            }),
        };
        f64::from(hits) / f64::from(SUPERSAMPLE * SUPERSAMPLE)
    }
}

/// The number of samples of a pixel whose squared distance is dark.
#[inline(always)]
fn count(columns: &[f64; SAMPLES], rows: &[f64; SAMPLES], is_dark: impl Fn(f64) -> bool) -> u32 {
    let mut hits = 0_u32;
    for dy2 in rows {
        for dx2 in columns {
            // At most 256 hits. An overflow check would prevent vector
            // instructions in the dev profile.
            hits = hits.wrapping_add(u32::from(is_dark(dx2 + dy2)));
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vision::synth::{rng, uniform, SynthParams};

    /// The disk of the simulated camera and the vision test renderer give
    /// the same bits for each pixel, so the simulated frames do not change
    /// (`testdata/golden`).
    #[test]
    fn fr_sim_001_the_disk_coverage_is_bit_equal_to_the_test_renderer() {
        let mut rng = rng(11);
        let (width, height) = (72_usize, 64_usize);
        let mut scratch = DiskScratch::default();
        for case in 0..60 {
            let r = uniform(&mut rng, 0.3, 30.0);
            let count = case % 5;
            let ring_lines: Vec<RingLine> = (0..count)
                .map(|_| RingLine {
                    radius_px: uniform(&mut rng, 0.0, r),
                    // Also lines of no width and lines that overlap.
                    width_px: uniform(&mut rng, -1.0, 6.0).max(0.0),
                })
                .collect();
            let params = SynthParams {
                u: uniform(&mut rng, -10.0, 80.0),
                v: uniform(&mut rng, -10.0, 70.0),
                r,
                ring_lines: ring_lines.clone(),
                ..SynthParams::default()
            };
            let mut found = vec![0.0; width * height];
            Disk::new(r, &ring_lines).add_coverage(
                (0, 0),
                width,
                (params.u, params.v),
                &mut scratch,
                &mut found,
                |_, _| {},
            );
            for (index, found) in found.iter().enumerate() {
                let (x, y) = ((index % width) as u32, (index / width) as u32);
                let expected = params.coverage(x, y);
                assert!(
                    found.to_bits() == expected.to_bits(),
                    "case {case}, pixel ({x}, {y}): {found}, expected {expected}"
                );
            }
        }
    }
}
