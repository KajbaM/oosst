import { act, useLayoutEffect, useState } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useD1Threshold, type D1Threshold } from './useD1Threshold';

/** The threshold of the Detection page (FR-SET-004). */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

let root: Root;
let shown: D1Threshold | null;
let change: (patch: Partial<D1Threshold>, delayMs?: number) => void;
let error: string;
/** The answers that the changes wait for, in their sequence: true is a good one. */
let answers: ((works: boolean) => void)[];
/** The threshold that the station has. */
let station: D1Threshold;

function Page({ generation = 0 }: { generation?: number }) {
  const [stored, setStored] = useState<D1Threshold>({ threshold: 80, threshold_mode: 'fixed' });
  const [threshold, onThreshold] = useD1Threshold(
    stored,
    generation,
    (document) => setStored(document.settings.d1),
    (text) => (error = text),
  );
  useLayoutEffect(() => {
    shown = threshold;
    change = onThreshold;
  });
  return null;
}
const wait = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms));
const answer = async (works: boolean) => {
  answers.shift()!(works);
  await wait();
};

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  vi.useFakeTimers();
  answers = [];
  error = '';
  station = { threshold: 80, threshold_mode: 'fixed' };
  vi.stubGlobal('fetch', async (_path: string, init: RequestInit) => {
    const works = await new Promise<boolean>((done) => answers.push(done));
    const patch = JSON.parse(String(init.body)) as { d1: Partial<D1Threshold> };
    if (works) station = { ...station, ...patch.d1 };
    return Response.json(works ? { settings: { d1: station } } : { error: { message: 'refused' } }, {
      status: works ? 200 : 503,
    });
  });
  root = createRoot(document.createElement('div'));
  act(() => root.render(<Page />));
});

afterEach(() => {
  act(() => root.unmount());
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it('fr_set_004_a_refused_threshold_goes_back_to_the_value_of_the_station', async () => {
  act(() => change({ threshold: 90 }, 250));
  await wait(250);
  await answer(true);
  expect(shown?.threshold).toBe(90);
  act(() => change({ threshold: 120 }, 250));
  expect(shown?.threshold).toBe(120);
  await wait(250);
  await answer(false);
  expect(error).toBe('refused');
  expect(shown).toEqual({ threshold: 90, threshold_mode: 'fixed' });
  act(() => change({ threshold_mode: 'otsu' }));
  await wait();
  await answer(true);
  expect(error).toBe('');
});

it('fr_set_004_a_refused_threshold_does_not_replace_a_newer_choice', async () => {
  act(() => change({ threshold: 90 }));
  await wait();
  act(() => change({ threshold: 100 }));
  await answer(false);
  expect(shown?.threshold).toBe(100);
  await answer(true);
  expect(shown?.threshold).toBe(100);
});

it('fr_pro_002_the_answer_for_a_former_profile_does_not_count', async () => {
  act(() => change({ threshold: 90 }));
  await wait();
  act(() => root.render(<Page generation={1} />));
  await answer(true);
  expect(shown).toEqual({ threshold: 80, threshold_mode: 'fixed' });
});
