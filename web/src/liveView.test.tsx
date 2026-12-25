import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { graphSeries, liveView, useLiveView, useTracePoints } from './liveView';
import type { TraceState } from './types';

const frame = (points: number) => ({
  trace: { points } as TraceState,
  live: null,
  graph: new Float64Array(0),
});

describe('NFR-PERF-015 store of the live trace', () => {
  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  });
  afterEach(() => act(() => liveView.set(null)));

  it('nfr_perf_015_a_frame_renders_only_the_parts_that_show_the_trace', () => {
    const renders = { page: 0, trace: 0 };
    const Points = () => <b>{useTracePoints()}</b>;
    const Trace = () => {
      renders.trace += 1;
      return <i>{useLiveView()?.trace.points ?? 'none'}</i>;
    };
    const Page = () => {
      renders.page += 1;
      return (
        <div>
          <Points />
          <Trace />
        </div>
      );
    };
    const container = document.createElement('div');
    const root = createRoot(container);
    act(() => root.render(<Page />));
    expect(container.textContent).toBe('0none');
    act(() => liveView.set(frame(5)));
    act(() => liveView.set(frame(6)));
    expect(container.textContent).toBe('66');
    expect(renders).toEqual({ page: 1, trace: 3 });
    act(() => root.unmount());
  });

  it('fr_coach_003_the_graph_has_a_gap_at_a_break_and_no_speed_without_a_sample', () => {
    const graph = Float64Array.of(-2, 1, NaN, 1, -1, 2, 30, 0, 0, 3, 40, 1);
    expect(graphSeries(graph)).toEqual([
      [-2, -1, 0, 0],
      [1, 2, null, 3],
      [null, 30, null, 40],
    ]);
  });
});
