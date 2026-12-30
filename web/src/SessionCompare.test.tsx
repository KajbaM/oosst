/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import SessionCompare from './SessionCompare';
import { sessionOption, type SessionChoice } from './sessionOption';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));
const shot = {
  id: 1,
  number: 1,
  t_us: 10_000_000,
  x_mm: 1,
  y_mm: 0,
  score_int: 10,
  score_tenths: 104,
  inner_ten: true,
  kind: 'match' as const,
  status: 'valid' as const,
  display_number: 1,
  series_index: 1,
  run: 0,
};
const A = { id: 'a', title: 'Session A', started_utc: '2026-12-30T10:00:00Z' };
const B = { id: 'b', title: 'Session B', started_utc: '2026-12-30T10:00:00Z' };
const C = { id: 'c', title: 'Session C', started_utc: '2026-12-30T10:00:00Z' };

let container: HTMLDivElement;
let root: Root;

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});
beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  vi.stubGlobal('fetch', (path: string) =>
    Promise.resolve(
      Response.json(path.includes('/metrics') ? { rows: [] } : { snapshot: { shots: [shot] } }),
    ),
  );
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
});
afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

const wait = () => act(() => new Promise<void>((done) => setTimeout(done, 20)));
const show = async (sessions: SessionChoice[]) => {
  act(() =>
    root.render(<SessionCompare sessions={sessions} shots={[shot]} rows={[]} onUseAsModel={() => {}} />),
  );
  await wait();
};
const select = () => container.querySelector('select')!;
const table = () => container.querySelector('table');

it('FR-HIST-005: the open session has no comparison with itself', async () => {
  // Session A is open.
  await show([B, C]);
  act(() => {
    select().value = 'b';
    select().dispatchEvent(new Event('change', { bubbles: true }));
  });
  await wait();
  expect(table()).not.toBeNull();

  // The user opens session C: the comparison with B stays.
  await show([A, B]);
  expect(select().value).toBe('b');
  expect(table()).not.toBeNull();

  // The user opens session B: the panel shows only the select.
  await show([A, C]);
  expect(select().value).toBe('');
  expect(table()).toBeNull();
  expect(container.querySelector('button')).toBeNull();
});

it('fr_hist_007_sessions_with_one_title_have_different_texts', async () => {
  const later = { ...B, id: 'later', started_utc: '2026-12-30T12:30:00Z' };
  await show([B, later]);
  const texts = [...select().options].slice(1).map((option) => option.textContent);
  expect(new Set(texts).size).toBe(2);
  for (const text of texts) expect(text?.startsWith(`${B.title} · `), String(text)).toBe(true);
  // The text has the local time of the start.
  const time = new Date(later.started_utc).toLocaleTimeString([], { timeStyle: 'short' });
  expect(texts[1]).toContain(time);
  expect(sessionOption({ ...B, started_utc: 'damaged' })).toBe(B.title);
});
