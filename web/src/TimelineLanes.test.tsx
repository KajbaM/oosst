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
/** The labels that the lanes drew, with the alignment of each one. */
const labels = vi.hoisted(() => [] as { text: string; x: number; y: number; align: string }[]);
/** A canvas context with the state that the chart library leaves: the text ends at its position. */
const leftContext = () => {
  const state = {
    textAlign: 'right',
    fillText: (text: string, x: number, y: number) => labels.push({ text, x, y, align: state.textAlign }),
    measureText: (text: string) => ({ width: 6 * text.length }),
  };
  return new Proxy(state, {
    get: (target, key) => (key in target ? target[key as keyof typeof target] : () => undefined),
  });
};
vi.mock('../pkg/oosst_wasm', () => ({}));
vi.mock('uplot', () => ({
  default: class {
    over = document.createElement('div');
    ctx = leftContext();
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

describe('FR-REP-003 the zoom buttons', () => {
  const click = (name: string, times = 1) => {
    for (let index = 0; index < times; index += 1)
      act(() => container.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`)!.click());
  };
  const range = () => {
    const { rangeMin, rangeMax } = container.querySelector<HTMLElement>('[data-lane-id="speed"]')!.dataset;
    return [Number(rangeMin), Number(rangeMax)];
  };

  it('fr_rep_003_the_zoom_buttons_keep_the_shot_at_its_place', () => {
    const props = { shotUs: SHOT_US, brush: null, onBrush: vi.fn(), onSeek: vi.fn() };
    act(() => root.render(<TimelineLanes lanes={lanes} playhead={createPlayhead()} {...props} />));
    expect(range()).toEqual([-2, 1]);
    // The shot stays at two thirds of the width, also after many steps.
    click('Zoom lanes in', 10);
    expect(range()).toEqual([-0.215, 0.107]);
    click('Zoom lanes out', 10);
    expect(range()).toEqual([-2, 1]);

    // Without the shot in view, the middle of the range stays at its place.
    click('Zoom lanes in', 5);
    click('Pan lanes left', 4);
    const [from, to] = range();
    expect(to).toBeLessThan(0);
    click('Zoom lanes in');
    expect((range()[0] + range()[1]) / 2).toBeCloseTo((from + to) / 2, 2);
  });
});

describe('FR-REP-003 the labels of a lane', () => {
  it('fr_rep_003_a_label_starts_at_its_line_and_two_labels_do_not_touch', () => {
    const marked: Lane = {
      ...lane('distance'),
      // 100 px stand for 1 mm, so these lines are at 5, 11 and 80 px.
      references: [
        { value: -1.95, label: '9' },
        { value: -1.89, label: '10' },
        { value: -1.2, label: '8' },
      ],
      markers: [{ x: 0, label: 'Shot' }],
    };
    const props = { shotUs: SHOT_US, brush: null, onBrush: vi.fn(), onSeek: vi.fn() };
    labels.length = 0;
    act(() => root.render(<TimelineLanes lanes={[marked]} playhead={createPlayhead()} {...props} />));
    const ratio = window.devicePixelRatio || 1;
    expect(labels.slice(0, 4).map(({ text, x, align }) => [text, Math.round(x / ratio), align])).toEqual([
      ['9', 4, 'left'],
      ['10', 14, 'left'],
      ['8', 4, 'left'],
      ['Shot', 203, 'left'],
    ]);
  });
});
