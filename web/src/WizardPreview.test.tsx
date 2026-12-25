import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import CalibrationWizard from './CalibrationWizard';

/** The camera preview next to the wizard steps (FR-CAL-007, NFR-REL-016). */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const REFUSED = 'Too many camera previews are open. Close one and try again.';
const wizard = { finished: false, current: null, steps: [], base: null, params: null };
/** The preview streams that the wizard asked for. */
let streams: { url: string; signal: AbortSignal | null | undefined; answer: (response: Response) => void }[];
let container: HTMLDivElement;
let root: Root;

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)));
const preview = () => container.querySelector<HTMLImageElement>('.wizard-preview img');

beforeEach(async () => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  streams = [];
  vi.stubGlobal('fetch', (url: string, init: RequestInit) => {
    if (!url.includes('/preview'))
      return Promise.resolve(Response.json({ active: true, target_id: 't', wizard, storage: null }));
    return new Promise<Response>((answer) => streams.push({ url, signal: init.signal, answer }));
  });
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
  act(() => root.render(<CalibrationWizard targetId="t" deviceId="cam/1" onVersion={() => undefined} />));
  await settle();
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

it('fr_cal_007_the_wizard_stops_its_preview_stream_when_it_closes', () => {
  expect(streams.map((stream) => stream.url)).toEqual([
    expect.stringContaining('/api/v1/devices/cameras/cam%2F1/preview'),
  ]);
  expect(streams[0].signal?.aborted).toBe(false);
  act(() => root.render(null));
  expect(streams[0].signal?.aborted).toBe(true);
});

it('fr_cal_007_the_wizard_shows_why_the_preview_has_no_picture', async () => {
  streams[0].answer(new Response(REFUSED, { status: 503 }));
  await settle();
  expect(preview()).toBeNull();
  const alert = container.querySelector('.wizard-preview [role="alert"]');
  expect(alert?.textContent).toContain(REFUSED);
  act(() => alert?.querySelector('button')?.click());
  expect(preview()).not.toBeNull();
  expect(streams).toHaveLength(2);
});
