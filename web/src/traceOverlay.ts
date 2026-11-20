import { statisticsShots } from './shotNumbers';
import type { Shot } from './types';

/**
 * Trace overlays of History (FR-REP-004 compare, FR-PAR-004 All traces,
 * docs/13 §6.1): the traces of several shots, each in a window around its
 * shot, at its shot point or in absolute coordinates.
 */
export type OverlayMode = 'single' | 'compare' | 'all';
export type OverlayPosition = 'shot_point' | 'absolute';
export type OverlayScope = 'series' | 'phase' | 'session';

/** Most shots of a compare (FR-REP-004). */
export const MAX_COMPARE = 10;

/** One entry of `GET /api/v1/history/sessions/{id}/traces` (docs/17). */
export interface TraceAnswer {
  number: number;
  t_us: number;
  x_mm: number;
  y_mm: number;
  points: { t_us: number; x_mm: number; y_mm: number; break_before: boolean }[];
}

/** One trace that the target draws in the overlay mode. */
export interface OverlayTrace {
  number: number;
  color: string;
  points: { x_mm: number; y_mm: number; break_before: boolean }[];
  shot: { x_mm: number; y_mm: number };
}

/** The overlay traces in shot order, with the palette colours in turn. */
export function overlayTraces(
  answers: TraceAnswer[],
  position: OverlayPosition,
  palette: string[],
): OverlayTrace[] {
  return [...answers]
    .sort((a, b) => a.number - b.number)
    .map((answer, index) => {
      const [dx, dy] = position === 'shot_point' ? [answer.x_mm, answer.y_mm] : [0, 0];
      return {
        number: answer.number,
        color: palette[index % Math.max(1, palette.length)] ?? '#ffffff',
        points: answer.points.map((point) => ({
          x_mm: point.x_mm - dx,
          y_mm: point.y_mm - dy,
          break_before: point.break_before,
        })),
        shot: { x_mm: answer.x_mm - dx, y_mm: answer.y_mm - dy },
      };
    });
}

/**
 * The record numbers of the valid shots of a scope: the series or the
 * phase (engine run) of the selected shot, or the session.
 */
export function scopeShots(shots: Shot[], scope: OverlayScope, selected: number | null): number[] {
  const valid = statisticsShots(shots);
  if (scope === 'session') return valid.map((shot) => shot.number);
  const anchor = shots.find((shot) => shot.number === selected);
  if (!anchor) return [];
  const sameRun = (shot: Shot) => (shot.run ?? 0) === (anchor.run ?? 0);
  return valid
    .filter((shot) =>
      scope === 'phase'
        ? sameRun(shot)
        : sameRun(shot) && shot.kind === anchor.kind && shot.series_index === anchor.series_index,
    )
    .map((shot) => shot.number);
}

/** Ticks or unticks a shot of the compare, with at most `MAX_COMPARE`. */
export function toggleTick(ticked: number[], number: number): number[] {
  if (ticked.includes(number)) return ticked.filter((item) => item !== number);
  return ticked.length >= MAX_COMPARE ? ticked : [...ticked, number];
}
