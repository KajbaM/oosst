import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act, type ReactNode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import SessionStats from './SessionStats';
import type { MetricCollection } from './analysisPreferences';
import type { TrendData } from './StatsTrend';
import type { Shot } from './types';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}
const trend = vi.hoisted(() => ({ data: null as TrendData | null }));
vi.mock('./StatsTrend', () => ({
  default: ({ data, picker }: { data: TrendData; picker: ReactNode }) => {
    trend.data = data;
    return picker;
  },
}));

beforeAll(() => {
  initSync({ module: readFileSync(resolve('pkg/oosst_wasm_bg.wasm')) });
});

const shots = [1, 2, 3].map((number): Shot => ({
  number,
  t_us: number * 10_000_000,
  x_mm: number,
  y_mm: 0,
  score_int: 10,
  score_tenths: 106 - number,
  inner_ten: false,
  kind: 'practice',
  status: 'valid',
}));
let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  host = document.createElement('div');
  document.body.append(host);
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

const keys = () => [...host.querySelectorAll<HTMLElement>('[data-info]')].map((item) => item.dataset.info);

it('fr_par_007_live_and_coach_show_each_value_one_time', () => {
  act(() => root.render(<SessionStats shots={shots} metrics={null} />));
  expect(host.querySelector('[data-stat="total"] dd')?.textContent).toContain('31.2');
  expect(keys()).toEqual(['mpi', 'mpi_off', 'r50', 'sd', 'mec', 'ef_shots', 'interval_stability']);
});

it('fr_par_007_history_shows_all_values_in_the_info_panel', () => {
  act(() => root.render(<SessionStats shots={shots} metrics={null} tiles={false} />));
  expect(host.querySelector('[data-stat]')).toBeNull();
  expect(keys()).toHaveLength(21);
  expect(host.querySelector('[data-info="total"] dd')?.textContent).toBe('31.2 / 30');
});

it('fr_met_009_the_trend_of_a_metric_in_tenths_shows_a_score', () => {
  const values = [103, 101, 99];
  const metrics = {
    rows: shots.map(({ number }, index) => ({
      number,
      metrics: { shift_best_tenths: values[index], da_mm: 4 },
    })),
  } as unknown as MetricCollection;
  act(() => root.render(<SessionStats shots={shots} metrics={metrics} />));
  const pick = (key: string) => {
    const select = host.querySelector<HTMLSelectElement>('[aria-label="Trend value"]')!;
    act(() => {
      select.value = key;
      select.dispatchEvent(new Event('change', { bubbles: true }));
    });
    return trend.data!;
  };
  const score = pick('shift_best_tenths');
  expect(score.points.map((point) => point.value)).toEqual([10.3, 10.1, 9.9]);
  expect(score.points[2].cumulative).toBeCloseTo(10.1, 9);
  expect(score.points[2].moving).toBeCloseTo(10.1, 9);
  // The other metrics keep their values.
  expect(pick('da_mm').points.map((point) => point.value)).toEqual([4, 4, 4]);
});
