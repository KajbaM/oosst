import { useState } from 'react';

/**
 * The time of the replay playhead (absolute µs, or `null` with the complete
 * trace). It changes in each frame of a replay, so it is not a state: a
 * change goes only to the listeners that draw the playhead, and the page
 * around them does not render (NFR-PERF-015).
 */
export interface Playhead {
  get: () => number | null;
  set: (at: number | null) => void;
  /** Calls `listener` at each change. Returns the function that ends this. */
  subscribe: (listener: () => void) => () => void;
}

export function createPlayhead(): Playhead {
  let time: number | null = null;
  const listeners = new Set<() => void>();
  return {
    get: () => time,
    set: (at) => {
      if (at === time) return;
      time = at;
      for (const listener of listeners) listener();
    },
    subscribe: (listener) => {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
  };
}

/** One playhead for the life of a component. */
export function usePlayhead(): Playhead {
  return useState(createPlayhead)[0];
}
