import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createTraceRefresh } from './traceRefresh';

// A frame queue that the test runs by hand.
function frames() {
  const queue = new Map<number, () => void>();
  let next = 1;
  return {
    requestFrame: (callback: () => void) => {
      const handle = next++;
      queue.set(handle, callback);
      return handle;
    },
    cancelFrame: (handle: number) => {
      queue.delete(handle);
    },
    run: () => {
      const due = [...queue.values()];
      queue.clear();
      due.forEach((callback) => callback());
    },
    size: () => queue.size,
  };
}

describe('NFR-PERF-005 live trace refresh', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it('computes once per animation frame while the live trace is visible', () => {
    const frame = frames();
    const compute = vi.fn();
    const refresh = createTraceRefresh({ compute, visible: true, backgroundMs: 1000, ...frame });
    for (let i = 0; i < 10; i++) refresh.request();
    expect(frame.size()).toBe(1);
    frame.run();
    expect(compute).toHaveBeenCalledTimes(1);
    refresh.request();
    frame.run();
    expect(compute).toHaveBeenCalledTimes(2);
  });

  it('computes at most once per background interval in a view without the live trace', () => {
    const frame = frames();
    const compute = vi.fn();
    const refresh = createTraceRefresh({ compute, visible: false, backgroundMs: 1000, ...frame });
    // 100 aim events per second for 3 s.
    for (let step = 0; step < 300; step++) {
      refresh.request();
      vi.advanceTimersByTime(10);
      frame.run();
    }
    expect(compute.mock.calls.length).toBeGreaterThanOrEqual(2);
    expect(compute.mock.calls.length).toBeLessThanOrEqual(3);
  });

  it('computes on the next frame when the live trace becomes visible', () => {
    const frame = frames();
    const compute = vi.fn();
    const refresh = createTraceRefresh({ compute, visible: false, backgroundMs: 1000, ...frame });
    refresh.request();
    refresh.setVisible(true);
    frame.run();
    expect(compute).toHaveBeenCalledTimes(1);
    // The background timer of the hidden view does not compute again.
    vi.advanceTimersByTime(1000);
    frame.run();
    expect(compute).toHaveBeenCalledTimes(1);
  });

  it('computes nothing after dispose', () => {
    const frame = frames();
    const compute = vi.fn();
    const refresh = createTraceRefresh({ compute, visible: false, backgroundMs: 1000, ...frame });
    refresh.request();
    refresh.dispose();
    vi.advanceTimersByTime(2000);
    frame.run();
    refresh.request();
    refresh.setVisible(true);
    frame.run();
    expect(compute).not.toHaveBeenCalled();
  });
});
