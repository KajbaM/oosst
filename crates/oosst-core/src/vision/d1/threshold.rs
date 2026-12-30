//! D1 threshold selection (FR-DET-001, docs/08 §4.1 step 1–2): fixed,
//! Otsu with hysteresis and EMA, and adaptive local-mean thresholds.

use crate::vision::binary::BitMask;
use crate::vision::types::{LumaFrame, Roi, ThresholdState};

/// Otsu updates only when it moves by more than this (docs/08 §4.1).
const OTSU_HYSTERESIS: i32 = 3;
/// EMA factor applied to accepted Otsu updates (docs/08 §4.1).
const OTSU_EMA_ALPHA: f64 = 0.2;

/// Grey-level histogram of the ROI pixels.
pub fn roi_histogram(frame: &LumaFrame<'_>, roi: &Roi) -> [u32; 256] {
    // Four part histograms: neighbour pixels often have the same level, and
    // an increment that waits for the last one of the same counter is slow.
    let mut parts = [[0u32; 256]; 4];
    for y in roi.y0..roi.y1 {
        let start = y as usize * frame.stride as usize;
        let row = &frame.data[start + roi.x0 as usize..start + roi.x1 as usize];
        let (groups, rest) = row.as_chunks::<4>();
        for group in groups {
            for (part, &p) in parts.iter_mut().zip(group) {
                part[p as usize] += 1;
            }
        }
        for &p in rest {
            parts[0][p as usize] += 1;
        }
    }
    let [mut hist, others @ ..] = parts;
    for part in &others {
        for (total, count) in hist.iter_mut().zip(part) {
            *total += count;
        }
    }
    hist
}

/// Otsu's threshold for the mask `I < T` (FR-DET-001): the T in 1..=255
/// maximising the between-class variance of {I < T} and {I ≥ T}. A
/// plateau of equal maxima (an empty gap between the modes) resolves to
/// its midpoint. `None` when every pixel falls in one class.
pub fn otsu_threshold(hist: &[u32; 256]) -> Option<u8> {
    let total: f64 = hist.iter().map(|&c| f64::from(c)).sum();
    let sum_all: f64 = hist
        .iter()
        .enumerate()
        .map(|(level, &c)| level as f64 * f64::from(c))
        .sum();
    let (mut w0, mut sum0) = (0.0, 0.0);
    let mut best: Option<(f64, usize, usize)> = None;
    for t in 1..256 {
        w0 += f64::from(hist[t - 1]);
        sum0 += (t - 1) as f64 * f64::from(hist[t - 1]);
        let w1 = total - w0;
        if w0 == 0.0 || w1 == 0.0 {
            continue;
        }
        // N²·σ_B² = (N·sum0 − w0·sum_all)² / (w0·w1); exact for plateaus.
        let d = total * sum0 - w0 * sum_all;
        let between = d * d / (w0 * w1);
        best = match best {
            Some((value, first, _)) if between == value => Some((value, first, t)),
            Some((value, ..)) if between < value => best,
            _ => Some((between, t, t)),
        };
    }
    best.map(|(_, first, last)| ((first + last) / 2) as u8)
}

/// Applies the Otsu hysteresis and EMA (docs/08 §4.1): the held level
/// changes only when the new Otsu value differs by more than 3, and then
/// moves 20 % of the way. Implements FR-DET-001.
pub fn otsu_hysteresis(previous: ThresholdState, otsu: u8) -> ThresholdState {
    let level = match previous.level {
        None => otsu,
        Some(held) => {
            let diff = i32::from(otsu) - i32::from(held);
            if diff.abs() > OTSU_HYSTERESIS {
                let moved = f64::from(held) + OTSU_EMA_ALPHA * f64::from(diff);
                // Always move at least one level toward the target.
                let step = (libm::round(moved) as i32 - i32::from(held)).clamp(-255, 255);
                let step = if step == 0 { diff.signum() } else { step };
                (i32::from(held) + step).clamp(0, 255) as u8
            } else {
                held
            }
        }
    };
    ThresholdState { level: Some(level) }
}

