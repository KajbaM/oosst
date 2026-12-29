//! The noise filter in front of the detectors (FR-DET-016, docs/08 §4.4).
//!
//! A camera in dim light uses a high gain, and the noise breaks the edge of
//! the disc. The filter is a binomial kernel in both directions. It is
//! symmetric, so it does not move the centre of the disc. It uses one frame
//! only, so it adds no delay to the trace.

use super::types::{LumaFrame, Roi};
use crate::settings::NoiseFilter;

/// The kernels. The sum of each is 256, so a sum of 8-bit pixels fits in `u16`.
const LIGHT: [u16; 5] = [16, 64, 96, 64, 16];
const STRONG: [u16; 9] = [1, 8, 28, 56, 70, 56, 28, 8, 1];
/// `auto` uses the light filter when the noise level ([`noise_level`]) is
/// at least this number of grey levels, and the strong filter at
/// [`AUTO_STRONG`].
const AUTO_LIGHT: u32 = 8;
const AUTO_STRONG: u32 = 16;
/// In dim light the contrast of the disc is small, so less noise breaks its
/// edge. `auto` also uses the light filter when the noise level is at least the
/// median grey level divided by this number.
const DIM_LIGHT: u32 = 8;
/// The distance between the two pixels of a difference. The noise of near
/// pixels is similar, because the camera and its JPEG encoder smooth the
/// image.
const LAG: usize = 4;
/// The noise level uses each 4th row.
const ROW_STEP: usize = 4;
/// D2 interpolates between pixels, so it can read one pixel outside the
/// search area.
const MARGIN: u32 = 1;

/// Reusable buffers; one instance for each pipeline.
#[derive(Clone, Debug, Default)]
pub struct Denoise {
    /// Has the size of the frame. Only the last filtered area is valid.
    plane: Vec<u8>,
    /// The area after the filter along the rows.
    rows: Vec<u8>,
    line: Vec<u8>,
    sums: Vec<u16>,
}

impl Denoise {
    /// The frame with a filtered `roi`, or `None` when `filter` leaves the
    /// frame as it is. Read the result only in `roi`.
    pub fn apply<'a>(
        &'a mut self,
        frame: &LumaFrame<'_>,
        roi: &Roi,
        filter: NoiseFilter,
    ) -> Option<LumaFrame<'a>> {
        let area = Roi {
            x0: roi.x0.saturating_sub(MARGIN),
            y0: roi.y0.saturating_sub(MARGIN),
            x1: roi.x1.saturating_add(MARGIN).min(frame.width),
            y1: roi.y1.saturating_add(MARGIN).min(frame.height),
        };
        if roi.is_empty() || area.is_empty() {
            return None;
        }
        let strong = match filter {
            NoiseFilter::Off => return None,
            NoiseFilter::Light => false,
            NoiseFilter::Strong => true,
            NoiseFilter::Auto => {
                let noise = noise_level(frame, &area);
                let light = median_level(frame, &area);
                if noise >= AUTO_STRONG {
                    true
                } else if noise >= AUTO_LIGHT.min(light.div_ceil(DIM_LIGHT)) {
                    false
                } else {
                    return None;
                }
            }
        };
        let size = frame.width as usize * frame.height as usize;
        if self.plane.len() != size {
            self.plane.clear();
            self.plane.resize(size, 0);
        }
        if strong {
            self.convolve(frame, &area, &STRONG);
        } else {
            self.convolve(frame, &area, &LIGHT);
        }
        LumaFrame::packed(frame.width, frame.height, &self.plane)
    }

    /// Writes `area` of `frame` through `kernel` into the plane. A pixel
    /// outside the frame has the value of the nearest pixel in it.
    ///
    /// Each pass adds whole rows, one for each weight, so the compiler can
    /// use vector instructions. This runs for each frame (NFR-PERF-002).
    fn convolve<const N: usize>(&mut self, frame: &LumaFrame<'_>, area: &Roi, kernel: &[u16; N]) {
        let (w, h) = (area.width() as usize, area.height() as usize);
        let (x0, y0) = (area.x0 as usize, area.y0 as usize);
        let (width, height) = (frame.width as usize, frame.height as usize);
        let reach = N / 2;
        self.rows.clear();
        self.rows.resize(w * (h + 2 * reach), 0);
        self.line.resize(w + 2 * reach, 0);
        self.sums.resize(w, 0);
        for (y, out) in self.rows.chunks_exact_mut(w).enumerate() {
            let y = (y0 + y).saturating_sub(reach).min(height - 1);
            let row = &frame.data[y * frame.stride as usize..][..width];
            // The row with `reach` more pixels at each side.
            let left = reach.saturating_sub(x0);
            let from = x0 - (reach - left);
            let to = (x0 + w + reach).min(width);
            self.line[..left].fill(row[0]);
            self.line[left..left + to - from].copy_from_slice(&row[from..to]);
            self.line[left + to - from..].fill(row[width - 1]);
            weigh(&mut self.sums, kernel, |i| &self.line[i..i + w]);
            narrow(&self.sums, out);
        }
        for y in 0..h {
            weigh(&mut self.sums, kernel, |i| &self.rows[(y + i) * w..][..w]);
            let start = (y0 + y) * width + x0;
            narrow(&self.sums, &mut self.plane[start..start + w]);
        }
    }
}

