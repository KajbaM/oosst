import { useSyncExternalStore } from 'react';

const PERIOD_MS = 1000;
const listeners = new Set<() => void>();
let now = Date.now();
let timer: ReturnType<typeof setInterval> | null = null;

function tick() {
  now = Date.now();
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  if (timer === null) {
    timer = setInterval(tick, PERIOD_MS);
    tick();
  }
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0 && timer !== null) {
      clearInterval(timer);
      timer = null;
    }
  };
}

/**
 * The wall-clock time in ms, one step each second. All users share one
 * timer. A value that gets old (a warning, the last `perf` message) then
 * changes also when the station sends nothing.
 */
export function useNow(): number {
  return useSyncExternalStore(subscribe, () => now);
}
