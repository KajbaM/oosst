//! Binary-mask primitives for the blob detectors (FR-DET-001,
//! docs/08 §4.1 steps 3–5): bit-packed masks, disk morphology, run-based
//! 8-connected labelling, run-based hole filling and outer-contour
//! perimeter.
//!
//! Rows are packed 64 pixels per `u64` (bit `x % 64` of word `x / 64`),
//! so morphology processes 64 pixels per operation. Everything is
//! iterative (no recursion), allocation-free given reused buffers, and
//! deterministic (A15).

/// A packed binary mask. Bits beyond `width` in each row are always 0.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BitMask {
    width: usize,
    height: usize,
    words: usize,
    bits: Vec<u64>,
}

impl BitMask {
    /// Resizes to `width × height` and clears every pixel.
    pub fn reset(&mut self, width: usize, height: usize) {
        self.width = width;
        self.height = height;
        self.words = width.div_ceil(64);
        self.bits.clear();
        self.bits.resize(self.words * height, 0);
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> bool {
        (self.bits[y * self.words + x / 64] >> (x % 64)) & 1 != 0
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize) {
        self.bits[y * self.words + x / 64] |= 1 << (x % 64);
    }

    /// Sets pixels [x0, x1) of row `y` (clipped to the width).
    pub fn set_span(&mut self, y: usize, x0: usize, x1: usize) {
        let x1 = x1.min(self.width);
        let row = &mut self.bits[y * self.words..(y + 1) * self.words];
        let mut x = x0;
        while x < x1 {
            let (j, b) = (x / 64, x % 64);
            let n = (x1 - x).min(64 - b);
            row[j] |= if n == 64 { !0 } else { ((1u64 << n) - 1) << b };
            x += n;
        }
    }

    /// Row `y` as packed words.
    pub fn row(&self, y: usize) -> &[u64] {
        &self.bits[y * self.words..(y + 1) * self.words]
    }

    /// Mutable row `y`; callers keep bits beyond `width` at 0.
    pub fn row_mut(&mut self, y: usize) -> &mut [u64] {
        &mut self.bits[y * self.words..(y + 1) * self.words]
    }

    pub fn count_ones(&self) -> u64 {
        self.bits.iter().map(|w| u64::from(w.count_ones())).sum()
    }

    /// Valid-bit mask of the last word of a row.
    fn tail_mask(&self) -> u64 {
        match self.width % 64 {
            0 => !0,
            r => (1u64 << r) - 1,
        }
    }

    /// Complements every pixel.
    pub fn invert(&mut self) {
        if self.words == 0 {
            return;
        }
        let tail = self.tail_mask();
        for row in self.bits.chunks_exact_mut(self.words) {
            for word in row.iter_mut() {
                *word = !*word;
            }
            if let Some(last) = row.last_mut() {
                *last &= tail;
            }
        }
    }
}

/// Per-row half widths of a digital disk of diameter `k`: offsets
/// (dx, dy) with dx² + dy² ≤ (k/2)². `k = 1` is the identity, `k = 3` the
/// 3×3 square, `k = 5` a 21-pixel disk. Index `dy + radius`.
pub fn disk_half_widths(k: u32, out: &mut Vec<usize>) {
    out.clear();
    let k = k.max(1);
    let radius = (k - 1) / 2;
    let limit = f64::from(k) * f64::from(k) / 4.0;
    for dy in 0..=2 * radius {
        let d = f64::from(dy) - f64::from(radius);
        let rest = limit - d * d;
        out.push(if rest < 0.0 {
            0
        } else {
            libm::floor(libm::sqrt(rest)) as usize
        });
    }
}

/// Reusable buffers for the morphology functions.
#[derive(Clone, Debug, Default)]
pub struct MorphScratch {
    half: Vec<usize>,
    /// Horizontally dilated rows, one plane per half width.
    levels: Vec<u64>,
    tmp: BitMask,
}

/// Binary dilation of `src` into `dst` with a disk of diameter `k`;
/// pixels outside the plane are unset.
pub fn dilate(src: &BitMask, dst: &mut BitMask, k: u32, scratch: &mut MorphScratch) {
    dst.reset(src.width, src.height);
    scratch.levels.clear();
    scratch.levels.extend_from_slice(&src.bits);
    scratch.spread(dst, k);
}

/// Binary erosion with a disk of diameter `k`. Pixels outside the plane
/// count as set, so blobs touching the border are not eroded from it. It is
/// the complement of the dilated complement.
pub fn erode(src: &BitMask, dst: &mut BitMask, k: u32, scratch: &mut MorphScratch) {
    dst.reset(src.width, src.height);
    if src.bits.is_empty() {
        return;
    }
    scratch.levels.clear();
    scratch.levels.extend(src.bits.iter().map(|word| !word));
    let tail = src.tail_mask();
    for row in scratch.levels.chunks_exact_mut(src.words) {
        row[src.words - 1] &= tail;
    }
    scratch.spread(dst, k);
    dst.invert();
}

impl MorphScratch {
    /// Dilates the plane in `levels` with a disk of diameter `k` into the
    /// empty mask `dst` of the same size.
    fn spread(&mut self, dst: &mut BitMask, k: u32) {
        let (words, plane, tail) = (dst.words, dst.bits.len(), dst.tail_mask());
        if plane == 0 {
            return;
        }
        let levels = &mut self.levels;
        disk_half_widths(k, &mut self.half);
        let radius = self.half.len() / 2;
        let max_hw = self.half.iter().copied().max().unwrap_or(0);
        levels.resize(plane * (max_hw + 1), 0);
        // Level s = level s−1 dilated by one pixel horizontally.
        for s in 1..=max_hw {
            let (done, rest) = levels.split_at_mut(s * plane);
            let (prev, next) = (&done[(s - 1) * plane..], &mut rest[..plane]);
            for (row, out) in prev.chunks_exact(words).zip(next.chunks_exact_mut(words)) {
                grow_row(row, out);
                out[words - 1] &= tail;
            }
        }
        // One row of the disk after the other for the whole plane: a long
        // loop is much faster than many short ones. The output row y gets
        // the source row y + i − radius.
        for (i, &hw) in self.half.iter().enumerate() {
            let level = &levels[hw * plane..(hw + 1) * plane];
            let from = (i.saturating_sub(radius) * words).min(plane);
            let to = (radius.saturating_sub(i) * words).min(plane);
            for (o, &v) in dst.bits[to..].iter_mut().zip(&level[from..]) {
                *o |= v;
            }
        }
    }
}

/// A packed row dilated by one pixel to each side. `row` and `out` have the
/// same length ≥ 1; bits beyond the width can be set in the last word.
#[inline]
fn grow_row(row: &[u64], out: &mut [u64]) {
    let n = row.len();
    let grown = |before: u64, word: u64, after: u64| {
        word | (word << 1) | (word >> 1) | (before >> 63) | (after << 63)
    };
    if n == 1 {
        out[0] = grown(0, row[0], 0);
        return;
    }
    out[0] = grown(0, row[0], row[1]);
    for (o, near) in out[1..n - 1].iter_mut().zip(row.windows(3)) {
        *o = grown(near[0], near[1], near[2]);
    }
    out[n - 1] = grown(row[n - 2], row[n - 1], 0);
}

/// Morphological closing (dilate, then erode) in place (docs/08 §4.1
/// step 3).
pub fn close(mask: &mut BitMask, k: u32, scratch: &mut MorphScratch) {
    if k <= 1 {
        return;
    }
    let mut tmp = core::mem::take(&mut scratch.tmp);
    dilate(mask, &mut tmp, k, scratch);
    erode(&tmp, mask, k, scratch);
    scratch.tmp = tmp;
}

/// Morphological opening (erode, then dilate) in place (docs/08 §4.1
/// step 4).
pub fn open(mask: &mut BitMask, k: u32, scratch: &mut MorphScratch) {
    if k <= 1 {
        return;
    }
    let mut tmp = core::mem::take(&mut scratch.tmp);
    erode(mask, &mut tmp, k, scratch);
    dilate(&tmp, mask, k, scratch);
    scratch.tmp = tmp;
}

/// A horizontal run of set pixels [x0, x1) on row `y`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub y: u32,
    pub x0: u32,
    pub x1: u32,
}

