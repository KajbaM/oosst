/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act, useLayoutEffect, type ComponentProps } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import DraftNumber from './DraftNumber';
import { t } from './i18n';
import TargetView from './TargetView';
import { TraceSegments } from './traceSegments';
import { drawShots } from './targetRenderer';
import type { Shot, Target, TraceRender, TraceState } from './types';

/** The replay and the view of the target (change `effect-rule-on`). */

vi.mock('./targetRenderer', async (original) => {
  const actual = await original<typeof import('./targetRenderer')>();
  return { ...actual, drawShots: vi.fn(actual.drawShots) };
});

// Counts how often the panel "Display options" draws its number fields.
vi.mock('./DraftNumber', async (original) => {
  const actual = await original<typeof import('./DraftNumber')>();
  return { ...actual, default: vi.fn(actual.default) };
});

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

type Props = ComponentProps<typeof TargetView>;

const here = dirname(fileURLToPath(import.meta.url));
const targetFile = (id: string) =>
  JSON.parse(readFileSync(resolve(here, `../../data/targets/${id}.json`), 'utf8')) as Target;
const pistol = targetFile('issf_10m_air_pistol');
const rifle = targetFile('issf_10m_air_rifle');

/** The finished trace of a shot: 2 s from `first_t_us`, with the shot after 1.5 s. */
const episode = (first_t_us: number): TraceState => ({
  outside_elapsed_us: 0,
  outside_required_us: 0,
  canvas_half_width_mm: 85,
  canvas_half_height_mm: 85,
  finished: true,
  phase: 'waiting_for_exit',
  ghost_points: 0,
  points: 200,
  first_t_us,
  last_t_us: first_t_us + 2_000_000,
  shot_t_us: first_t_us + 1_500_000,
  head: null,
  head_color: '#29a34a',
  legend: [],
  gradient: null,
  control_us: 1_000_000,
  on_target: false,
});

/** The drawn trace: one line from the centre to a point at `radius` mm. */
const drawing = (trace: TraceState, radius: number): TraceRender => ({
  ...trace,
  segments: TraceSegments.of([
    {
      from: { seq: 1, x_mm: 0, y_mm: 0, t_us: 0, break_before: false },
      to: { seq: 2, x_mm: radius, y_mm: 0, t_us: 10_000, break_before: false },
      color: '#29a34a',
      interpolated: false,
    },
  ]),
  ghost_segments: TraceSegments.EMPTY,
});

let container: HTMLDivElement;
let root: Root;
let frames: Map<number, FrameRequestCallback>;
let nowMs: number;
/** The target view of each picture that a change of the page makes. */
let pictures: DOMStringMap[];