/// Writes the mask `I < level` for the ROI into `mask` (ROI-sized).
pub fn global_mask(frame: &LumaFrame<'_>, roi: &Roi, level: u8, mask: &mut BitMask) {
    let (w, h) = (roi.width() as usize, roi.height() as usize);
    mask.reset(w, h);
    for y in 0..h {
        let start = (roi.y0 as usize + y) * frame.stride as usize + roi.x0 as usize;
        let pixels = &frame.data[start..start + w];
        for (word, chunk) in mask.row_mut(y).iter_mut().zip(pixels.chunks(64)) {
            // One byte for each pixel first: the compiler makes vector code
            // for this loop. A short last chunk leaves zeros.
            let mut dark = [0u8; 64];
            for (dark, &p) in dark.iter_mut().zip(chunk) {
                *dark = u8::from(p < level);
            }
            *word = pack_bits(&dark);
        }
    }
}

/// Packs 64 bytes of value 0 or 1 into the bits of a word, byte 0 to bit 0.
fn pack_bits(bytes: &[u8; 64]) -> u64 {
    /// Moves the lowest bit of byte `i` to bit `56 + i`.
    const GATHER: u64 = 0x0102_0408_1020_4080;
    let mut word = 0;
    for (k, eight) in bytes.as_chunks::<8>().0.iter().enumerate() {
        word |= (u64::from_le_bytes(*eight).wrapping_mul(GATHER) >> 56) << (8 * k);
    }
    word
}

/// Adaptive mask (docs/08 §4.1): pixel p is dark when
/// `I(p) < mean(box of side 2·half + 1 around p) − c`. The box is clipped
/// to the ROI. `integral` is reusable scratch.
pub fn adaptive_mask(
    frame: &LumaFrame<'_>,
    roi: &Roi,
    half: usize,
    c: u32,
    integral: &mut Vec<u32>,
    mask: &mut BitMask,
) {
    let (w, h) = (roi.width() as usize, roi.height() as usize);
    let stride = w + 1;
    integral.clear();
    integral.resize(stride * (h + 1), 0);
    let pixels_of = |y: usize| {
        let start = (roi.y0 as usize + y) * frame.stride as usize + roi.x0 as usize;
        &frame.data[start..start + w]
    };
    for y in 0..h {
        let (above, below) = integral[y * stride..].split_at_mut(stride);
        let mut row_sum = 0u32;
        for ((below, above), &p) in below[1..].iter_mut().zip(&above[1..]).zip(pixels_of(y)) {
            row_sum += u32::from(p);
            *below = above.wrapping_add(row_sum);
        }
    }
    mask.reset(w, h);
    // One byte for each pixel first, as in `global_mask`.
    let mut dark = vec![0u8; w.next_multiple_of(64)];
    let side = 2 * half + 1;
    for y in 0..h {
        let (ya, yb) = (y.saturating_sub(half), (y + half + 1).min(h));
        let (top, bottom) = (
            &integral[ya * stride..][..stride],
            &integral[yb * stride..][..stride],
        );
        let pixels = pixels_of(y);
        // I < sum/n − c  ⇔  (I + c)·n < sum (exact integer test).
        let at = |x: usize| {
            let (xa, xb) = (x.saturating_sub(half), (x + half + 1).min(w));
            let sum = box_sum(top[xa], top[xb], bottom[xa], bottom[xb]);
            let n = ((yb - ya) * (xb - xa)) as u64;
            u8::from((u64::from(pixels[x]) + u64::from(c)) * n < u64::from(sum))
        };
        // The box is inside the ROI for the pixels `from..to`. The number of
        // pixels in it is then constant, and the compiler makes vector code.
        // The test uses 32 bits, so a very large box takes the other way.
        let n = (yb - ya) * side;
        let fits = n as u64 * (255 + u64::from(c)) <= u64::from(u32::MAX);
        let (from, to) = if fits && w >= side {
            (half, w - half)
        } else {
            (w, w)
        };
        for x in (0..from).chain(to..w) {
            dark[x] = at(x);
        }
        if from < to {
            let count = to - from;
            let (left, right) = (&top[..count], &top[side..][..count]);
            let (low_left, low_right) = (&bottom[..count], &bottom[side..][..count]);
            let (inside, n) = (&pixels[from..to], n as u32);
            for (i, dark) in dark[from..to].iter_mut().enumerate() {
                let sum = box_sum(left[i], right[i], low_left[i], low_right[i]);
                *dark = u8::from((u32::from(inside[i]) + c) * n < sum);
            }
        }
        for (word, bytes) in mask.row_mut(y).iter_mut().zip(dark.as_chunks().0) {
            *word = pack_bits(bytes);
        }
    }
}