/// First x ≥ `from` whose bit equals `want`, or `width` if none.
fn next_bit(row: &[u64], from: usize, width: usize, want: bool) -> usize {
    if from >= width {
        return width;
    }
    let flip = if want { 0 } else { !0 };
    let mut j = from / 64;
    let mut word = (row[j] ^ flip) & (!0u64 << (from % 64));
    loop {
        if word != 0 {
            return (j * 64 + word.trailing_zeros() as usize).min(width);
        }
        j += 1;
        if j >= row.len() {
            return width;
        }
        word = row[j] ^ flip;
    }
}

/// Appends the runs of row `y` to `out`.
pub fn row_runs(mask: &BitMask, y: usize, out: &mut Vec<Run>) {
    let row = mask.row(y);
    let mut x = 0;
    loop {
        let start = next_bit(row, x, mask.width, true);
        if start >= mask.width {
            break;
        }
        let end = next_bit(row, start, mask.width, false);
        out.push(Run {
            y: y as u32,
            x0: start as u32,
            x1: end as u32,
        });
        x = end;
    }
}

/// One 8-connected component: pixel count, inclusive bounding box and
/// its runs (see [`LabelScratch::runs_of`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Component {
    pub area: u32,
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
    first: u32,
    count: u32,
}

/// Reusable buffers for [`label`]; also holds the grouped runs.
#[derive(Clone, Debug, Default)]
pub struct LabelScratch {
    raw: Vec<Run>,
    parent: Vec<u32>,
    component_of: Vec<u32>,
    grouped: Vec<Run>,
    fill: Vec<u32>,
}

