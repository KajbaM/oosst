import type { Target } from './types';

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
