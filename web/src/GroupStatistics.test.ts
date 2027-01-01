import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it } from 'vitest';
import { initSync, session_statistics_json } from '../pkg/oosst_wasm';
import { MetricAveragesTable, TraceGroupTiles } from './GroupStatistics';
import type { SessionStatistics } from './sessionStatistics';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve(__dirname, '../pkg/oosst_wasm_bg.wasm')) });
});

const shot = (number: number, x_mm: number, y_mm: number, score_int: number, score_tenths: number) => ({
  number,
  x_mm,
  y_mm,
  score_int,
  score_tenths,
  inner_ten: false,
});

// The vector of the core test `fr_met_004_trace_group_statistics_come_from_the_metric_rows`.
const SHOTS = [shot(1, 0, 0, 10, 109), shot(2, 2, 0, 10, 104), shot(3, 0, 2, 9, 96)];
const ROWS = [
  {
    number: 1,
    metrics: {
      aap_x_mm: 3,
      aap_y_mm: 0,
      hold_sd_x_mm: 2,
      hold_sd_y_mm: 1,
      coverage_pct: 25,
      control_ms: 1000,
    },
  },
  {
    number: 2,
    metrics: { aap_x_mm: -3, aap_y_mm: 4, hold_sd_x_mm: 0, hold_sd_y_mm: 1, coverage_pct: 75 },
  },
  { number: 3, metrics: { aap_x_mm: null, aap_y_mm: null } },
];

const statistics = (rows: unknown[]) =>
  JSON.parse(session_statistics_json(JSON.stringify(SHOTS), JSON.stringify(rows))) as SessionStatistics;

describe('FR-MET-004 trace group values in session statistics', () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
  });

  const value = (stat: string) => container.querySelector(`[data-stat="${stat}"] dd`)?.textContent ?? null;

  it('fr_met_004_tiles_show_the_core_trace_group_values', async () => {
    const stats = statistics(ROWS);
    // The values come from the core, not from a TypeScript formula (A2).
    expect(stats.trace_group.shots).toBe(2);
    await act(async () => root.render(createElement(TraceGroupTiles, { group: stats.trace_group })));
    expect(container.querySelector('[aria-label="Trace group statistics"]')).not.toBeNull();
    expect(value('ef-trace')).toBe(stats.trace_group.ef_trace?.toFixed(2));
    expect(value('ef-trace')).toBe('1.00');
    // aim_stability = √52 mm, aim_accuracy = 2 mm (docs/11 §4).
    expect(value('aim-stability')).toBe('7.2 mm');
    expect(value('aim-accuracy')).toBe('2.0 mm');
    expect(container.querySelector('[data-trace-shots]')?.getAttribute('data-trace-shots')).toBe('2');
  });

  it('fr_met_004_tiles_show_no_value_without_trace_rows', async () => {
    const stats = statistics([]);
    expect(stats.trace_group.shots).toBe(0);
    await act(async () => root.render(createElement(TraceGroupTiles, { group: stats.trace_group })));
    expect(value('ef-trace')).toBe('--');
    expect(value('aim-stability')).toBe('--');
    expect(value('aim-accuracy')).toBe('--');
  });

  it('fr_met_009_a_metric_in_tenths_of_a_ring_shows_as_a_score', async () => {
    const row = (number: number, shift_best_tenths: number, p10_0: number) => ({
      number,
      metrics: { shift_best_tenths, p10_0 },
    });
    const { metrics } = statistics([row(1, 80, 0), row(2, 109, 100), row(3, 105, 50)]);
    await act(async () => root.render(createElement(MetricAveragesTable, { metrics, loading: false })));
    const cells = (key: string) =>
      [...container.querySelectorAll(`[data-metric="${key}"] td`)].map((cell) => cell.textContent);
    expect(cells('shift_best_tenths')).toEqual(['Shift best score', '9.8 ± 1.6', '8.0 – 10.9', '3']);
    // The SD and the range have the decimals of the mean.
    expect(cells('p10_0')).toEqual(['10.0 hold', '50.0 % ± 50.0', '0.0 – 100.0', '3']);
  });
});
