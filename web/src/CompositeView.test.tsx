/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, expect, it } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import CompositeView from './CompositeView';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));
const shot = (number: number, series_index: number) => ({
  id: number,
  number,
  t_us: number * 10_000_000,
  x_mm: number,
  y_mm: 0,
  score_int: 10,
  score_tenths: 104,
  inner_ten: true,
  kind: 'match' as const,
  status: 'valid' as const,
  display_number: number,
  series_index,
  run: 0,
});
const SHOTS = [shot(1, 1), shot(2, 1), shot(3, 2)];

let container: HTMLDivElement;
let root: Root;

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});
beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  localStorage.clear();
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
});
afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

const show = (shots: typeof SHOTS) => act(() => root.render(<CompositeView shots={shots} target={null} />));
const select = (label: string, value: string) =>
  act(() => {
    const element = container.querySelector<HTMLSelectElement>(`select[aria-label="${label}"]`)!;
    element.value = value;
    element.dispatchEvent(new Event('change', { bubbles: true }));
  });
const shown = () => container.querySelector('canvas')!.dataset.shots;

it('FR-COACH-003 shows the current series when an undo removes the selected series', () => {
  show(SHOTS);
  select('Composite scope', 'series');
  select('Composite series', '1');
  expect(shown()).toBe('2');
  select('Composite series', '2');
  expect(shown()).toBe('1');
  show(SHOTS.slice(0, 2));
  expect(container.querySelector<HTMLSelectElement>('select[aria-label="Composite series"]')!.value).toBe(
    '0',
  );
  expect(shown()).toBe('2');
});
