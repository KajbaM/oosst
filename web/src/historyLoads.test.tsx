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
    static paths = {};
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

async function open(station: Station, runningSessionId: string | null = null) {
  vi.stubGlobal('fetch', async (url: string) => {
    const path = url.split('?')[0];
    requests.push(path);
    const answer = await station(path);
    return answer === undefined
      ? Response.json({ error: { message: `refused ${path.split('/').at(-1)}` } }, { status: 500 })
      : Response.json(answer);
  });
  show(runningSessionId);
  await wait();
}

const show = (
  runningSessionId: string | null,
  discardedSessionId: string | null = null,
  libraryChanges = 0,
) =>
  act(() =>
    root.render(
      <HistoryView
        initialSessionId={null}
        initialShotNumber={null}
        runningSessionId={runningSessionId}
        discardedSessionId={discardedSessionId}
        libraryChanges={libraryChanges}
      />,
    ),
  );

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

  it('fr_rep_001_a_session_that_waits_for_start_follows_the_start', async () => {
    let status = 'created';
    await open((path) => {
      const answer = library(path);
      if (!path.endsWith('/sessions/a')) return answer;
      const { snapshot, ...rest } = detail('a');
      return {
        ...rest,
        snapshot: { ...snapshot, status, shots: status === 'created' ? [] : snapshot.shots },
      };
    });
    expect(container.querySelector('tr[data-number="2"]')).toBeNull();
    // The station runs the session, and the library has the start later.
    show('a');
    await wait();
    status = 'running';
    await wait(1100);
    expect(container.querySelector('tr[data-number="2"]')).not.toBeNull();
  });

  it('fr_rep_005_a_new_episode_of_a_running_session_shows', async () => {
    let status = 'running';
    const episode = (number: number) => ({
      id: `e${number}`,
      number,
      kind: 'non_shot',
      stored: true,
      t_start_us: number * 1_000_000,
      t_end_us: number * 1_000_000 + 500_000,
      metrics: { duration_s: 0.5, control_ms: 1000, last: {}, steadiest: null, whole: {} },
    });
    let episodes = [episode(0)];
    const rows = () => container.querySelectorAll('.episode-list tbody tr').length;
    await open((path) => {
      if (path.endsWith('/episodes')) return episodes;
      // No shot is selected, so only the time and the status can read the list again.
      const answer = detail('a');
      if (path.endsWith('/sessions/a'))
        return { ...answer, snapshot: { ...answer.snapshot, status, shots: [] } };
      return library(path);
    }, 'a');
    expect(rows()).toBe(1);
    episodes = [episode(0), episode(1)];
    await wait(5300);
    expect(rows()).toBe(2);
    // The end of the session stores its last episode.
    episodes = [episode(0), episode(1), episode(2)];
    status = 'ended';
    await wait(1300);
    expect(rows()).toBe(3);
  }, 15_000);

  it('fr_rep_001_a_refresh_reads_each_part_of_the_open_session', async () => {
    localStorage.setItem('oosst.v1.view.history.overlay_mode', 'all');
    await open(library);
    const reads = () =>
      ['', '/metrics', '/traces', '/shots/2'].map((part) => count(`/api/v1/history/sessions/a${part}`));
    const episodes = () => count('/api/v1/sessions/a/episodes');
    // The overlay and the scope graphs read the traces.
    expect([...reads(), episodes()]).toEqual([1, 1, 2, 1, 1]);
    click('Refresh');
    await wait();
    expect([...reads(), episodes()]).toEqual([2, 2, 4, 2, 2]);
  });

  it('fr_hist_001_a_discard_and_its_undo_change_the_list_of_an_open_page', async () => {
    let stored = [session('a'), session('b')];
    await open((path) => (path === '/api/v1/history/sessions' ? stored : library(path)));
    const listed = () => container.querySelector('.history-library')?.textContent;
    expect(listed()).toContain('Session a');
    // The live session ended before, so no session runs at the discard.
    stored = [session('b')];
    show(null, 'a');
    await wait();
    expect(listed()).not.toContain('Session a');
    stored = [session('a'), session('b')];
    show(null);
    await wait();
    expect(listed()).toContain('Session a');
  });

  it('fr_hist_001_a_discarded_session_does_not_stay_open', async () => {
    let stored = [session('a'), session('b')];
    await open((path) => (path === '/api/v1/history/sessions' ? stored : library(path)), 'a');
    const title = () => container.querySelector('.history-library [aria-pressed="true"]')?.textContent;
    expect(title()).toContain('Session a');
    // Another client discards the session.
    stored = [session('b')];
    show(null, 'a');
    await wait();
    expect(title()).toContain('Session b');
    expect(count('/api/v1/history/sessions/b')).toBe(1);
    // The undo time ends. Nothing brings the session back.
    show(null);
    await wait();
    expect(title()).toContain('Session b');
  });

  it('fr_hist_001_a_change_of_another_client_shows_without_a_refresh', async () => {
    let stored = [session('a'), session('b')];
    let title = 'Session a';
    await open((path) => {
      if (path === '/api/v1/history/sessions') return stored;
      const answer = library(path);
      if (path !== '/api/v1/history/sessions/a') return answer;
      const shown = detail('a');
      return stored.some((item) => item.id === 'a')
        ? { ...shown, snapshot: { ...shown.snapshot, title } }
        : undefined;
    });
    const heading = () => container.querySelector('h2')?.textContent;
    const listed = () => container.querySelector('.history-library')?.textContent;
    const pressed = () => container.querySelector('.history-library [aria-pressed="true"]')?.textContent;
    expect(container.textContent).toContain('Session a');
    // Another client gives the open session another title.
    title = 'Evening';
    show(null, null, 1);
    await wait();
    expect(container.textContent, `${heading()}`).toContain('Evening');
    // It deletes another session: the open session stays.
    stored = [session('a')];
    show(null, null, 2);
    await wait();
    expect(listed()).not.toContain('Session b');
    expect(pressed()).toContain('Session a');
    // It deletes the open session: the view opens the newest session.
    stored = [session('b')];
    show(null, null, 3);
    await wait();
    expect(pressed()).toContain('Session b');
    expect(alerts()).not.toContain('refused a');
  });

  it('fr_hist_002_a_refresh_reads_the_progress_again', async () => {
    localStorage.setItem('oosst.v1.view.history.tab', 'progress');
    await open((path) => (path.endsWith('/history/progress') ? [] : library(path)));
    expect(count('/api/v1/history/progress')).toBe(1);
    click('Refresh');
    await wait();
    expect(count('/api/v1/history/progress')).toBe(2);
  });

  it('fr_rep_008_a_failed_undo_keeps_the_undo_control', async () => {
    let works = false;
    let deleted = false;
    await open((path) => {
      if (path.endsWith('/sessions/a/restore')) {
        deleted = !works;
        return works ? {} : undefined;
      }
      if (path === '/api/v1/history/sessions' && deleted) return [session('b')];
      return library(path);
    });
    // The `DELETE` request has the path of the session, and the answer needs `undo_ms`.
    const read = globalThis.fetch;
    vi.stubGlobal('fetch', async (url: string, init?: RequestInit) => {
      if (init?.method !== 'DELETE') return read(url, init);
      deleted = true;
      return Response.json({ id: 'a', undo_ms: 30_000 });
    });
    click('Delete');
    const dialog = container.querySelector<HTMLFormElement>('form.session-dialog')!;
    act(() => dialog.querySelector<HTMLButtonElement>('button[type="submit"]')!.click());
    await wait();
    click('Undo');
    await wait();
    expect(alerts()).toEqual(['refused restore']);
    works = true;
    click('Undo');
    await wait();
    expect(alerts()).not.toContain('refused restore');
    expect(container.querySelector('.discard-toast')).toBeNull();
    expect(container.querySelector('.history-session-heading h2')?.textContent).toBe('Session a');
  });

  it('fr_rep_008_a_late_delete_keeps_the_session_that_the_user_opened_next', async () => {
    await open(library);
    const read = globalThis.fetch;
    let answer: () => void = () => undefined;
    vi.stubGlobal('fetch', async (url: string, init?: RequestInit) => {
      if (init?.method !== 'DELETE') return read(url, init);
      await new Promise<void>((done) => (answer = done));
      return Response.json({ id: 'a', undo_ms: 30_000 });
    });
    click('Delete');
    const dialog = container.querySelector<HTMLFormElement>('form.session-dialog')!;
    act(() => dialog.querySelector<HTMLButtonElement>('button[type="submit"]')!.click());
    click('Cancel');
    click('Session b');
    await wait();
    const heading = () => container.querySelector('.history-session-heading h2')?.textContent;
    expect(heading()).toBe('Session b');
    answer();
    await wait();
    expect(heading()).toBe('Session b');
    // The station deleted the other session, so the page tells it and offers undo.
    expect(container.querySelector('.discard-toast')?.textContent).toContain('Session a');
    expect(container.querySelector('.history-library')?.textContent).not.toContain('Session a');
  });

  it('fr_par_005_the_scope_graphs_use_the_shots_of_one_face', async () => {
    const face = (id: string) => ({
      target_id: id,
      target: JSON.parse(readFileSync(resolve(here, `../../data/targets/${id}.json`), 'utf8')) as object,
      projectile_mm: 5.6,
    });
    const [precision, rapid] = ['issf_25m_precision_pistol', 'issf_25m_rapid_fire_pistol'];
    await open((path) => {
      if (!path.endsWith('/sessions/a')) return library(path);
      const answer = detail('a');
      return {
        ...answer,
        target: face(precision).target,
        snapshot: {
          ...answer.snapshot,
          faces: [face(precision), face(rapid)],
          shots: [
            { ...shot(1), target_id: precision },
            { ...shot(2), target_id: rapid },
            { ...shot(3), target_id: rapid },
          ],
        },
      };
    });
    const graphs = () => container.querySelector('.scope-graphs')!;
    const tab = [...graphs().querySelectorAll('button')].find((item) => item.textContent === 'Probability')!;
    act(() => tab.click());
    // The last shot is on the second face: two shots of 10 points.
    expect(graphs().textContent).toMatch(/Only the shots on .*[Rr]apid/);
    expect(graphs().textContent).toContain('20.0');
    act(() => container.querySelector<HTMLElement>('tr[data-number="1"] button')?.click());
    await wait();
    expect(graphs().textContent).toMatch(/Only the shots on .*[Pp]recision/);
    expect(graphs().textContent).toContain('10.0');
  });

  it('fr_data_005_an_import_shows_the_session_also_from_the_progress_tab', async () => {
    localStorage.setItem('oosst.v1.view.history.tab', 'progress');
    await open((path) => {
      if (path.endsWith('/history/import')) return { status: 'imported', id: 'b' };
      return path.endsWith('/history/progress') ? [] : library(path);
    });
    const input = container.querySelector<HTMLInputElement>('.session-import input')!;
    Object.defineProperty(input, 'files', { value: [new File(['SQLite format 3\0'], 'b.oosst')] });
    act(() => void input.dispatchEvent(new Event('change', { bubbles: true })));
    await wait();
    expect(container.querySelector<HTMLElement>('#history-panel-sessions')?.hidden).toBe(false);
    expect(container.querySelector('.history-session-heading h2')?.textContent).toBe('Session b');
  });

  it('fr_rep_013_the_list_shows_and_finds_the_name_of_the_target', async () => {
    const list = [
      { ...session('a'), target_id: 'custom_0193a', target_name: 'Club 25 m' },
      { ...session('b'), target_name: null, status: 'recovered' },
    ];
    await open((path) => (path === '/api/v1/history/sessions' ? list : library(path)));
    const text = () => container.querySelector('.history-library')?.textContent ?? '';
    expect(text()).toContain('Club 25 m · camera');
    expect(text()).not.toContain('custom');
    expect(text()).toContain('issf 10m air pistol · camera');
    expect(text()).toContain('recovered');
    const search = container.querySelector<HTMLInputElement>('input[type="search"]')!;
    const enter = (value: string) => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(search, value);
      act(() => void search.dispatchEvent(new Event('input', { bubbles: true })));
    };
    enter('club 25');
    expect(text()).toContain('Session a');
    expect(text()).not.toContain('Session b');
    enter('air pistol');
    expect(text()).toContain('Session b');
    expect(text()).not.toContain('Session a');
  });
});
