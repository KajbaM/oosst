import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act, createElement, type ReactNode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import apTarget from '../../oosst-spec/data/targets/issf_10m_air_pistol.json';
import { initSync } from '../pkg/oosst_wasm';
import HistoryView from './HistoryView';
import { adjacentShot } from './shotNumbers';
import { actionFor, defaultBindings } from './shortcuts';
import ShotTable from './ShotTable';
import type { Shot } from './types';

// The views call the shared core through WASM (A2), as in the browser.
beforeAll(() => {
  initSync({ module: readFileSync(resolve(__dirname, '../pkg/oosst_wasm_bg.wasm')) });
});

// The canvas and plot children are out of scope: jsdom has no canvas.
// The target stub shows the controls that History puts next to the replay transport.
vi.mock('./TargetView', () => ({
  default: ({ replayNavigation }: { replayNavigation?: ReactNode }) =>
    createElement('div', { 'data-testid': 'target' }, replayNavigation),
}));
vi.mock('./AnalysisGraphs', () => ({ default: () => null }));
vi.mock('./SessionStats', () => ({ default: () => null }));
vi.mock('./AnalysisCharts', () => ({ default: () => null }));
vi.mock('./ScopeGraphs', () => ({ default: () => null }));
vi.mock('./ProgressPanel', () => ({ default: () => null }));
vi.mock('./SessionCompare', () => ({ default: () => null }));
vi.mock('./SessionExport', () => ({ default: () => null }));
vi.mock('./SessionImport', () => ({ default: () => null }));
vi.mock('./AnalysisOptions', () => ({ default: () => null }));

/** Records 1 to 4 at 5 s steps; record 3 is deleted. Record 1 is at (3, 3) mm. */
function shots(): Shot[] {
  return [1, 2, 3, 4].map((number) => ({
    id: number - 1,
    number,
    t_us: number * 5_000_000,
    x_mm: number === 1 ? 3 : 0.5,
    y_mm: number === 1 ? 3 : -0.5,
    score_int: 10,
    score_tenths: 100 + number,
    inner_ten: number === 2,
    kind: 'practice',
    status: number === 3 ? 'deleted' : 'valid',
    display_number: number === 3 ? null : number === 4 ? 3 : number,
    series_index: 1,
    run: 0,
  }));
}

const analysis = {
  r50_mm: null,
  sd_x_mm: null,
  sd_y_mm: null,
  sd_radial_mm: null,
  score_sd_tenths: null,
  shots: 3,
  total_int: 30,
  total_tenths: 307,
  average_tenths: 102,
  inner_tens: 1,
  mpi_x_mm: null,
  mpi_y_mm: null,
  extreme_spread_mm: null,
  mean_radius_mm: null,
  series_tenths: [307],
};

vi.mock('./api', () => ({
  errorMessage: (reason: unknown) => String(reason),
  requestJson: (path: string) => {
    if (path === '/api/v1/history/sessions')
      return Promise.resolve([
        {
          id: 'fixture',
          title: 'Fixture',
          target_id: 'issf_10m_air_pistol',
          input_mode: 'simulator',
          status: 'ended',
          elapsed_us: 30_000_000,
          started_utc: '2026-11-11T10:00:00Z',
          updated_utc: '2026-11-11T10:00:30Z',
          analysis,
        },
      ]);
    if (path === '/api/v1/history/sessions/fixture')
      return Promise.resolve({
        snapshot: {
          session_id: 'fixture',
          status: 'ended',
          title: 'Fixture',
          target_id: 'issf_10m_air_pistol',
          input_mode: 'simulator',
          elapsed_us: 30_000_000,
          shots: shots(),
        },
        target: apTarget,
        analysis,
        started_utc: '2026-11-11T10:00:00Z',
        updated_utc: '2026-11-11T10:00:30Z',
        timing: {
          duration_s: 15,
          average_interval_s: null,
          interval_sd_s: null,
          interval_stability_pct: null,
          intervals_s: [],
        },
      });
    if (path.includes('/metrics')) return Promise.resolve({ control_ms: 1000, definitions: [], rows: [] });
    // The trace of a shot never arrives: the target is a stub.
    return new Promise(() => {});
  },
}));

