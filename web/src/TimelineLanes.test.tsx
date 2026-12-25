import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Lane } from './laneData';
import { createPlayhead } from './playhead';
import TimelineLanes from './TimelineLanes';

/** The playhead of the History lanes (change `replay-frame-cost`). */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

interface Options {
  hooks: { draw: ((plot: unknown) => void)[] };
}

/** The charts that the lanes made. 100 px stand for 1 s, and 0 px for -2 s. */
const plots = vi.hoisted(() => [] as { over: HTMLElement; draws: number; draw: () => void }[]);
vi.mock('../pkg/oosst_wasm', () => ({}));
vi.mock('uplot', () => ({
  default: class {
    over = document.createElement('div');
    ctx = new Proxy({}, { get: () => () => undefined, set: () => true });
    bbox = { left: 0, top: 0, width: 300, height: 100 };
    draws = 0;
    options: Options;
    constructor(options: Options, _data: unknown, host: HTMLElement) {
      this.options = options;
      Object.defineProperty(this.over, 'clientWidth', { value: 300 });
      host.append(this.over);
      plots.push(this);
      this.draw();
    }
    draw() {
      this.draws += 1;
      for (const hook of this.options.hooks.draw) hook(this);
    }
    valToPos(value: number) {
      return (value + 2) * 100;
    }
    setScale() {
      this.draw();
    }
    redraw() {
      this.draw();
    }
    setSize() {}
    destroy() {}
  },
}));

const lane = (id: string): Lane => ({
  id,
  label: id,
  unit: 'mm',
  series: [{ label: id, color: '#29a34a', x: [-2, 0, 1], y: [3, 2, 1] }],
  references: [],
  markers: [],
  empty: null,
});
const lanes = [lane('distance'), lane('speed')];
const SHOT_US = 5_000_000;

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
    },
  );
  plots.length = 0;
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

const lines = () => [...container.querySelectorAll<HTMLElement>('.lane-playhead')];

describe('NFR-PERF-015 the playhead of a replay', () => {
  it('nfr_perf_015_the_playhead_moves_without_a_new_drawing_of_the_lanes', () => {
    const playhead = createPlayhead();
    let renders = 0;
    function Page() {
      renders += 1;
      return (
        <TimelineLanes
          lanes={lanes}
          playhead={playhead}
          shotUs={SHOT_US}
          brush={null}
          onBrush={() => undefined}
          onSeek={() => undefined}
        />
      );
    }
    act(() => root.render(<Page />));
    expect(lines().map((line) => line.hidden)).toEqual([true, true]);
    const draws = plots.map((plot) => plot.draws);
    const before = renders;

    // FR-REP-003: the line is on every lane, at the time of the replay.
    for (const [at, x] of [
      [SHOT_US - 1_500_000, 50],
      [SHOT_US, 200],
      [SHOT_US + 500_000, 250],
    ]) {
      act(() => playhead.set(at));
      expect(lines().map((line) => [line.hidden, line.style.transform])).toEqual([
        [false, `translateX(${x}px)`],
        [false, `translateX(${x}px)`],
      ]);
    }
    expect(container.querySelector<HTMLElement>('[data-lane-id="speed"]')?.dataset.playhead).toBe('0.500');
    expect(plots.map((plot) => plot.draws)).toEqual(draws);
    expect(renders).toBe(before);

    // Outside the shown range, and with the complete trace, there is no line.
    act(() => playhead.set(SHOT_US + 1_500_000));
    expect(lines().map((line) => line.hidden)).toEqual([true, true]);
    act(() => playhead.set(null));
    expect(lines().map((line) => line.hidden)).toEqual([true, true]);
    expect(container.querySelector<HTMLElement>('[data-lane-id="speed"]')?.dataset.playhead).toBe('');
  });

  it('nfr_perf_015_a_lane_that_ends_does_not_listen', () => {
    const playhead = createPlayhead();
    const props = { playhead, shotUs: SHOT_US, brush: null, onBrush: vi.fn(), onSeek: vi.fn() };
    act(() => root.render(<TimelineLanes lanes={lanes} {...props} />));
    const old = lines()[1];
    act(() => root.render(<TimelineLanes lanes={[lanes[0]]} {...props} />));
    act(() => playhead.set(SHOT_US));
    expect(lines()).toHaveLength(1);
    expect(old.style.transform).toBe('');
  });
});