/// The sum of the grey levels in a box from the integral image at its four
/// corners. The integral image of a very large ROI can wrap; the difference
/// is still correct.
#[inline]
fn box_sum(top_left: u32, top_right: u32, low_left: u32, low_right: u32) -> u32 {
    low_right
        .wrapping_sub(top_right)
        .wrapping_sub(low_left)
        .wrapping_add(top_left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_det_001_otsu_splits_a_known_bimodal_histogram() {
        let mut hist = [0u32; 256];
        hist[30] = 500;
        hist[200] = 300;
        // Any T in 31..=200 separates the spikes; the plateau midpoint wins.
        assert_eq!(otsu_threshold(&hist), Some(115));
        // Two Gaussian-like modes: T falls between them.
        let mut hist = [0u32; 256];
        for (level, bin) in hist.iter_mut().enumerate() {
            let g = |m: f64, s: f64, n: f64| {
                n * libm::exp(-((level as f64 - m) * (level as f64 - m)) / (2.0 * s * s))
            };
            *bin = (g(40.0, 8.0, 1000.0) + g(180.0, 10.0, 3000.0)) as u32;
        }
        let t = otsu_threshold(&hist).unwrap();
        assert!((90..=130).contains(&t), "{t}");
        let mut flat = [0u32; 256];
        flat[77] = 10;
        assert_eq!(otsu_threshold(&flat), None);
    }

    /// The histogram and the mask agree with the definition for each pixel,
    /// for ROI widths around the group sizes 4, 8 and 64.
    #[test]
    fn fr_det_001_histogram_and_mask_equal_the_definition_per_pixel() {
        let (w, h, stride) = (200u32, 5u32, 211u32);
        let data: Vec<u8> = (0..stride * h)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
            .collect();
        let frame = LumaFrame {
            width: w,
            height: h,
            stride,
            data: &data,
        };
        let mut mask = BitMask::default();
        for (x0, x1) in [
            (0, 200),
            (3, 4),
            (7, 71),
            (1, 66),
            (5, 132),
            (9, 140),
            (190, 200),
        ] {
            let roi = Roi {
                x0,
                y0: 1,
                x1,
                y1: 5,
            };
            let mut hist = [0u32; 256];
            for y in roi.y0..roi.y1 {
                for x in x0..x1 {
                    hist[frame.at(x, y) as usize] += 1;
                }
            }
            assert_eq!(roi_histogram(&frame, &roi), hist, "{x0}..{x1}");
            for level in [0, 1, 128, 255] {
                global_mask(&frame, &roi, level, &mut mask);
                let mut dark = 0;
                for y in roi.y0..roi.y1 {
                    for x in x0..x1 {
                        let expected = frame.at(x, y) < level;
                        dark += u64::from(expected);
                        let got = mask.get((x - x0) as usize, (y - roi.y0) as usize);
                        assert_eq!(got, expected, "level {level}, pixel {x}, {y}");
                    }
                }
                // No bit is set beyond the ROI width.
                assert_eq!(mask.count_ones(), dark, "{x0}..{x1}, level {level}");
            }
        }
    }

    #[test]
    fn fr_det_001_otsu_hysteresis_and_ema() {
        let start = otsu_hysteresis(ThresholdState::default(), 100);
        assert_eq!(start.level, Some(100));
        assert_eq!(otsu_hysteresis(start, 103).level, Some(100));
        assert_eq!(otsu_hysteresis(start, 97).level, Some(100));
        assert_eq!(otsu_hysteresis(start, 110).level, Some(102));
        assert_eq!(otsu_hysteresis(start, 96).level, Some(99));
        // Repeated updates converge to within the hysteresis band.
        let mut state = start;
        for _ in 0..40 {
            state = otsu_hysteresis(state, 150);
        }
        assert!((147..=150).contains(&state.level.unwrap()));
    }

    /// The mask agrees with the definition for each pixel, for boxes that are
    /// smaller and larger than the ROI and for widths around the group size 64.
    #[test]
    fn fr_det_001_adaptive_mask_equals_the_definition_per_pixel() {
        let (w, h, stride) = (150u32, 23u32, 157u32);
        let data: Vec<u8> = (0..stride * h)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)
            .collect();
        let frame = LumaFrame {
            width: w,
            height: h,
            stride,
            data: &data,
        };
        let (mut integral, mut mask) = (Vec::new(), BitMask::default());
        for (x0, x1) in [(0, 150), (2, 66), (3, 68), (5, 6), (11, 140)] {
            let roi = Roi {
                x0,
                y0: 1,
                x1,
                y1: 22,
            };
            for (half, c) in [(1, 0), (4, 7), (10, 20), (31, 7), (80, 0)] {
                adaptive_mask(&frame, &roi, half, c, &mut integral, &mut mask);
                let mut dark = 0;
                for y in roi.y0..roi.y1 {
                    for x in x0..x1 {
                        let near = |v: u32, from: u32, to: u32| {
                            v.saturating_sub(half as u32).max(from)..(v + half as u32 + 1).min(to)
                        };
                        let (mut sum, mut n) = (0i64, 0i64);
                        for by in near(y, roi.y0, roi.y1) {
                            for bx in near(x, x0, x1) {
                                sum += i64::from(frame.at(bx, by));
                                n += 1;
                            }
                        }
                        let expected = i64::from(frame.at(x, y)) * n < sum - i64::from(c) * n;
                        dark += u64::from(expected);
                        let got = mask.get((x - x0) as usize, (y - roi.y0) as usize);
                        assert_eq!(got, expected, "{x0}..{x1}, half {half}, pixel {x}, {y}");
                    }
                }
                // No bit is set beyond the ROI width.
                assert_eq!(mask.count_ones(), dark, "{x0}..{x1}, half {half}");
            }
        }
    }

    #[test]
    fn fr_det_001_adaptive_mask_follows_the_local_mean() {
        // A left-to-right ramp with a dark square: a global threshold
        // cannot separate it from the dark end, the local mean can.
        let (w, h) = (40u32, 20u32);
        let mut data = vec![0u8; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let ramp = 60 + 2 * x;
                let dark = (24..30).contains(&x) && (7..13).contains(&y);
                data[(y * w + x) as usize] = if dark { (ramp - 50) as u8 } else { ramp as u8 };
            }
        }
        let frame = LumaFrame::packed(w, h, &data).unwrap();
        let (mut integral, mut mask) = (Vec::new(), BitMask::default());
        adaptive_mask(&frame, &frame.full_roi(), 5, 7, &mut integral, &mut mask);
        assert_eq!(mask.count_ones(), 36);
        assert!(mask.get(26, 10) && !mask.get(0, 0));
        // A global level that catches the square also catches the dark end.
        global_mask(&frame, &frame.full_roi(), 100, &mut mask);
        assert!(mask.get(26, 10) && mask.get(0, 0));
    }
}
