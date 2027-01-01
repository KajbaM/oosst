import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import PreviewPage from './PreviewPage';
import { RETRY_MS } from './useLoad';

/** The reads of the preview window (FR-SET-013, NFR-USA-010). */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

let container: HTMLDivElement;
let root: Root;
/** The station refuses the reads of the page. */
let down: boolean;
let streams: number;

const wait = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms));
const image = () => container.querySelector('img');
const alert = () => container.querySelector('[role="alert"]')?.textContent ?? null;

beforeEach(async () => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  vi.useFakeTimers();
  down = true;
  streams = 0;
  vi.stubGlobal('fetch', async (url: string) => {
    if (url.includes('/preview')) {
      streams += 1;
      // The first stream breaks, and the next one has no picture yet.
      return streams === 1
        ? Response.json({ error: { message: 'busy' } }, { status: 503 })
        : new Promise<Response>(() => undefined);
    }
    if (down) return Response.json({ error: { message: 'refused' } }, { status: 503 });
    if (url.endsWith('/settings')) return Response.json({ selected_device_id: 'a', modes: {} });
    return Response.json(url.endsWith('/modes') ? { formats: [] } : null);
  });
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
  act(() => root.render(<PreviewPage />));
  await wait();
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it('nfr_usa_010_the_preview_window_reads_again_after_a_failed_read', async () => {
  expect(alert()).toContain('refused');
  down = false;
  streams = 1;
  await wait(RETRY_MS);
  expect(alert()).toBeNull();
  expect(image()).not.toBeNull();
});

it('fr_set_013_try_again_opens_a_broken_preview_again', async () => {
  down = false;
  await act(async () => container.querySelector('button')!.click());
  await wait();
  expect(streams).toBe(1);
  expect(alert()).toContain('busy');
  await act(async () => container.querySelector('button')!.click());
  await wait();
  expect(streams).toBe(2);
  expect(alert()).toBeNull();
  expect(image()).not.toBeNull();
});
