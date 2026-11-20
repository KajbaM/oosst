/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import type { Shot } from './types';
import { MAX_COMPARE, overlayTraces, scopeShots, toggleTick, type TraceAnswer } from './traceOverlay';

const answer = (number: number, x: number, y: number): TraceAnswer => ({
  number,
  t_us: number * 1_000_000,
  x_mm: x,
  y_mm: y,
  points: [
    { t_us: number * 1_000_000 - 20_000, x_mm: x + 1, y_mm: y + 2, break_before: true },
    { t_us: number * 1_000_000, x_mm: x, y_mm: y, break_before: false },
  ],
});

const shot = (number: number, run: number, series: number, status = 'valid'): Shot => ({
  number,
  t_us: number * 1_000_000,
  x_mm: 0,
  y_mm: 0,
  score_int: 10,
  score_tenths: 100,
  inner_ten: false,
  kind: 'match',
  status: status as Shot['status'],
  run,
  series_index: series,
});

beforeAll(() => {
  const here = dirname(fileURLToPath(import.meta.url));
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-REP-004 FR-PAR-004 trace overlay', () => {
  it('fr_rep_004 moves each trace to its shot point', () => {
    const [first] = overlayTraces([answer(1, 3, 4)], 'shot_point', ['#111']);
    expect(first.points.map((p) => [p.x_mm, p.y_mm])).toEqual([
      [1, 2],
      [0, 0],
    ]);
    expect(first.shot).toEqual({ x_mm: 0, y_mm: 0 });
    expect(first.points[0].break_before).toBe(true);
  });

  it('fr_rep_004 keeps absolute coordinates', () => {
    const [first] = overlayTraces([answer(1, 3, 4)], 'absolute', ['#111']);
    expect(first.points[1]).toMatchObject({ x_mm: 3, y_mm: 4 });
    expect(first.shot).toEqual({ x_mm: 3, y_mm: 4 });
  });

  it('fr_rep_004 gives colours in shot order and repeats the palette', () => {
    const traces = overlayTraces([answer(4, 0, 0), answer(1, 0, 0), answer(2, 0, 0)], 'absolute', ['a', 'b']);
    expect(traces.map((trace) => [trace.number, trace.color])).toEqual([
      [1, 'a'],
      [2, 'b'],
      [4, 'a'],
    ]);
  });

  it('fr_par_004 lists the valid shots of the series, the phase or the session', () => {
    const shots = [shot(1, 0, 1), shot(2, 0, 1), shot(3, 0, 2, 'deleted'), shot(4, 0, 2), shot(5, 1, 1)];
    expect(scopeShots(shots, 'session', null)).toEqual([1, 2, 4, 5]);
    expect(scopeShots(shots, 'series', 4)).toEqual([4]);
    expect(scopeShots(shots, 'series', 1)).toEqual([1, 2]);
    expect(scopeShots(shots, 'phase', 2)).toEqual([1, 2, 4]);
    expect(scopeShots(shots, 'phase', 5)).toEqual([5]);
    // Without a selected shot, a series or phase scope is empty.
    expect(scopeShots(shots, 'series', null)).toEqual([]);
  });

  it('fr_rep_004 ticks at most 10 shots', () => {
    let ticked: number[] = [];
    for (let number = 1; number <= 12; number += 1) ticked = toggleTick(ticked, number);
    expect(ticked).toHaveLength(MAX_COMPARE);
    expect(toggleTick(ticked, 3)).not.toContain(3);
  });
});