const canvas = () => container.querySelector<HTMLCanvasElement>('canvas.target-canvas')!;
const button = (label: string) =>
  container.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`)!;
const click = (label: string) => act(() => button(label).click());

/** Draws the animation frames that wait, `ms` after the last ones. */
function frame(ms: number) {
  nowMs += ms;
  const waiting = [...frames.values()];
  frames.clear();
  act(() => waiting.forEach((callback) => callback(nowMs)));
}

function Page(props: Props) {
  useLayoutEffect(() => {
    pictures.push({ ...canvas().dataset });
  });
  return <TargetView {...props} />;
}

function show(props: Partial<Props>) {
  pictures = [];
  act(() =>
    root.render(<Page target={pistol} trace={null} shots={[]} renderStyled={() => null} {...props} />),
  );
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  nowMs = 1_000;
  frames = new Map();
  let id = 0;
  vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => {
    frames.set((id += 1), callback);
    return id;
  });
  vi.stubGlobal('cancelAnimationFrame', (handle: number) => frames.delete(handle));
  vi.spyOn(performance, 'now').mockImplementation(() => nowMs);
  // jsdom draws nothing and has no layout.
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
  vi.spyOn(HTMLCanvasElement.prototype, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 800, 800));
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  localStorage.clear();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('FR-PAR-001 the replay of an episode', () => {
  it('fr_par_001_the_first_picture_of_a_new_episode_has_no_replay', () => {
    const renderStyled = vi.fn(() => null);
    show({ trace: episode(0), renderStyled });
    click('Replay trace');
    frame(500);
    expect(canvas().dataset).toMatchObject({ replayActive: 'true', replayUs: '500000' });
    const late = [...frames.values()];
    renderStyled.mockClear();

    show({ trace: episode(5_000_000), renderStyled });
    expect(pictures).toHaveLength(1);
    expect(pictures[0]).toMatchObject({ traceFirstUs: '5000000', replayActive: 'false', replayUs: '' });
    expect(renderStyled.mock.calls.map((call: unknown[]) => call[1])).not.toContain(500_000);
    // A frame of the former replay that comes too late moves nothing.
    act(() => late.forEach((callback) => callback(nowMs)));
    expect(canvas().dataset).toMatchObject({ replayActive: 'false', replayUs: '' });
  });

  it('fr_par_001_the_replay_starts_once_after_the_pause', () => {
    show({ trace: episode(0) });
    act(() => vi.advanceTimersByTime(999));
    expect(canvas().dataset.replayAuto).toBe('false');
    act(() => vi.advanceTimersByTime(1));
    expect(canvas().dataset).toMatchObject({ replayAuto: 'true', replayActive: 'true', replayUs: '0' });
    frame(10);
    frame(2_500);
    expect(canvas().dataset).toMatchObject({
      replayAuto: 'false',
      replayActive: 'false',
      replayUs: '2000000',
    });

    // Another target for the same trace does not replay the shot again.
    show({ trace: episode(0), target: rifle });
    act(() => vi.advanceTimersByTime(5_000));
    expect(canvas().dataset).toMatchObject({ replayAuto: 'false', replayActive: 'false', replayUs: '' });
  });
});

describe('FR-REP-002 the replay of the next shot', () => {
  it('fr_rep_002_the_replay_goes_on_with_the_first_picture_of_the_next_shot', () => {
    show({ trace: null, autoPlay: true });
    show({ trace: episode(5_000_000), autoPlay: true });
    expect(pictures[0]).toMatchObject({ replayActive: 'true', replayAuto: 'false', replayUs: '5000000' });
    frame(10);
    frame(300);
    expect(Number(canvas().dataset.replayUs)).toBeGreaterThan(5_000_000);
    // The auto-replay does not start the shot again.
    act(() => vi.advanceTimersByTime(5_000));
    expect(canvas().dataset.replayAuto).toBe('false');
  });

  it('fr_rep_002_the_replay_mode_stays_while_the_next_shot_loads', () => {
    const onPlayingChange = vi.fn();
    show({ trace: null, autoPlay: true, onPlayingChange });
    expect(onPlayingChange).toHaveBeenLastCalledWith(true);
    show({ trace: null, autoPlay: false, onPlayingChange });
    expect(onPlayingChange).toHaveBeenLastCalledWith(false);
  });
});

describe('FR-PAR-003 the view of the target', () => {
  const wheel = () =>
    act(() => {
      canvas().dispatchEvent(new WheelEvent('wheel', { deltaY: -300, clientX: 600, clientY: 500 }));
    });

  it('fr_par_003_another_target_starts_in_the_centre_and_the_wheel_works', () => {
    show({ target: pistol });
    wheel();
    expect(Number(canvas().dataset.panX)).toBeLessThan(-10);
    show({ target: rifle });
    expect(pictures[0]).toMatchObject({ panX: '0', panY: '0' });
    wheel();
    expect(Number(canvas().dataset.panX)).toBeLessThan(-10);
  });

  it('fr_par_003_only_the_main_button_moves_the_target_or_the_shot', () => {
    const element = () =>
      Object.assign(canvas(), { setPointerCapture: vi.fn(), releasePointerCapture: vi.fn() });
    const drag = (button: number) =>
      act(() => {
        const at = (type: string, clientX: number) =>
          element().dispatchEvent(
            new PointerEvent(type, {
              bubbles: true,
              pointerId: 1,
              pointerType: 'mouse',
              button,
              clientX,
              clientY: 400,
            }),
          );
        at('pointerdown', 400);
        at('pointermove', 460);
        at('pointerup', 460);
      });
    show({});
    drag(2);
    drag(1);
    expect(canvas().dataset.panX).toBe('0');
    drag(0);
    expect(canvas().dataset.panX).toBe('60');
    const onPoint = vi.fn();
    show({ correction: { shotNumber: 1, point: { x_mm: 0, y_mm: 0 }, onPoint } });
    drag(2);
    expect(onPoint).not.toHaveBeenCalled();
    drag(0);
    expect(onPoint).toHaveBeenCalled();
  });

  it('fr_par_003_the_auto_zoom_is_in_the_first_picture_of_a_wide_trace', () => {
    localStorage.setItem('oosst.v1.view.live.zoom_mode', 'auto');
    const trace = episode(0);
    show({ trace, renderStyled: () => drawing(trace, 2) });
    const near = Number(canvas().dataset.zoom);
    show({ trace: { ...trace }, renderStyled: () => drawing(trace, 60) });
    expect(Number(canvas().dataset.zoom)).toBeLessThan(near / 2);
    expect(pictures[0].zoom).toBe(canvas().dataset.zoom);
  });
});

describe('FR-LIVE-001 the selected series and shot', () => {
  it('fr_live_001_an_undo_of_the_selected_series_or_shot_shows_the_newest', () => {
    const shots = [1, 1, 2].map(
      (series_index, index) =>
        ({
          number: index + 1,
          t_us: (index + 1) * 1_000_000,
          x_mm: 0,
          y_mm: 0,
          score_tenths: 100,
          score_int: 10,
          inner_ten: false,
          series_index,
          kind: 'match',
        }) as unknown as Shot,
    );
    const select = (name: string) =>
      container.querySelector<HTMLSelectElement>(`select[aria-label="${name}"]`)!;
    const choose = (name: string, value: string) =>
      act(() => {
        select(name).value = value;
        select(name).dispatchEvent(new Event('change', { bubbles: true }));
      });
    const drawn = () => container.querySelector<HTMLElement>('[data-shot-numbers]')!.dataset.shotNumbers;
    show({ trace: episode(0), shots, recorded: true });
    choose('Show shots', 'series');
    choose('Series', '2');
    expect(drawn()).toBe('3');
    show({ trace: episode(0), shots: shots.slice(0, 2), recorded: true });
    expect(select('Series').value).toBe('0');
    expect(drawn()).toBe('1,2');
    show({ trace: episode(0), shots, recorded: true });
    choose('Show shots', 'selected');
    choose('Selected shot', '3');
    expect(drawn()).toBe('3');
    show({ trace: episode(0), shots: shots.slice(0, 2), recorded: true });
    expect(select('Selected shot').value).toBe('2');
    expect(drawn()).toBe('2');
  });
});

describe('NFR-PERF-015 the shot markers in a replay', () => {
  it('nfr_perf_015_the_markers_draw_again_only_when_the_replay_passes_a_shot', () => {
    // A context that accepts each drawing command.
    const context = new Proxy({}, { get: () => () => ({ width: 0 }), set: () => true });
    vi.mocked(HTMLCanvasElement.prototype.getContext).mockReturnValue(context as never);
    const shots = [500_000, 1_500_000].map(
      (t_us, index) =>
        ({
          number: index + 1,
          t_us,
          x_mm: 0,
          y_mm: 0,
          score_tenths: 100,
          score_int: 10,
          inner_ten: false,
          series_index: 1,
          kind: 'match',
        }) as unknown as Shot,
    );
    show({ trace: episode(0), shots, recorded: true });
    // The markers of all shots, whatever the shown group is.
    const scope = container.querySelector<HTMLSelectElement>('[data-setting-key="display.show_shots"]')!;
    act(() => {
      scope.value = 'session';
      scope.dispatchEvent(new Event('change', { bubbles: true }));
    });
    click('Replay trace');
    const drawn = vi.mocked(drawShots);
    const counts = () => drawn.mock.calls.map((call) => call[3].length);
    drawn.mockClear();
    for (let index = 0; index < 5; index += 1) frame(20);
    const start = counts();
    for (let index = 0; index < 15; index += 1) frame(20);
    expect(counts()).toEqual(start);
    // Past the first shot, then past the second shot.
    frame(100);
    frame(100);
    frame(900);
    frame(100);
    frame(20);
    expect(counts()).toEqual([...start, 1, 2]);
  });
});

describe('NFR-PERF-015 the panel "Display options"', () => {
  it('nfr_perf_015_a_new_trace_frame_does_not_draw_the_panel_again', () => {
    localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
    const drawn = vi.mocked(DraftNumber);
    drawn.mockClear();
    show({ trace: episode(0) });
    const panelDraws = () =>
      drawn.mock.calls.filter(([props]) => props['aria-label'] === t('target.maxTraceLengthS')).length;
    expect(panelDraws()).toBe(1);
    for (let index = 1; index <= 5; index += 1) show({ trace: episode(index) });
    expect(canvas().dataset.traceFirstUs).toBe('5');
    expect(panelDraws()).toBe(1);
  });

  it('fr_set_006_a_choice_in_the_panel_changes_the_target_view', () => {
    localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
    show({ trace: episode(0) });
    const rings = () =>
      container.querySelector<HTMLInputElement>('.display-options [data-setting-key="display.show_rings"]')!;
    const before = canvas().dataset.showRings;
    act(() => rings().click());
    expect(rings().checked).toBe(false);
    expect(canvas().dataset.showRings).not.toBe(before);
  });
});
