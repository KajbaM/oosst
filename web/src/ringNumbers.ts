import type { Target } from './types';

/** One number on the target face, in logical units from the centre (y down). */
export interface RingNumber {
  score: number;
  x: number;
  y: number;
  /** Height of the font. */
  size: number;
  /** The number is on the black, so it needs a light colour. */
  onBlack: boolean;
}

/** The largest and the smallest height of a number, logical units. */
export const NUMBER_MAX = 24;
export const NUMBER_MIN = 14;
/** Height of a number as a part of the width of its ring band. */
const BAND_PART = 0.62;
/** Width of a digit as a part of its height. */
const DIGIT_WIDTH = 0.6;

/** The radius (mm) of the inner ten ring, or null when the target has no ring for it. */
export function innerTenRadius(target: Target): number | null {
  const { rule = 'touch', reference_diameter_mm: diameter } = target.inner_ten;
  const ten = target.rings.find((ring) => ring.score === 10);
  // `shot_out` refers to the 10 dot itself: the target has no second ring.
  if (rule !== 'touch' || !(diameter > 0) || !ten || diameter >= ten.diameter_mm) return null;
  return diameter / 2;
}

/**
 * The ring numbers of a target (docs/13 §10.1): each score in the middle of
 * its ring band, on the four axes. A number shows only when it fits its
 * band at this scale, so the 10 shows only at a high zoom. A target with
 * white aiming lines has no numbers on the horizontal axis.
 */
export function ringNumbers(target: Target, scale: number, showInnerTen: boolean): RingNumber[] {
  const rings = [...target.rings].sort((a, b) => a.diameter_mm - b.diameter_mm);
  const innerTen = showInnerTen ? innerTenRadius(target) : null;
  const black = (target.black.diameter_mm / 2) * scale;
  const out: RingNumber[] = [];
  rings.forEach((ring, index) => {
    let outer = (ring.diameter_mm / 2) * scale;
    let inner = (index > 0 ? rings[index - 1].diameter_mm / 2 : (innerTen ?? 0)) * scale;
    // The edge of the black can be in a band (50 m rifle, ring 3). The
    // number goes into the wider part, so that it has one background.
    if (inner < black && black < outer) {
      if (outer - black >= black - inner) inner = black;
      else outer = black;
    }
    const band = outer - inner;
    const digits = String(ring.score).length;
    const size = Math.min(NUMBER_MAX, (band * BAND_PART) / Math.max(1, digits * DIGIT_WIDTH));
    if (size < NUMBER_MIN) return;
    const radius = (outer + inner) / 2;
    const onWhiteDot = index === 0 && target.white_center_dot === true;
    const onBlack = !onWhiteDot && radius < black;
    const axes: [number, number][] = [
      [0, -radius],
      [0, radius],
    ];
    if (!target.white_aiming_lines) axes.push([-radius, 0], [radius, 0]);
    for (const [x, y] of axes) out.push({ score: ring.score, x, y, size, onBlack });
  });
  return out;
}
