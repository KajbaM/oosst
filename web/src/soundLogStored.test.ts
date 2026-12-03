import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { STORED_READ_DELAYS_MS, useSoundLog, type SoundLog, type SoundLogUpdate } from './soundLog';
import type { SoundEvent } from './types';

// The stored row of the last decision is written with the next periodic
// save, so the first read after a page load can miss it (E2E-14).
const reads: string[] = [];
let rows: unknown[] = [];
vi.mock('./api', () => ({
  requestJson: (path: string) => {
    reads.push(path);
    return Promise.resolve(rows);
  },
}));

const event: SoundEvent = {
  id: 4,
  t_us: 2_000_000,
  accepted: false,
  reason: 'handling_noise',
  features: { peak_db: -20 },
} as unknown as SoundEvent;

const storedRow = {
  number: 4,
  detail: { t_us: 2_000_000 },
  features: { envelope: { rate_hz: 500, t0_us: 0, values: [1, 2, 3] } },
};

describe('FR-SHOT-010 E2E-14 stored envelopes after a page load', () => {
  let host: HTMLDivElement;
  let root: Root;
  let log: SoundLog | null = null;
  let receive: ((update: SoundLogUpdate) => void) | null = null;

  function Probe() {
    const result = useSoundLog('live', 0);
    log = result.log;
    receive = result.receive;
    return null;
  }

  beforeEach(() => {
    (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
    vi.useFakeTimers();
    reads.length = 0;
    rows = [];
    host = document.createElement('div');
    root = createRoot(host);
  });

  afterEach(() => {
    act(() => root.unmount());
    vi.useRealTimers();
  });

  it('reads the stored rows again, so a row that is stored later gives its envelope', async () => {
    await act(async () => {
      root.render(createElement(Probe));
      await Promise.resolve();
    });
    act(() => receive?.({ snapshot: { session_id: 'live', sound_events: [event] } }));
    expect(reads).toHaveLength(1);
    expect(log?.events[0].envelope).toBeNull();
    // The station stores the row after the first read.
    rows = [storedRow];
    for (const delay of STORED_READ_DELAYS_MS) {
      await act(async () => {
        await vi.advanceTimersByTimeAsync(delay);
      });
    }
    expect(reads).toHaveLength(1 + STORED_READ_DELAYS_MS.length);
    expect(log?.events[0].envelope?.values).toEqual([1, 2, 3]);
  });

  it('stops reading when the hook unmounts', async () => {
    await act(async () => {
      root.render(createElement(Probe));
      await Promise.resolve();
    });
    act(() => root.unmount());
    root = createRoot(host);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10_000);
    });
    expect(reads).toHaveLength(1);
  });
});
