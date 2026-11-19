import type { Target } from './types';
import { LOGICAL_SIZE } from './targetRenderer';

/**
 * Target zoom framing (FR-LIVE-001, FR-PAR-003, docs/13 §5.1). Display only:
 * a zoom factor of 1 frames the scoring area with the margin the trace needs
 * to approach it; a fit mode frames its circle the same way.
 */
export type FitMode = 'fit_card' | 'fit_scoring' | 'fit_black' | 'fit_9' | 'auto';
export const FIT_MODES: FitMode[] = ['fit_card', 'fit_scoring', 'fit_black', 'fit_9', 'auto'];
export const ZOOM_MIN = 0.5;
export const ZOOM_MAX = 20;
/** Auto zoom changes only when the needed zoom differs by more than this ratio. */
export const AUTO_HYSTERESIS = 1.35;
/** Auto zoom frames the newest part of the trace (µs). */
export const AUTO_WINDOW_US = 2_000_000;

export const clampZoom = (zoom: number) => Math.max(ZOOM_MIN, Math.min(ZOOM_MAX, zoom));

export function outerRadiusMm(target: Target): number {
  return Math.max(...target.rings.map((ring) => ring.diameter_mm)) / 2;
}

/** Radius of the ring scoring `score`, if the target defines it. */
export function ringRadiusMm(target: Target, score: number): number | null {
  const ring = target.rings.find((candidate) => candidate.score === score);
  return ring ? ring.diameter_mm / 2 : null;
}

function circleZoom(target: Target, radiusMm: number): number {
  return clampZoom(outerRadiusMm(target) / Math.max(radiusMm, 0.1));
}

/** Zoom of a static fit mode; `auto` starts from `fit_black`. */
export function fitZoom(target: Target, mode: FitMode): number {
  switch (mode) {
    case 'fit_card':
      return circleZoom(target, Math.min(target.card.width_mm, target.card.height_mm) / 2);
    case 'fit_scoring':
      return 1;
    case 'fit_9':
      return circleZoom(target, ringRadiusMm(target, 9) ?? outerRadiusMm(target));
    case 'fit_black':
    case 'auto':
      return circleZoom(target, target.black.diameter_mm / 2);
  }
}

/** Zoom to ring `score` (keys 1…9, 0 = ring 10); `null` when the ring does not exist. */
export function ringZoom(target: Target, score: number): number | null {
  const radius = ringRadiusMm(target, score);
  return radius === null ? null : circleZoom(target, radius);
}

/** The innermost ring that contains a point at `distanceMm` from the centre. */
export function ringAt(target: Target, distanceMm: number): number | null {
  const rings = [...target.rings]
    .filter((ring) => ring.diameter_mm / 2 >= distanceMm)
    .sort((a, b) => a.diameter_mm - b.diameter_mm);
  return rings[0]?.score ?? null;
}

/**
 * Auto zoom (follows the current trace with hysteresis): frames the newest
 * trace extent `traceRadiusMm` (largest distance from the centre) with a
 * margin, never closer than half the black and never wider than the card.
 * Keeps `current` while the needed zoom is within the hysteresis band.
 */
export function autoZoom(target: Target, current: number, traceRadiusMm: number | null): number {
  if (traceRadiusMm === null || !Number.isFinite(traceRadiusMm)) return current;
  const radius = Math.max(traceRadiusMm * 1.25, target.black.diameter_mm / 4);
  const wanted = Math.max(fitZoom(target, 'fit_card'), circleZoom(target, radius));
  const ratio = wanted / current;
  // Zoom out at once when the trace leaves the view; zoom in with hysteresis.
  if (ratio < 1 / 1.05 || ratio > AUTO_HYSTERESIS) return wanted;
  return current;
}

/** Next mode for the "cycle zoom" shortcut (Z). */
export function nextFitMode(mode: FitMode): FitMode {
  return FIT_MODES[(FIT_MODES.indexOf(mode) + 1) % FIT_MODES.length];
}

/** A point or an offset in logical canvas units (`LOGICAL_SIZE`), from the canvas centre. */
export interface ViewPoint {
  x: number;
  y: number;
}

/**
 * The pan after a zoom by `ratio` about the point `from`, with that point
 * moved to `to`. The content point below `from` is then below `to`. When
 * `to` is `from`, the point below the anchor does not move.
 */
