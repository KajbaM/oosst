import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import { useRecordedEpisode } from './recordedEpisode';
import { useRecordedShot } from './recordedShot';
import type { Target } from './types';
import { RETRY_MS } from './useLoad';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const file = (path: string) => readFileSync(resolve(import.meta.dirname, path));
const target = JSON.parse(file('../../data/targets/issf_10m_air_pistol.json').toString()) as Target;

let root: Root;
let requests: string[];
let works: boolean;

beforeAll(() => {
  initSync({ module: file('../pkg/oosst_wasm_bg.wasm') });
});

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  vi.useFakeTimers();
  requests = [];
  works = false;
  vi.stubGlobal('fetch', async (url: string) => {
    requests.push(url.split('?')[0].split('/').slice(-2).join('/'));
    return works
      ? Response.json({
          shot: { t_us: 1, x_mm: 0, y_mm: 0 },
          episode: {},
          points: [],
          complete: true,
          metrics: {},
        })
      : Response.json({ error: { message: 'refused' } }, { status: 503 });
  });
  root = createRoot(document.createElement('div'));
});

afterEach(() => {
  act(() => root.unmount());
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const wait = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms));

it('nfr_usa_010_a_recorded_shot_reads_again_after_a_failed_read', async () => {
  let shown: ReturnType<typeof useRecordedShot> | undefined;
  function Probe({ shotNumber }: { shotNumber: number }) {
    shown = useRecordedShot({ sessionId: 'a', shotNumber, target, controlMs: 1000, revision: 0 });
    return null;
  }
  act(() => root.render(<Probe shotNumber={1} />));
  await wait();
  expect(shown?.error).toBe('refused');
  works = true;
  await wait(RETRY_MS);
  expect(shown?.error).toBeNull();
  expect(shown?.shot).not.toBeNull();
  // A good answer ends the reads, and another shot ends the tries of the shot before it.
  await wait(10 * RETRY_MS);
  works = false;
  act(() => root.render(<Probe shotNumber={2} />));
  await wait();
  act(() => root.render(<Probe shotNumber={3} />));
  await wait(RETRY_MS);
  expect(requests).toEqual(['shots/1', 'shots/1', 'shots/2', 'shots/3', 'shots/3']);
});

it('nfr_usa_010_a_recorded_episode_reads_again_after_a_failed_read', async () => {
  let shown: ReturnType<typeof useRecordedEpisode> | undefined;
  function Probe() {
    shown = useRecordedEpisode({ sessionId: 'a', number: 4, target, faces: undefined, revision: 0 });
    return null;
  }
  act(() => root.render(<Probe />));
  await wait();
  expect(shown?.error).toBe('refused');
  works = true;
  await wait(RETRY_MS);
  expect(shown?.error).toBeNull();
  expect(shown?.episode).not.toBeNull();
  await wait(10 * RETRY_MS);
  expect(requests).toEqual(['episodes/4', 'episodes/4']);
});
