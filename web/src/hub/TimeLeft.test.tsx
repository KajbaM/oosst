// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { TimerView } from '../types';
import TimeLeft from './TimeLeft';

const view = (overrides: Partial<TimerView>): TimerView => ({
  status: 'running',
  label: 'Match',
  elapsed_us: 0,
  remaining_us: 60_000_000,
  timer_running: true,
  active_us: 0,
  preview: false,
  sighter: false,
  ...overrides,
});

describe('FR-HUB-013 time left on a lane tile', () => {
  let host: HTMLElement;
  let root: Root;
  beforeEach(() => {
    vi.useFakeTimers();
    host = document.createElement('div');
    root = createRoot(host);
  });
  afterEach(() => {
    act(() => root.unmount());
    vi.useRealTimers();
  });
  const show = (timer: TimerView | null, paused = false) =>
    act(() =>
      root.render(<TimeLeft timer={{ view: timer, receivedMs: performance.now() }} paused={paused} />),
    );
  const wait = (ms: number) => act(() => vi.advanceTimersByTime(ms));

  it('counts down between two messages of the station', () => {
    show(view({}));
    expect(host.textContent).toBe('01:00');
    wait(2_000);
    expect(host.textContent).toBe('00:58');
  });

  it('shows the pause, and the time stands while the timer is stopped', () => {
    show(view({ timer_running: false }), true);
    wait(2_000);
    expect(host.textContent).toBe('01:00Session paused');
  });

  it('shows the window of a series', () => {
    show(view({ window: { series_index: 0, cycle: 0, open: true, remaining_us: 3_000_000 } }));
    expect(host.textContent).toBe('01:00Window open · 03.0');
  });

  it('shows a dash without a time limit and without a session', () => {
    show(view({ remaining_us: null }));
    expect(host.textContent).toBe('–');
    show(null);
    expect(host.textContent).toBe('–');
  });
});
