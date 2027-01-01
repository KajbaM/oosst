/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import { compareRows } from './compareRows';
import type { SessionStatistics } from './sessionStatistics';

const stats = (total: number, aiming: number | null): SessionStatistics =>
  ({
    shots: 10,
    total_int: Math.floor(total / 10),
    total_tenths: total,
    inner_tens: 2,
    score: {
      mean_tenths: total / 10,
      mean_int: 9,
      median_tenths: 98,
      sd_tenths: null,
      best_tenths: 104,
      best_shot: 1,
      worst_tenths: 90,
      worst_shot: 2,
    },
    metrics:
      aiming === null
        ? []
        : [{ key: 'aiming_time_s', n: 10, mean: aiming, sd: null, min: aiming, max: aiming }],
    group: {
      mean_radius_mm: 4,
      extreme_spread_mm: 12,
      mpi_x_mm: 0,
      mpi_y_mm: 0,
      r50_mm: 3,
      sd_x_mm: 2,
      sd_y_mm: 2,
      shots: 10,
      enclosing_circle: null,
    },
    trace_group: { shots: 10, ef_trace: null, aim_stability_mm: null, aim_accuracy_mm: null },
    timing: null,
  }) as unknown as SessionStatistics;

beforeAll(() => {
  const here = dirname(fileURLToPath(import.meta.url));
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-HIST-005 session compare', () => {
  it('fr_hist_005 compares totals and metric means with the difference', () => {
    const rows = compareRows(stats(985, 6), stats(950, 7.5), ['aiming_time_s']);
    const total = rows.find((row) => row.key === 'total');
    expect(total).toMatchObject({ a: 98.5, b: 95, diff: 3.5 });
    const aiming = rows.find((row) => row.key === 'aiming_time_s');
    expect(aiming).toMatchObject({ a: 6, b: 7.5, diff: -1.5 });
    expect(rows.find((row) => row.key === 'mr')).toMatchObject({ a: 4, b: 4, diff: 0 });
  });

  it('fr_hist_005 each value has the decimals of the session info and its unit', () => {
    const a = { ...stats(985, 6), timing: { duration_s: 61.25, interval_stability_pct: 90.1 } };
    const text = (mode: 'decimal' | 'integer') =>
      compareRows(a as unknown as SessionStatistics, stats(950, 7.5), ['aiming_time_s', 'p10_0'], mode).map(
        (row) => [row.label, row.a === null ? '--' : row.text(row.a)],
      );
    const shown = new Map(text('decimal') as [string, string][]);
    expect(shown.get('Shots')).toBe('10');
    expect(shown.get('Total')).toBe('98.5');
    expect(shown.get('Inner tens')).toBe('2');
    expect(shown.get('Shooting time (s)')).toBe('61.3');
    expect(shown.get('Interval stability (%)')).toBe('90.1');
    expect(shown.get('Aiming time (s)')).toBe('6.00');
    expect(shown.has('10.0 hold (%)')).toBe(true);
    expect(compareRows(stats(950, 1), stats(940, 1), [], 'integer')[1].text(95)).toBe('95');
  });

  it('fr_hist_005 the difference of two directions is the shortest turn', () => {
    const side = (mean: number): SessionStatistics => ({
      ...stats(985, null),
      metrics: [{ key: 'dir_deg', n: 10, mean, sd: null, min: mean, max: mean }],
    });
    const row = compareRows(side(10), side(350), ['dir_deg']).at(-1);
    expect(row).toMatchObject({ a: 10, b: 350, diff: 20 });
  });

  it('fr_hist_005 gives no difference when one side has no value', () => {
    const rows = compareRows(stats(985, 6), stats(950, null), ['aiming_time_s']);
    expect(rows.find((row) => row.key === 'aiming_time_s')).toMatchObject({ a: 6, b: null, diff: null });
    expect(rows.find((row) => row.key === 'ef_trace')).toMatchObject({ a: null, b: null, diff: null });
  });
});
