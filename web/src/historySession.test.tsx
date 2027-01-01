import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, expect, it, vi } from 'vitest';
import apTarget from '../../data/targets/issf_10m_air_pistol.json';
import { initSync } from '../pkg/oosst_wasm';
import HistoryView from './HistoryView';
import type { Shot } from './types';

/** The open session of History: its first shot, its heading and its controls. */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve('pkg/oosst_wasm_bg.wasm')) });
});

const seen = vi.hoisted(() => ({
  exported: null as unknown,
  snapshot: {} as object,
  episodes: [] as object[],
  requests: [] as string[],
}));

// The canvas and the plots are out of scope: jsdom has no canvas.
vi.mock('./TargetView', () => ({ default: () => null }));
vi.mock('./AnalysisGraphs', () => ({ default: () => null }));
vi.mock('./SessionStats', () => ({ default: () => null }));
vi.mock('./AnalysisCharts', () => ({ default: () => null }));
vi.mock('./ScopeGraphs', () => ({ default: () => null }));
vi.mock('./SessionCompare', () => ({ default: () => null }));
vi.mock('./SessionExport', () => ({
  default: ({ session }: { session: unknown }) => {
    seen.exported = session;
    return null;
  },
}));

const shot = (number: number, status: 'valid' | 'deleted' = 'valid') =>
  ({
    id: number,
    number,
    t_us: number * 5_000_000,
    x_mm: 0,
    y_mm: 0,
    score_int: 10,
    score_tenths: 104,
    inner_ten: true,
    kind: 'match',
    status,
    fire_mode: 'air',
  }) as Shot;

const analysis = { shots: 2, total_int: 20, total_tenths: 208, inner_tens: 2, series_tenths: [208] };
const session = {
  id: 'a',
  title: 'Session a',
  target_id: 'issf_10m_air_pistol',
  input_mode: 'camera',
  status: 'ended',
  elapsed_us: 60_000_000,
  started_utc: '2026-12-24T10:00:00Z',
  updated_utc: '2026-12-24T10:01:00Z',
  analysis,
};

vi.mock('./api', () => ({
  errorMessage: (reason: unknown) => String(reason),
  requestJson: (path: string) => {
    seen.requests.push(path);
    if (path === '/api/v1/history/sessions') return Promise.resolve([session]);
    if (path === '/api/v1/history/sessions/a')
      return Promise.resolve({
        ...session,
        target: apTarget,
        shot_delays_us: { dry: 1000, live: 1000 },
        snapshot: { session_id: 'a', fire_mode: 'air', ...session, ...seen.snapshot },
      });
    if (path.startsWith('/api/v1/shooters')) return Promise.resolve({ shooters: [] });
    if (path.startsWith('/api/v1/disciplines')) return Promise.resolve({ disciplines: [] });
    if (path.endsWith('/episodes')) return Promise.resolve(seen.episodes);
    if (path.includes('/metrics')) return Promise.resolve({ control_ms: 1000, definitions: [], rows: [] });
    if (path.endsWith('/shot-delay')) return Promise.resolve({ moved: [1], skipped: [] });
    // The trace never arrives: the target is a stub.
    return new Promise(() => {});
  },
}));

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  localStorage.clear();
  seen.requests = [];
  seen.episodes = [];
  seen.snapshot = { shots: [shot(1), shot(2)] };
  host = document.createElement('div');
  document.body.append(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

async function open() {
  await act(async () => root.render(<HistoryView initialSessionId={null} initialShotNumber={null} />));
  for (let step = 0; step < 5; step += 1) await act(async () => Promise.resolve());
}
const heading = () => host.querySelector('.history-replay-heading h3')?.textContent;

it('fr_rep_001_a_session_opens_with_its_last_shot_that_is_not_deleted', async () => {
  seen.snapshot = { shots: [shot(1), shot(2), shot(3, 'deleted')] };
  await open();
  expect(host.querySelector('tr.selected')?.getAttribute('data-number')).toBe('2');
  expect(heading()).toBe('Shot 2 replay');
});

it('fr_rep_001_a_session_with_deleted_shots_only_opens_with_its_group', async () => {
  seen.snapshot = { shots: [shot(1, 'deleted')] };
  await open();
  expect(host.querySelector('tr.selected')).toBeNull();
  expect(heading()).toBe('Session shot group');
});

const button = (name: string) =>
  [...host.querySelectorAll('button')].find(
    (item) => item.textContent?.trim() === name || item.getAttribute('aria-label') === name,
  )!;

it('fr_rep_005_the_replay_of_an_episode_is_not_the_shot_group', async () => {
  const hold = { hold_mr_mm: 2, hold_ratio_pct: 50, hold_freq_hz: 1 };
  seen.episodes = [
    {
      id: 'e',
      number: 4,
      t_start_us: 1_000_000,
      t_end_us: 4_000_000,
      shot_id: null,
      target_id: 'issf_10m_air_pistol',
      kind: 'non_shot',
      stored: 1,
      metrics: { duration_s: 3, control_ms: 1000, last: hold, steadiest: hold, whole: hold },
    },
  ];
  await open();
  const group = () => button('Shot group').getAttribute('aria-pressed');
  act(() => button('Replay episode 1').click());
  expect(heading()).toBe('Non-shot episode replay');
  expect(group()).toBe('false');
  act(() => button('Shot group').click());
  expect(heading()).toBe('Session shot group');
  expect(group()).toBe('true');
});

const delayInput = () => host.querySelector<HTMLInputElement>('.shot-delay-control input')!;
const applyDelay = () => host.querySelector<HTMLButtonElement>('.shot-delay-control button')!;
const typeDelay = (text: string) =>
  act(() => {
    const input = delayInput();
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(input, text);
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });

it('fr_par_014_an_empty_shot_delay_is_not_0', async () => {
  await open();
  expect(delayInput().value).toBe('1000');
  typeDelay('');
  expect(applyDelay().disabled).toBe(true);
  // A 0 that the user types is a delay.
  typeDelay('0');
  expect(applyDelay().disabled).toBe(false);
});

it('fr_par_014_the_result_of_a_delay_change_is_correct_for_one_shot', async () => {
  seen.snapshot = { shots: [shot(1)] };
  await open();
  typeDelay('2000');
  await act(async () => applyDelay().click());
  expect(host.querySelector('.calibration-warning')?.textContent).toBe(
    'Shot delay applied. Shots moved: 1. Shots not moved: 0 (no sound or no trace at the new time).',
  );
});

it('fr_data_004_the_files_have_the_shooter_name_of_the_session', async () => {
  // The shooter of a session from another computer is not in the library.
  seen.snapshot = { shots: [shot(1)], shooter_id: 'shooter-7', shooter_name: 'Ana' };
  await open();
  expect(host.querySelector('.history-meta')?.textContent).toContain('Ana');
  expect((seen.exported as { shooterName?: string }).shooterName).toBe('Ana');
});