impl LabelScratch {
    /// The runs of `component` in raster order.
    pub fn runs_of(&self, component: &Component) -> &[Run] {
        &self.grouped[component.first as usize..(component.first + component.count) as usize]
    }
}

fn find(parent: &mut [u32], mut x: u32) -> u32 {
    while parent[x as usize] != x {
        let grand = parent[parent[x as usize] as usize];
        parent[x as usize] = grand;
        x = grand;
    }
    x
}

/// Joins the sets of `a` and `b`; the smaller index becomes the root so
/// the result is deterministic.
fn union(parent: &mut [u32], a: u32, b: u32) {
    let (ra, rb) = (find(parent, a), find(parent, b));
    if ra != rb {
        let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
        parent[hi as usize] = lo;
    }
}

/// Unions spans of consecutive rows that touch. `span(i)` gives item
/// i's (y, x0, x1) with x1 exclusive; items are in raster order. `reach`
/// is 1 for 8-connectivity (runs) and 0 for 4-connectivity (gaps).
fn union_rows(len: usize, span: impl Fn(usize) -> (u32, i64, i64), reach: i64, parent: &mut [u32]) {
    let mut prev = 0..0;
    let mut start = 0;
    while start < len {
        let y = span(start).0;
        let mut end = start;
        while end < len && span(end).0 == y {
            end += 1;
        }
        if prev.end > prev.start && span(prev.start).0 + 1 == y {
            let mut i = prev.start;
            for b in start..end {
                let (_, bx0, bx1) = span(b);
                while i < prev.end && span(i).2 + reach <= bx0 {
                    i += 1;
                }
                let mut j = i;
                while j < prev.end && span(j).1 < bx1 + reach {
                    union(parent, j as u32, b as u32);
                    j += 1;
                }
            }
        }
        prev = start..end;
        start = end;
    }
}

