/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import HistoryView from './HistoryView';

/** The loads of the History view (NFR-USA-009, change `history-loads`). */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

// jsdom has no canvas, so the graphs draw nothing.
vi.mock('uplot', () => ({
  default: class {
    setSize() {}
    setData() {}
    setScale() {}
    redraw() {}
    destroy() {}
  },
}));

const here = dirname(fileURLToPath(import.meta.url));
const target = JSON.parse(
  readFileSync(resolve(here, '../../data/targets/issf_10m_air_pistol.json'), 'utf8'),
) as object;

const analysis = { shots: 2, total_int: 20, total_tenths: 208, inner_tens: 1, series_tenths: [208] };
const session = (id: string) => ({
  id,
  title: `Session ${id}`,
  target_id: 'issf_10m_air_pistol',
  input_mode: 'camera',
  status: 'ended',
  elapsed_us: 60_000_000,
  started_utc: '2026-12-24T10:00:00Z',
  updated_utc: '2026-12-24T10:01:00Z',
  analysis,
});
const shot = (number: number) => ({
  id: number,
  number,
  t_us: number * 10_000_000,
  x_mm: number,
  y_mm: 0,
  score_int: 10,
  score_tenths: 104,
  inner_ten: true,
  kind: 'match',
  status: 'valid',
  display_number: number,
  series_index: 1,
  run: 0,
});
const detail = (id: string) => ({
  ...session(id),
  target,
  timing: {
    duration_s: 60,
    average_interval_s: null,
    interval_sd_s: null,
    interval_stability_pct: null,
    intervals_s: [],
  },
  snapshot: {
    session_id: id,
    title: `Session ${id}`,
    status: 'ended',
    input_mode: 'camera',
    target_id: 'issf_10m_air_pistol',
    elapsed_us: 60_000_000,
    shots: [shot(1), shot(2)],
  },
});

/** The answer of the station; `undefined` is a refusal. */
type Station = (path: string) => unknown;

function library(path: string): unknown {
  if (path === '/api/v1/history/sessions') return [session('a'), session('b')];
  if (/\/history\/sessions\/[ab]$/.test(path)) return detail(path.at(-1)!);
  if (path.endsWith('/metrics')) return { rows: [] };
  if (path.endsWith('/traces')) return { traces: [] };
  if (path.endsWith('/episodes')) return [];
  if (path.endsWith('/shooters')) return { shooters: [] };
  if (path.endsWith('/disciplines')) return { disciplines: [] };
  if (path.endsWith('/settings/app')) return { settings: {} };
  return undefined;
}

let container: HTMLDivElement;
let root: Root;
let requests: string[];

const wait = (ms = 30) => act(() => new Promise<void>((done) => setTimeout(done, ms)));
const alerts = () => [...container.querySelectorAll('[role="alert"]')].map((item) => item.textContent);
const count = (path: string) => requests.filter((item) => item === path).length;
const click = (text: string) => {
  const button = [...container.querySelectorAll('button')].find((item) => item.textContent?.includes(text));
  if (!button) throw new Error(`no button ${text}`);
  act(() => button.click());
};

async function open(station: Station) {
  vi.stubGlobal('fetch', async (url: string) => {
    const path = url.split('?')[0];
    requests.push(path);
    const answer = await station(path);
    return answer === undefined
      ? Response.json({ error: { message: `refused ${path.split('/').at(-1)}` } }, { status: 500 })
      : Response.json(answer);
  });
  act(() => root.render(<HistoryView initialSessionId={null} initialShotNumber={null} />));
  await wait();
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
    },
  );
});

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  requests = [];
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  localStorage.clear();
});

describe('NFR-USA-009 the loads of the History view', () => {
  it('nfr_usa_009_a_stored_session_needs_one_read_of_the_list_and_of_the_metrics', async () => {
    await open(library);
    expect(container.textContent).toContain('Session a');
    expect(count('/api/v1/history/sessions/a')).toBe(1);
    expect(count('/api/v1/history/sessions/a/metrics')).toBe(1);
    expect(count('/api/v1/history/sessions')).toBe(1);
  });

  it('nfr_usa_009_the_error_of_a_shot_ends_with_another_shot', async () => {
    const recorded = { shot: shot(1), points: [], complete: true, metrics: {}, timeline: [], shift: [] };
    await open((path) => {
      if (path.endsWith('/shots/1'))
        return {
          ...recorded,
          analysis: { samples: 0, distance_mm: 0, pre_shot_coverage_pct: 100, raw_path_1s_mm: 0 },
        };
      return library(path);
    });
    expect(alerts()).toEqual(['refused 2']);
    const row = container.querySelector<HTMLElement>('tr[data-number="1"] button');
    act(() => row?.click());
    await wait();
    expect(requests).toContain('/api/v1/history/sessions/a/shots/1');
    expect(alerts()).toEqual([]);
  });

  it('nfr_usa_009_a_failed_list_of_episodes_is_not_an_empty_list', async () => {
    await open((path) => (path.endsWith('/episodes') ? undefined : library(path)));
    const panel = container.querySelector('.episode-list')?.textContent;
    expect(panel).toContain('The list of the episodes did not load: refused episodes');
    expect(panel).not.toContain('This session has no non-shot episodes.');
  });

  it('nfr_usa_009_the_error_of_an_empty_library_ends_with_the_next_good_answer', async () => {
    let works = false;
    await open((path) => {
      if (path === '/api/v1/history/sessions') return works ? [] : undefined;
      return library(path);
    });
    expect(alerts()).toEqual(['refused sessions']);
    works = true;
    click('Refresh');
    await wait();
    expect(alerts()).toEqual([]);
  });

  it('nfr_usa_009_a_refresh_keeps_the_open_session_until_the_answer', async () => {
    let slow: Promise<unknown> | null = null;
    await open((path) => (slow && path.endsWith('/sessions/a') ? slow : library(path)));
    let answer: (value: unknown) => void = () => undefined;
    slow = new Promise((done) => (answer = done));
    click('Refresh');
    await wait();
    expect(container.textContent).not.toContain('Loading saved session');
    expect(container.querySelector('tr[data-number="2"]')).not.toBeNull();
    answer(detail('a'));
    await wait();
    expect(container.querySelector('tr[data-number="2"]')).not.toBeNull();
  });
});
