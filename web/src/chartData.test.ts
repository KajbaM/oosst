import { describe, expect, it } from 'vitest';
import type { Shot } from './types';
import { chartPairs, chartValues, type MetricRows } from './chartData';

const shot = (number: number, tenths: number): Shot => ({
  number,
  t_us: number * 1_000_000,
  x_mm: 0,
  y_mm: 0,
  score_int: Math.floor(tenths / 10),
  score_tenths: tenths,
  inner_ten: false,
});
const shots = [shot(1, 100), shot(2, 95), shot(3, 105)];
const rows: MetricRows = [
  { number: 1, metrics: { aiming_time_s: 4, interval_s: null, s1_mm_s: 10 } },
  { number: 2, metrics: { aiming_time_s: 6, interval_s: 30, s1_mm_s: true } },
  { number: 3, metrics: { aiming_time_s: 8, interval_s: 25 } },
];

describe('FR-REP-006 chart data', () => {
  it('fr_rep_006 pairs two metrics and gives the score in points', () => {
    expect(chartPairs(shots, rows, 'aiming_time_s', 'score')).toEqual([
      { number: 1, x: 4, y: 10 },
      { number: 2, x: 6, y: 9.5 },
      { number: 3, x: 8, y: 10.5 },
    ]);
  });

  it('fr_rep_006 leaves out the first shot of the interval chart', () => {
    expect(chartPairs(shots, rows, 'interval_s', 'score').map((pair) => pair.number)).toEqual([2, 3]);
  });

  it('fr_rep_006 leaves out shots without a numeric value', () => {
    expect(chartValues(shots, rows, 's1_mm_s')).toEqual([10]);
    expect(chartValues(shots, rows, 'score')).toEqual([10, 9.5, 10.5]);
    // A shot outside the rows has no metric.
    expect(chartValues([...shots, shot(4, 90)], rows, 'aiming_time_s')).toEqual([4, 6, 8]);
  });
});
