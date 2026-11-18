import { describe, expect, it } from 'vitest';
import {
  DOUBLE_TAP_MS,
  RUBBER_BAND_MIN,
  SMOOTH_ZOOM_MS,
  ZOOM_MAX,
  easeInOut,
  interpolateView,
  isDoubleTap,
  panAbout,
  pinchStep,
  zoomToRect,
} from './zoom';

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

describe('FR-LIVE-001 FR-PAR-003 rubber-band zoom and smooth zoom', () => {
  const view = { zoom: 2, pan: { x: 0, y: 0 } };

  it('fr_par_003_rubber_band_frames_the_rectangle', () => {
    // A 200 × 100 rectangle with its centre at (100, 50): the zoom is 4 times larger,
    // and the rectangle centre moves to the canvas centre.
    const framed = zoomToRect(view, { x: 0, y: 0 }, { x: 200, y: 100 });
    expect(framed).toEqual({ zoom: 8, pan: { x: -400, y: -200 } });
    // The order of the corners has no effect.
    expect(zoomToRect(view, { x: 200, y: 100 }, { x: 0, y: 0 })).toEqual(framed);
    // The content point at the rectangle centre is at the canvas centre.
    expect([-400 + 100 * 4, -200 + 50 * 4]).toEqual([0, 0]);
  });

  it('fr_par_003_rubber_band_keeps_the_zoom_limits', () => {
    // A 20 × 20 rectangle asks for zoom 80. The zoom stops at ZOOM_MAX, and the
    // rectangle centre still moves to the canvas centre.
    const framed = zoomToRect(view, { x: 0, y: 0 }, { x: 20, y: 20 });
    expect(framed?.zoom).toBe(ZOOM_MAX);
    expect(framed?.pan).toEqual({ x: -100, y: -100 });
  });

  it('fr_par_003_a_small_rectangle_does_not_zoom', () => {
    const side = RUBBER_BAND_MIN - 1;
    expect(zoomToRect(view, { x: 10, y: 10 }, { x: 10 + side, y: 10 + side })).toBeNull();
    // One long side is sufficient.
    expect(zoomToRect(view, { x: 0, y: 0 }, { x: 200, y: 0 })?.zoom).toBe(8);
  });

  it('fr_par_003_smooth_zoom_interpolates_the_view', () => {
    const from = { zoom: 1, pan: { x: 0, y: 0 } };
    const to = { zoom: 4, pan: { x: 100, y: -40 } };
    expect(interpolateView(from, to, 0)).toEqual(from);
    expect(interpolateView(from, to, -1)).toEqual(from);
    expect(interpolateView(from, to, 1)).toEqual(to);
    expect(interpolateView(from, to, 2)).toEqual(to);
    // At the half time, the zoom is the geometric mean and the pan is the midpoint.
    const half = interpolateView(from, to, 0.5);
    expect(half.zoom).toBeCloseTo(2, 9);
    expect(half.pan.x).toBeCloseTo(50, 9);
    expect(half.pan.y).toBeCloseTo(-20, 9);
  });

  it('fr_par_003_smooth_zoom_starts_and_stops_slowly', () => {
    expect(easeInOut(0)).toBe(0);
    expect(easeInOut(0.5)).toBeCloseTo(0.5, 9);
    expect(easeInOut(1)).toBe(1);
    expect(easeInOut(0.25)).toBeLessThan(0.25);
    expect(easeInOut(0.75)).toBeGreaterThan(0.75);
    expect(SMOOTH_ZOOM_MS).toBeGreaterThan(0);
  });
});
