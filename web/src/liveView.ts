import { useSyncExternalStore } from 'react';
import type { LiveMetrics, TraceState } from './types';

/** The live trace of one animation frame, from the core. */
export interface LiveView {
  trace: TraceState;
  live: LiveMetrics | null;
  /** `LiveTrace.live_graph`: time, distance, speed and break of each sample. */
  graph: Float64Array;
}

let current: LiveView | null = null;
const listeners = new Set<() => void>();
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
};

/**
 * Store of the live trace view (NFR-PERF-015). It changes with each drawn
 * frame. Only the components that show the trace subscribe, so a frame does
 * not render the complete page again.
 */
export const liveView = {
  set(view: LiveView | null): void {
    current = view;
    for (const listener of listeners) listener();
  },
  get: (): LiveView | null => current,
  subscribe,
};

/** The live view of the newest frame. */
export function useLiveView(): LiveView | null {
  return useSyncExternalStore(subscribe, liveView.get);
}

/** The sample count of the live trace. */
export function useTracePoints(): number {
  return useSyncExternalStore(subscribe, () => current?.trace.points ?? 0);
}

/** The numbers of one sample in `LiveTrace.live_graph`. */
export const GRAPH_STRIDE = 4;

/** The series of `LiveTrace.live_graph`; a path break makes a gap. */
export function graphSeries(graph: Float64Array): [number[], (number | null)[], (number | null)[]] {
  const x: number[] = [];
  const distance: (number | null)[] = [];
  const speed: (number | null)[] = [];
  for (let at = 0; at < graph.length; at += GRAPH_STRIDE) {
    if (at > 0 && graph[at + 3] === 1) {
      x.push(graph[at]);
      distance.push(null);
      speed.push(null);
    }
    x.push(graph[at]);
    distance.push(graph[at + 1]);
    speed.push(Number.isNaN(graph[at + 2]) ? null : graph[at + 2]);
  }
  return [x, distance, speed];
}