/// 8-connected component labelling over runs (docs/08 §4.1 step 5).
/// Components are numbered in raster order of their first pixel.
pub fn label(mask: &BitMask, scratch: &mut LabelScratch, out: &mut Vec<Component>) {
    out.clear();
    scratch.raw.clear();
    for y in 0..mask.height {
        row_runs(mask, y, &mut scratch.raw);
    }
    let n = scratch.raw.len();
    scratch.parent.clear();
    scratch.parent.extend(0..n as u32);
    let raw = &scratch.raw;
    let span = |i: usize| (raw[i].y, i64::from(raw[i].x0), i64::from(raw[i].x1));
    union_rows(n, span, 1, &mut scratch.parent);
    scratch.component_of.clear();
    scratch.component_of.resize(n, 0);
    for (i, run) in raw.iter().enumerate() {
        let root = find(&mut scratch.parent, i as u32) as usize;
        let id = if root == i {
            out.push(Component {
                area: 0,
                x0: run.x0,
                y0: run.y,
                x1: run.x1 - 1,
                y1: run.y,
                first: 0,
                count: 0,
            });
            out.len() as u32 - 1
        } else {
            scratch.component_of[root]
        };
        scratch.component_of[i] = id;
        let c = &mut out[id as usize];
        c.area += run.x1 - run.x0;
        c.x0 = c.x0.min(run.x0);
        c.x1 = c.x1.max(run.x1 - 1);
        c.y1 = run.y;
        c.count += 1;
    }
    // Group runs by component (counting sort; raster order kept).
    let mut offset = 0;
    for c in out.iter_mut() {
        c.first = offset;
        offset += c.count;
    }
    scratch.fill.clear();
    scratch.fill.extend(out.iter().map(|c| c.first));
    scratch.grouped.clear();
    scratch.grouped.resize(n, Run { y: 0, x0: 0, x1: 0 });
    for (i, run) in raw.iter().enumerate() {
        let id = scratch.component_of[i] as usize;
        scratch.grouped[scratch.fill[id] as usize] = *run;
        scratch.fill[id] += 1;
    }
}

/// Reusable buffers for [`fill_holes`].
#[derive(Clone, Debug, Default)]
pub struct FillScratch {
    gaps: Vec<(u32, i64, i64)>,
    parent: Vec<u32>,
    outside: Vec<bool>,
}

/// The runs of one 8-connected component with its holes filled: every
/// background gap not 4-connected to the outside is added (docs/08
/// §4.1 step 7, Q-DET-1). `runs` must be in raster order.
pub fn fill_holes(runs: &[Run], scratch: &mut FillScratch, out: &mut Vec<Run>) {
    out.clear();
    let Some((first, last)) = runs.first().zip(runs.last()) else {
        return;
    };
    let (top, bottom) = (first.y, last.y);
    // Background gaps per row: leading, between runs, trailing. Leading
    // and trailing gaps and gaps on the first or last row are outside.
    let gaps = &mut scratch.gaps;
    gaps.clear();
    scratch.outside.clear();
    let mut i = 0;
    while i < runs.len() {
        let y = runs[i].y;
        gaps.push((y, i64::MIN / 2, i64::from(runs[i].x0)));
        scratch.outside.push(true);
        while i + 1 < runs.len() && runs[i + 1].y == y {
            gaps.push((y, i64::from(runs[i].x1), i64::from(runs[i + 1].x0)));
            scratch.outside.push(y == top || y == bottom);
            i += 1;
        }
        gaps.push((y, i64::from(runs[i].x1), i64::MAX / 2));
        scratch.outside.push(true);
        i += 1;
    }
    scratch.parent.clear();
    scratch.parent.extend(0..gaps.len() as u32);
    let gap_list = &*gaps;
    union_rows(gap_list.len(), |g| gap_list[g], 0, &mut scratch.parent);
    for g in 0..gap_list.len() {
        if scratch.outside[g] {
            let root = find(&mut scratch.parent, g as u32) as usize;
            scratch.outside[root] = true;
        }
    }
    // Merge runs across hole gaps.
    let (mut g, mut i) = (0, 0);
    while i < runs.len() {
        let y = runs[i].y;
        g += 1; // the leading gap
        let mut current = runs[i];
        while i + 1 < runs.len() && runs[i + 1].y == y {
            let root = find(&mut scratch.parent, g as u32) as usize;
            if scratch.outside[root] {
                out.push(current);
                current = runs[i + 1];
            } else {
                current.x1 = runs[i + 1].x1;
            }
            g += 1;
            i += 1;
        }
        out.push(current);
        g += 1; // the trailing gap
        i += 1;
    }
}