/// The sum of the rows `row(0)`, `row(1)`, … with the weights of `kernel`.
/// The weights have the sum 256, so 255 · 256 + 128 fits in `u16` and
/// nothing wraps.
fn weigh<'a, const N: usize>(sums: &mut [u16], kernel: &[u16; N], row: impl Fn(usize) -> &'a [u8]) {
    sums.fill(128);
    for (i, &weight) in kernel.iter().enumerate() {
        for (sum, &value) in sums.iter_mut().zip(row(i)) {
            *sum = sum.wrapping_add(weight.wrapping_mul(u16::from(value)));
        }
    }
}

/// Divides by the sum of the weights. [`weigh`] added the half of it, so
/// the result is rounded.
fn narrow(sums: &[u16], out: &mut [u8]) {
    for (out, &sum) in out.iter_mut().zip(sums) {
        *out = (sum >> 8) as u8;
    }
}

/// The median difference of two pixels [`LAG`] apart, in grey levels. For
/// Gaussian noise it is 0.95 σ. The edge of the disc has no effect on it,
/// because few of the pairs are at the edge.
pub fn noise_level(frame: &LumaFrame<'_>, area: &Roi) -> u32 {
    let (histogram, pairs) = differences(frame, area);
    median(&histogram, pairs)
}

/// [`noise_level`] with fractions of a grey level (FR-DET-020). In dim light
/// the noise is 2 or 3 levels. A comparison with the whole number then
/// changes its result from frame to frame. The pairs of one difference `d`
/// count as evenly spread from `d` - 0.5 to `d` + 0.5.
pub fn fine_noise_level(frame: &LumaFrame<'_>, area: &Roi) -> f64 {
    let (histogram, pairs) = differences(frame, area);
    let level = median(&histogram, pairs) as usize;
    let below: u32 = histogram[..level].iter().sum();
    let half = f64::from(pairs) / 2.0;
    let part = (half - f64::from(below)) / f64::from(histogram[level].max(1));
    f64::max(level as f64 - 0.5 + part, 0.0)
}

/// The differences of the pixels [`LAG`] apart as a histogram, and the
/// number of pairs.
fn differences(frame: &LumaFrame<'_>, area: &Roi) -> ([u32; 256], u32) {
    let mut histogram = [0u32; 256];
    let mut pairs = 0u32;
    for y in (area.y0..area.y1).step_by(ROW_STEP) {
        let start = y as usize * frame.stride as usize;
        let line = &frame.data[start + area.x0 as usize..start + area.x1 as usize];
        for (&a, &b) in line.iter().zip(line.iter().skip(LAG)) {
            histogram[usize::from(a.abs_diff(b))] += 1;
            pairs += 1;
        }
    }
    (histogram, pairs)
}

/// The median grey level of each [`ROW_STEP`]th row.
fn median_level(frame: &LumaFrame<'_>, area: &Roi) -> u32 {
    let mut histogram = [0u32; 256];
    for y in (area.y0..area.y1).step_by(ROW_STEP) {
        let start = y as usize * frame.stride as usize;
        for &p in &frame.data[start + area.x0 as usize..start + area.x1 as usize] {
            histogram[usize::from(p)] += 1;
        }
    }
    median(&histogram, histogram.iter().sum())
}

/// The median of `count` values with this histogram.
fn median(histogram: &[u32; 256], count: u32) -> u32 {
    let mut below = 0;
    for (level, &part) in (0..).zip(histogram) {
        below += part;
        if 2 * below > count {
            return level;
        }
    }
    0
}

#[cfg(test)]
#[path = "denoise_tests.rs"]
mod tests;