export function panAbout(pan: ViewPoint, ratio: number, from: ViewPoint, to: ViewPoint = from): ViewPoint {
  return { x: to.x + (pan.x - from.x) * ratio, y: to.y + (pan.y - from.y) * ratio };
}

/** One step of a two-pointer pinch: one pointer moves from `before` to `after`. */
export interface PinchStep {
  /** The zoom factor of the step: the new pointer distance divided by the old distance. */
  ratio: number;
  /** The midpoint of the two pointers before the step. */
  from: ViewPoint;
  /** The midpoint of the two pointers after the step. */
  to: ViewPoint;
}

/**
 * The zoom ratio and the midpoints of a pinch step (FR-UI-007). The pointer
 * `other` does not move in this step. The result is `null` when the two
 * pointers were at the same point.
 */
export function pinchStep(before: ViewPoint, after: ViewPoint, other: ViewPoint): PinchStep | null {
  const start = Math.hypot(before.x - other.x, before.y - other.y);
  if (start <= 0) return null;
  return {
    ratio: Math.hypot(after.x - other.x, after.y - other.y) / start,
    from: { x: (before.x + other.x) / 2, y: (before.y + other.y) / 2 },
    to: { x: (after.x + other.x) / 2, y: (after.y + other.y) / 2 },
  };
}

/** A tap of one touch pointer: its end time (ms) and its position (CSS px). */
export interface Tap {
  t_ms: number;
  x: number;
  y: number;
}

/** The maximum time between the two taps of a double tap (ms). */
export const DOUBLE_TAP_MS = 300;
/** The maximum distance between the two taps of a double tap (CSS px). */
export const DOUBLE_TAP_PX = 30;
/** The maximum movement of one tap (CSS px). A longer movement is a pan. */
export const TAP_SLOP_PX = 10;

/** True when the tap `second` comes soon enough and near enough after `first`. */
export function isDoubleTap(first: Tap | null, second: Tap): boolean {
  if (!first) return false;
  const interval = second.t_ms - first.t_ms;
  return (
    interval >= 0 &&
    interval <= DOUBLE_TAP_MS &&
    Math.hypot(second.x - first.x, second.y - first.y) <= DOUBLE_TAP_PX
  );
}

/** The zoom factor and the pan of the target view. */
export interface ZoomView {
  zoom: number;
  pan: ViewPoint;
}

/**
 * The minimum length of the longer side of a rubber-band rectangle (logical
 * units). A shorter rectangle is a click and does not zoom.
 */
export const RUBBER_BAND_MIN = 12;

/**
 * The view that frames the rubber-band rectangle with the corners `a` and
 * `b` (FR-PAR-003). The rectangle centre moves to the canvas centre. The
 * longer side of the rectangle, relative to the canvas, sets the zoom. The
 * zoom stays in `ZOOM_MIN`…`ZOOM_MAX`. The result is `null` for a rectangle
 * that is too small.
 */
export function zoomToRect(view: ZoomView, a: ViewPoint, b: ViewPoint): ZoomView | null {
  const width = Math.abs(b.x - a.x);
  const height = Math.abs(b.y - a.y);
  if (Math.max(width, height) < RUBBER_BAND_MIN) return null;
  const wanted = view.zoom * Math.min(LOGICAL_SIZE / width, LOGICAL_SIZE / height);
  const zoom = clampZoom(wanted);
  const centre = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  return { zoom, pan: panAbout(view.pan, zoom / view.zoom, centre, { x: 0, y: 0 }) };
}

/** The duration of a smooth zoom (ms). */
export const SMOOTH_ZOOM_MS = 250;

/** A cubic ease: the motion starts and stops slowly. `t` is in 0…1. */
export function easeInOut(t: number): number {
  return t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2;
}

/**
 * The view at `progress` (0…1) of a smooth zoom from `from` to `to`. The
 * zoom changes by the same ratio in equal times. The pan changes linearly.
 * Both use `easeInOut`.
 */
export function interpolateView(from: ZoomView, to: ZoomView, progress: number): ZoomView {
  if (progress <= 0) return from;
  if (progress >= 1) return to;
  const t = easeInOut(progress);
  return {
    zoom: from.zoom * (to.zoom / from.zoom) ** t,
    pan: { x: from.pan.x + (to.pan.x - from.pan.x) * t, y: from.pan.y + (to.pan.y - from.pan.y) * t },
  };
}

/** True when the browser asks for reduced motion. A smooth zoom then does not animate. */
export function prefersReducedMotion(): boolean {
  return typeof window !== 'undefined' && window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
}
