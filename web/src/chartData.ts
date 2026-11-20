import type { MetricValues } from './analysisPreferences';
import type { Shot } from './types';

/**
 * Values of the History analysis charts (FR-REP-006): the score in points
 * or a metric of the metric rows, for the shots of the statistics scope.
 */
export type MetricRows = { number: number; metrics: MetricValues }[];

/** The value of `key` for a shot: `score` is the decimal score in points. */
function value(shot: Shot, row: MetricValues | undefined, key: string): number | null {
  if (key === 'score') return shot.score_tenths / 10;
  const item = row?.[key];
  return typeof item === 'number' && Number.isFinite(item) ? item : null;
}

/** The (x, y) pairs of the shots that have both values. */
export function chartPairs(
  shots: Shot[],
  rows: MetricRows,
  xKey: string,
  yKey: string,
): { number: number; x: number; y: number }[] {
  const byNumber = new Map(rows.map((row) => [row.number, row.metrics]));
  return shots.flatMap((shot) => {
    const metrics = byNumber.get(shot.number);
    const x = value(shot, metrics, xKey);
    const y = value(shot, metrics, yKey);
    return x === null || y === null ? [] : [{ number: shot.number, x, y }];
  });
}

/** The values of `key` of the shots that have one. */
export function chartValues(shots: Shot[], rows: MetricRows, key: string): number[] {
  const byNumber = new Map(rows.map((row) => [row.number, row.metrics]));
  return shots.flatMap((shot) => {
    const item = value(shot, byNumber.get(shot.number), key);
    return item === null ? [] : [item];
  });
}
