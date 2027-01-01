import { shotTenths, type ScoreMode } from './scoreMode';
import type { TraceAnswer } from './traceOverlay';
import type { Shot } from './types';

/** Data of the scope graphs panel (FR-PAR-005, docs/11 §5). */

/** The core input of `scope_curves_json`: one entry per shot. */
export function scopeTraceInput(
  answers: TraceAnswer[],
): { shot_us: number; points: TraceAnswer['points'] }[] {
  return answers.map((answer) => ({ shot_us: answer.t_us, points: answer.points }));
}

/** The Intervals graph: a score bar at each shot time (s) in the score display; 10s marked. */
export function intervalBars(shots: Shot[], mode: ScoreMode): { x: number; score: number; ten: boolean }[] {
  return shots.map((shot) => ({
    x: shot.t_us / 1_000_000,
    score: shotTenths(shot, mode) / 10,
    ten: shot.score_int >= 10,
  }));
}

/** The index range of the offsets in the last 0.2 s before the shot. */
export function coordinationRange(offsetsMs: number[]): [number, number] | null {
  const first = offsetsMs.findIndex((offset) => offset >= -200);
  let last = -1;
  offsetsMs.forEach((offset, index) => {
    if (offset <= 0) last = index;
  });
  return first >= 0 && last >= first ? [first, last] : null;
}

/** The shares from the lowest to the highest score: the chart library needs increasing x values. */
export const ascending = <T extends { score: number }>(shares: T[]): T[] =>
  [...shares].sort((a, b) => a.score - b.score);
