import { describe, expect, it } from 'vitest';
import { DOUBLE_TAP_MS, isDoubleTap, panAbout, pinchStep } from './zoom';

describe('FR-UI-007 touch zoom', () => {
  it('fr_ui_007_zoom_about_an_anchor_keeps_the_point_below_it', () => {
    // A content point at the anchor (100, 50) stays at (100, 50).
    const pan = panAbout({ x: 20, y: -10 }, 2, { x: 100, y: 50 });
    expect(pan).toEqual({ x: -60, y: -70 });
    // Content point c is at pan + c * scale. With c = (80, 60) / 1, it is
    // at (100, 50) before the zoom and at -60 + 160, -70 + 120 after it.
    expect([pan.x + 80 * 2, pan.y + 60 * 2]).toEqual([100, 50]);
  });

  it('fr_ui_007_pinch_moves_the_point_below_the_midpoint', () => {
    const pan = panAbout({ x: 0, y: 0 }, 1, { x: 10, y: 10 }, { x: 40, y: -20 });
    expect(pan).toEqual({ x: 30, y: -30 });
  });

  it('fr_ui_007_pinch_step_gives_the_ratio_and_the_midpoints', () => {
    const step = pinchStep({ x: 60, y: 0 }, { x: 120, y: 0 }, { x: 0, y: 0 });
    expect(step).toEqual({ ratio: 2, from: { x: 30, y: 0 }, to: { x: 60, y: 0 } });
    // Two pointers at the same point give no step.
    expect(pinchStep({ x: 5, y: 5 }, { x: 9, y: 5 }, { x: 5, y: 5 })).toBeNull();
  });

  it('fr_ui_007_double_tap_needs_two_near_taps_in_a_short_time', () => {
    const first = { t_ms: 1_000, x: 100, y: 100 };
    expect(isDoubleTap(null, first)).toBe(false);
    expect(isDoubleTap(first, { t_ms: 1_000 + DOUBLE_TAP_MS, x: 110, y: 95 })).toBe(true);
    expect(isDoubleTap(first, { t_ms: 1_000 + DOUBLE_TAP_MS + 1, x: 100, y: 100 })).toBe(false);
    expect(isDoubleTap(first, { t_ms: 1_100, x: 140, y: 100 })).toBe(false);
    expect(isDoubleTap(first, { t_ms: 900, x: 100, y: 100 })).toBe(false);
  });
});
