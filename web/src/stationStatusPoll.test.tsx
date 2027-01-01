import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { resetAppSettings } from './appSettings';
import { t } from './i18n';
import { POLL_MS, useStationStatus, type StationStatus } from './stationStatus';

vi.mock('../pkg/oosst_wasm', () => ({ core_version: () => '0.1.0' }));

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

let root: Root;
let renders: StationStatus[];
let requests: string[];
/** The station gives no answer to a request for these paths. */
let silent: string[];

const wait = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms));
const count = (path: string) => requests.filter((url) => url === path).length;

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  vi.useFakeTimers();
  requests = [];
  renders = [];
  vi.stubGlobal('fetch', (url: string, init?: RequestInit) => {
    requests.push(url);
    if (!silent.includes(url))
      return Promise.resolve(
        Response.json({ settings: {}, generated_unix_ms: Date.now(), session: {}, camera: {} }),
      );
    return new Promise<Response>((_, refuse) =>
      init?.signal?.addEventListener('abort', () => refuse(init.signal?.reason)),
    );
  });
  root = createRoot(document.createElement('div'));
});

afterEach(() => {
  act(() => root.unmount());
  vi.useRealTimers();
  vi.unstubAllGlobals();
  resetAppSettings();
});

function Probe() {
  renders.push(useStationStatus());
  return null;
}

it.each([['/api/v1/diagnostics'], ['/api/v1/settings'], ['/api/v1/settings/app']])(
  'nfr_usa_009_the_status_poll_goes_on_without_an_answer_of_%s',
  async (path) => {
    silent = [path];
    act(() => root.render(<Probe />));
    await wait(30_000);
    expect(renders.at(-1)?.pollError).toBe(path === '/api/v1/diagnostics' ? t('station.noAnswer') : null);
    silent = [];
    // The settings have a read in each fifth poll.
    await wait(6 * POLL_MS);
    expect(count(path)).toBeGreaterThan(1);
    expect(renders.at(-1)?.pollError).toBeNull();
    expect(renders.at(-1)?.doc).not.toBeNull();
    expect(renders.at(-1)?.settings).not.toBeNull();
  },
);
