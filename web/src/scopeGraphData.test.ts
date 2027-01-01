import { describe, expect, it } from 'vitest';
import type { Shot } from './types';
import { ascending, coordinationRange, intervalBars, scopeTraceInput } from './scopeGraphData';

const shot = (number: number, tenths: number): Shot => ({
  number,
  t_us: number * 10_000_000,
  x_mm: 0,
  y_mm: 0,
  score_int: Math.floor(tenths / 10),
  score_tenths: tenths,
  inner_ten: false,
});

describe('FR-PAR-005 scope graph data', () => {
  it('fr_par_005 turns the traces route answer into the core input', () => {
    const input = scopeTraceInput([
      {
        number: 2,
        t_us: 5_000_000,
        x_mm: 0,
        y_mm: 0,
        points: [{ t_us: 4_000_000, x_mm: 1, y_mm: 2, break_before: true }],
      },
    ]);
    expect(input).toEqual([
      { shot_us: 5_000_000, points: [{ t_us: 4_000_000, x_mm: 1, y_mm: 2, break_before: true }] },
    ]);
  });

  it('fr_par_005 gives one score bar per shot at its time and marks the 10s', () => {
    const shots = [shot(1, 104), shot(2, 98)];
    expect(intervalBars(shots, 'decimal')).toEqual([
      { x: 10, score: 10.4, ten: true },
      { x: 20, score: 9.8, ten: false },
    ]);
    // FR-SCO-010: the graph follows the score display.
    expect(intervalBars(shots, 'integer').map((bar) => bar.score)).toEqual([10, 9]);
  });

  it('fr_par_005 gives the last 0.2 s before the shot as the coordination range', () => {
    expect(coordinationRange([-2000, -210, -200, -100, 0, 10])).toEqual([2, 4]);
    expect(coordinationRange([10, 20])).toBeNull();
  });
});

it('fr_par_005 the chart of the shares goes from the lowest to the highest score', () => {
  const shares = [{ score: 10 }, { score: 9 }, { score: 7 }];
  expect(ascending(shares).map((share) => share.score)).toEqual([7, 9, 10]);
  expect(shares[0].score).toBe(10);
});