describe('FR-REP-009 FR-REP-002 History shot table', () => {
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
    localStorage.clear();
    host = document.createElement('div');
    document.body.append(host);
    root = createRoot(host);
  });

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
  });

  async function renderHistory() {
    await act(async () => {
      root.render(createElement(HistoryView, { initialSessionId: 'fixture', initialShotNumber: 2 }));
    });
    // Load the session list, the detail and the metric rows.
    for (let step = 0; step < 5; step += 1) await act(async () => Promise.resolve());
    const table = host.querySelector('table[aria-label="Shot list"]');
    expect(table).not.toBeNull();
    return table as HTMLTableElement;
  }

  const headers = (scope: ParentNode) =>
    [...scope.querySelectorAll('thead th[data-column]')].map((th) => th.getAttribute('data-column'));
  const directionOf = (scope: ParentNode, number: number) =>
    scope.querySelector(`tr[data-number="${number}"] td[data-column="d"]`)?.textContent;

  it('fr_rep_009_history_and_live_use_the_same_columns', async () => {
    const live = document.createElement('div');
    document.body.append(live);
    const liveRoot = createRoot(live);
    act(() => {
      liveRoot.render(
        createElement(ShotTable, {
          shots: shots(),
          metrics: null,
          running: false,
          mode: 'decimal',
          onReplay: () => {},
          onEdit: () => {},
        }),
      );
    });
    const table = await renderHistory();
    expect(headers(table)).toEqual(headers(live));
    expect(headers(table)).toContain('d');
    // The shot at (3, 3) mm shows the up-right arrow in both tables.
    expect(directionOf(live, 1)).toBe('↗');
    expect(directionOf(table, 1)).toBe('↗');
    // History is read-only: Replay, but no Delete or Restore.
    expect(table.querySelector('button[aria-label="Replay shot 1"]')).not.toBeNull();
    expect(table.querySelector('button[aria-label^="Delete"], button[aria-label^="Restore"]')).toBeNull();
    // The selected shot has the row highlight.
    expect(table.querySelector('tr.selected')?.getAttribute('data-number')).toBe('2');
    act(() => liveRoot.unmount());
    live.remove();
  });

  it('fr_rep_009_history_offers_the_time_and_inner_ten_columns', async () => {
    localStorage.setItem('oosst.v1.view.live.columns', JSON.stringify(['no', 't', 'ten']));
    const table = await renderHistory();
    expect(headers(table)).toEqual(['no', 't', 'ten']);
    const cells = (number: number) =>
      [...table.querySelectorAll(`tr[data-number="${number}"] td[data-column]`)].map((td) => td.textContent);
    expect(cells(2)).toEqual(['02', '10.00', 'X']);
    expect(cells(1)).toEqual(['01', '5.00', '--']);
  });

  it('fr_rep_002_next_and_previous_shot_skip_deleted_shots', async () => {
    const table = await renderHistory();
    const button = (name: string) => host.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`);
    const selected = () => table.querySelector('tr.selected')?.getAttribute('data-number');
    expect(selected()).toBe('2');
    // Record 3 is deleted: Next goes to record 4, the last valid shot.
    act(() => button('Next shot')?.click());
    expect(selected()).toBe('4');
    expect(button('Next shot')?.disabled).toBe(true);
    act(() => button('Previous shot')?.click());
    expect(selected()).toBe('2');
    act(() => button('Previous shot')?.click());
    expect(selected()).toBe('1');
    expect(button('Previous shot')?.disabled).toBe(true);
  });
});

describe('FR-REP-002 navigation order', () => {
  it('fr_rep_002_navigation_follows_time_order_of_valid_shots', () => {
    // Records out of time order: the time order is 2, 1, 4 (3 is deleted).
    const list = shots().map((shot) => (shot.number === 2 ? { ...shot, t_us: 1_000_000 } : shot));
    expect(adjacentShot(list, 2, 1)).toBe(1);
    expect(adjacentShot(list, 1, 1)).toBe(4);
    expect(adjacentShot(list, 4, 1)).toBeNull();
    expect(adjacentShot(list, 4, -1)).toBe(1);
    expect(adjacentShot(list, 2, -1)).toBeNull();
    // From a deleted row, the order uses the time of that row.
    expect(adjacentShot(list, 3, 1)).toBe(4);
    expect(adjacentShot(list, 3, -1)).toBe(1);
    // From the shot group, Next opens the first shot.
    expect(adjacentShot(list, null, 1)).toBe(2);
    expect(adjacentShot(list, null, -1)).toBeNull();
  });

  it('fr_rep_002_page_keys_select_the_previous_and_next_shot', () => {
    const bindings = defaultBindings();
    expect(actionFor(bindings, 'PageUp')).toBe('previous_shot');
    expect(actionFor(bindings, 'PageDown')).toBe('next_shot');
  });
});