/// Chain-code offsets, counter-clockwise on screen from east (y down).
const DIRS: [(isize, isize); 8] = [
    (1, 0),
    (1, -1),
    (0, -1),
    (-1, -1),
    (-1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

/// Perimeter of the outer contour of the set pixels, traced with
/// Moore-neighbour following from the first set pixel in raster order
/// and measured with Kulpa's estimator 0.948·(n_even + √2·n_odd)
/// (docs/08 §4.1 step 5). Returns 0 for an empty mask or a single pixel.
/// The mask is expected to hold one 8-connected blob.
pub fn outer_perimeter(mask: &BitMask) -> f64 {
    let (w, h) = (mask.width, mask.height);
    let Some(sy) = (0..h).find(|&y| mask.row(y).iter().any(|&word| word != 0)) else {
        return 0.0;
    };
    let sx = next_bit(mask.row(sy), 0, w, true);
    let set = |x: isize, y: isize| {
        x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && mask.get(x as usize, y as usize)
    };
    let next = |x: isize, y: isize, dir: usize| -> Option<usize> {
        let first = if dir.is_multiple_of(2) {
            (dir + 7) % 8
        } else {
            (dir + 6) % 8
        };
        (0..8)
            .map(|step| (first + step) % 8)
            .find(|&d| set(x + DIRS[d].0, y + DIRS[d].1))
    };
    let (sx, sy) = (sx as isize, sy as isize);
    let Some(first_dir) = next(sx, sy, 7) else {
        return 0.0;
    };
    let (mut x, mut y, mut dir) = (sx, sy, first_dir);
    let (mut even, mut odd) = (0u64, 0u64);
    // Every boundary pixel is entered at most 4 times; this bounds the
    // loop even for degenerate inputs.
    let limit = 4 * w * h + 8;
    for _ in 0..limit {
        x += DIRS[dir].0;
        y += DIRS[dir].1;
        if dir.is_multiple_of(2) {
            even += 1;
        } else {
            odd += 1;
        }
        let Some(d) = next(x, y, dir) else {
            break;
        };
        if x == sx && y == sy && d == first_dir {
            break;
        }
        dir = d;
    }
    0.948 * (even as f64 + core::f64::consts::SQRT_2 * odd as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(rows: &[&str]) -> BitMask {
        let mut mask = BitMask::default();
        mask.reset(rows[0].len(), rows.len());
        for (y, row) in rows.iter().enumerate() {
            for (x, b) in row.bytes().enumerate() {
                if b == b'#' {
                    mask.set(x, y);
                }
            }
        }
        mask
    }

    fn show(mask: &BitMask) -> Vec<String> {
        (0..mask.height())
            .map(|y| {
                (0..mask.width())
                    .map(|x| if mask.get(x, y) { '#' } else { '.' })
                    .collect()
            })
            .collect()
    }

    fn show_runs(runs: &[Run], w: usize, h: usize) -> Vec<String> {
        let mut mask = BitMask::default();
        mask.reset(w, h);
        for r in runs {
            mask.set_span(r.y as usize, r.x0 as usize, r.x1 as usize);
        }
        show(&mask)
    }

    #[test]
    fn fr_det_001_disk_kernels_have_the_expected_shape() {
        let mut half = Vec::new();
        disk_half_widths(1, &mut half);
        assert_eq!(half, [0]);
        disk_half_widths(3, &mut half);
        assert_eq!(half, [1, 1, 1]);
        disk_half_widths(5, &mut half);
        assert_eq!(half, [1, 2, 2, 2, 1]);
        disk_half_widths(7, &mut half);
        assert_eq!(half, [1, 2, 3, 3, 3, 2, 1]);
    }

    #[test]
    fn fr_det_001_close_fills_a_thin_gap_and_open_removes_specks() {
        let mut mask = parse(&["##.####", "##.####", "##.####", "##.####"]);
        let mut scratch = MorphScratch::default();
        close(&mut mask, 3, &mut scratch);
        assert_eq!(mask.count_ones(), 28, "{:?}", show(&mask));

        let mut mask = parse(&["#......", "....###", "....###", "....###"]);
        open(&mut mask, 3, &mut scratch);
        assert_eq!(show(&mask), [".......", "....###", "....###", "....###"]);
    }

    #[test]
    fn fr_det_001_dilation_and_erosion_use_the_disk() {
        let mask = parse(&[".....", ".....", "..#..", ".....", "....."]);
        let (mut out, mut back) = (BitMask::default(), BitMask::default());
        let mut scratch = MorphScratch::default();
        dilate(&mask, &mut out, 5, &mut scratch);
        assert_eq!(show(&out), [".###.", "#####", "#####", "#####", ".###."]);
        erode(&out, &mut back, 5, &mut scratch);
        // Outside pixels count as set for erosion, so the centre survives
        // while the corner does not.
        assert!(back.get(2, 2) && !back.get(0, 0));
    }

    #[test]
    fn fr_det_001_packed_morphology_crosses_word_boundaries() {
        // A 130-px wide mask: dilation must carry between u64 words and
        // never set bits beyond the width.
        let mut mask = BitMask::default();
        mask.reset(130, 3);
        mask.set(63, 1);
        mask.set(129, 1);
        let mut out = BitMask::default();
        let mut scratch = MorphScratch::default();
        dilate(&mask, &mut out, 5, &mut scratch);
        assert!(out.get(61, 1) && out.get(65, 1) && !out.get(66, 1) && out.get(64, 0));
        assert!(out.get(127, 1) && out.get(129, 2) && !out.get(126, 1));
        assert_eq!(out.count_ones(), 15 + 9);
        out.invert();
        assert_eq!(out.count_ones(), 390 - 24);
    }

    /// The definition of the dilation and the erosion, one pixel at a time.
    #[test]
    fn fr_det_001_morphology_equals_the_definition_per_pixel() {
        let mut value = 3u64;
        let mut scratch = MorphScratch::default();
        for (width, height) in [(1, 1), (40, 9), (64, 12), (65, 7), (200, 30)] {
            for (k, one_in) in [(1, 9), (3, 40), (4, 5), (5, 60), (7, 90), (9, 30)] {
                let mut mask = BitMask::default();
                mask.reset(width, height);
                for y in 0..height {
                    for x in 0..width {
                        value = value
                            .wrapping_mul(6_364_136_223_846_793_005)
                            .wrapping_add(1);
                        if (value >> 40).is_multiple_of(one_in) {
                            mask.set(x, y);
                        }
                    }
                }
                let mut half = Vec::new();
                disk_half_widths(k, &mut half);
                let radius = half.len() / 2;
                let mut expected = BitMask::default();
                expected.reset(width, height);
                for y in 0..height {
                    for x in 0..width {
                        let near = half.iter().enumerate().any(|(i, &hw)| {
                            (y + i).checked_sub(radius).is_some_and(|yy| {
                                yy < height
                                    && (x.saturating_sub(hw)..=(x + hw).min(width - 1))
                                        .any(|xx| mask.get(xx, yy))
                            })
                        });
                        if near {
                            expected.set(x, y);
                        }
                    }
                }
                let mut out = BitMask::default();
                dilate(&mask, &mut out, k, &mut scratch);
                assert_eq!(out, expected, "{width}×{height}, k = {k}");
                // The erosion is the complement of the dilated complement.
                let mut inverse = mask.clone();
                inverse.invert();
                let mut eroded = BitMask::default();
                erode(&inverse, &mut eroded, k, &mut scratch);
                eroded.invert();
                assert_eq!(eroded, expected, "{width}×{height}, k = {k}");
                // The same for a mask with many empty rows.
                dilate(&inverse, &mut out, k, &mut scratch);
                out.invert();
                erode(&mask, &mut eroded, k, &mut scratch);
                assert_eq!(eroded, out, "{width}×{height}, k = {k}");
            }
        }
    }

    #[test]
    fn fr_det_001_labels_are_eight_connected_and_raster_ordered() {
        let mask = parse(&["#..##", ".#..#", "...#.", "##..."]);
        let mut scratch = LabelScratch::default();
        let mut comps = Vec::new();
        label(&mask, &mut scratch, &mut comps);
        assert_eq!(comps.len(), 3);
        let bbox = |c: &Component| (c.area, c.x0, c.y0, c.x1, c.y1);
        assert_eq!(bbox(&comps[0]), (2, 0, 0, 1, 1));
        assert_eq!(bbox(&comps[1]), (4, 3, 0, 4, 2));
        assert_eq!(bbox(&comps[2]), (2, 0, 3, 1, 3));
        assert_eq!(scratch.runs_of(&comps[1]).len(), 3);
        // A U shape whose arms merge late keeps one label.
        let mask = parse(&["#.#", "#.#", "###"]);
        label(&mask, &mut scratch, &mut comps);
        assert_eq!(comps.len(), 1);
        assert_eq!(comps[0].area, 7);
        assert_eq!(scratch.runs_of(&comps[0]).len(), 5);
    }

    #[test]
    fn fr_det_001_perimeter_of_squares_and_disks() {
        let mask = parse(&["....", ".##.", ".##.", "...."]);
        assert!((outer_perimeter(&mask) - 0.948 * 4.0).abs() < 1e-12);
        assert_eq!(outer_perimeter(&parse(&["...", ".#.", "..."])), 0.0);
        // A digital disk of radius 20 has circularity close to 1.
        let mut disk = BitMask::default();
        disk.reset(48, 48);
        for y in 0..48 {
            for x in 0..48 {
                let (dx, dy) = (x as f64 - 23.5, y as f64 - 23.5);
                if dx * dx + dy * dy <= 400.0 {
                    disk.set(x, y);
                }
            }
        }
        let p = outer_perimeter(&disk);
        let circularity = 4.0 * core::f64::consts::PI * disk.count_ones() as f64 / (p * p);
        assert!((0.95..1.12).contains(&circularity), "{circularity}");
    }

    #[test]
    fn fr_det_001_hole_filling_keeps_openings_to_the_outside() {
        let rows = [
            ".......", //
            ".#####.", ".#...#.", ".#.#.#.", ".#####.", "......#",
        ];
        let mask = parse(&rows);
        let (mut scratch, mut comps) = (LabelScratch::default(), Vec::new());
        label(&mask, &mut scratch, &mut comps);
        let (mut fill, mut out) = (FillScratch::default(), Vec::new());
        fill_holes(scratch.runs_of(&comps[0]), &mut fill, &mut out);
        let filled = show_runs(&out, 7, 6);
        assert_eq!(filled[2], ".#####.");
        assert_eq!(filled[3], ".#####.");
        // A C shape (gap to the outside) is not a hole.
        let c_shape = parse(&["#####", "#...#", "#....", "#...#", "#####"]);
        label(&c_shape, &mut scratch, &mut comps);
        fill_holes(scratch.runs_of(&comps[0]), &mut fill, &mut out);
        assert_eq!(show_runs(&out, 5, 5), show(&c_shape));
        // A cup open at the top row is not a hole either.
        let cup = parse(&["#.#", "#.#", "###"]);
        label(&cup, &mut scratch, &mut comps);
        fill_holes(scratch.runs_of(&comps[0]), &mut fill, &mut out);
        assert_eq!(show_runs(&out, 3, 3), show(&cup));
    }
}
