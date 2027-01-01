/// <reference types="node" />
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act, useState, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import AnalysisCharts from './AnalysisCharts';
import CompositeView from './CompositeView';
import ResultsView from './hub/ResultsView';
import { NotificationProvider } from './Notifications';
import OverlayControls from './OverlayControls';
import ScopeGraphs from './ScopeGraphs';
import SessionMoreDetails from './SessionMoreDetails';
import { emptyMetaText } from './sessionMeta';
import { emptySetup } from './SessionSetupFields';
import SessionStats from './SessionStats';
import ShareChoices from './share/ShareChoices';
import { useShareOptions } from './share/shareOptions';
import TargetView from './TargetView';
import type { Shot, Target, TraceState } from './types';
import { useTraceOverlays } from './useTraceOverlays';
import { viewKey } from './viewSettings';
import ZeroProposalCard from './ZeroProposalCard';

/**
 * E2E-07, docs/19 §6 (2): the view settings of the browser that are not in
 * the settings schema. Each key of the catalogue (docs/13 §1.1) has a case
 * here or the name of its test in `PROVED_ELSEWHERE`.
 * `settingsEffect.test.tsx` has the keys of the settings schema.
 */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

// uPlot draws on a canvas that jsdom does not have.
vi.mock('uplot', () => ({
  default: class {
    setSize() {}
    destroy() {}
  },
}));
vi.mock('./StatsTrend', () => ({ default: ({ picker }: { picker: ReactElement }) => picker }));

const here = dirname(fileURLToPath(import.meta.url));
const file = (path: string) => readFileSync(resolve(here, path), 'utf8');

const target = JSON.parse(file('../../data/targets/issf_10m_air_pistol.json')) as Target;
const shots = [1, 2, 3].map((number): Shot => ({
  number,
  t_us: number * 10_000_000,
  x_mm: number,
  y_mm: 0,
  score_int: 10,
  score_tenths: 106 - number,
  inner_ten: false,
  kind: 'practice',
  status: 'valid',
}));
const trace: TraceState = {
  outside_elapsed_us: 0,
  outside_required_us: 0,
  canvas_half_width_mm: 85,
  canvas_half_height_mm: 85,
  finished: true,
  phase: 'waiting_for_exit',
  ghost_points: 0,
  points: 200,
  first_t_us: 0,
  last_t_us: 2_000_000,
  shot_t_us: 1_500_000,
  head: null,
  head_color: '#29a34a',
  legend: [],
  gradient: null,
  control_us: 1_000_000,
  on_target: false,
};

function Overlays() {
  const overlay = useTraceOverlays({
    sessionId: null,
    sessionPath: null,
    detail: null,
    faceId: target.id,
    shotNumber: null,
    reload: 0,
  });
  return <OverlayControls overlay={overlay} shots={[]} />;
}

function Share() {
  const [options, setOptions] = useShareOptions();
  return (
    <ShareChoices
      options={options}
      scores={options.scores ?? 'decimal'}
      found={[]}
      comparisons={[]}
      showName={null}
      onChange={setOptions}
      onShowName={() => undefined}
    />
  );
}

function MoreDetails() {
  const [setup, setSetup] = useState(emptySetup);
  const [metaText, setMetaText] = useState(emptyMetaText);
  return (
    <SessionMoreDetails
      setup={setup}
      setSetup={setSetup}
      metaText={metaText}
      setMetaText={setMetaText}
      onTarget={() => undefined}
    />
  );
}

const targetView = <TargetView target={target} trace={trace} shots={shots} renderStyled={() => null} />;
const charts = <AnalysisCharts shots={shots} rows={[]} />;
const results = <ResultsView rows={[]} disciplines={new Map()} />;
const proposal = { shot_ids: [1, 2], dx_mm: -3, dy_mm: 1, large: false };

interface Case {
  key: string;
  element: ReactElement;
  /** The accessible name of the control. */
  control: string;
  /** The new value of a select or a range; without it, the test clicks. */
  value?: string;
  /** The stored text, or a part of a stored object. */
  stored: string | Record<string, unknown>;
  view?: Record<string, string>;
}

const CASES: Case[] = [
  { key: 'live.zoom', element: targetView, control: 'Target zoom', value: '2', stored: '2' },
  { key: 'live.zoom_manual', element: targetView, control: 'Target zoom', value: '2', stored: 'true' },
  { key: 'live.replay_speed', element: targetView, control: 'Replay speed', value: '0.5', stored: '0.5' },
  { key: 'live.replay_loop_on', element: targetView, control: 'Loop around the shot', stored: 'true' },
  { key: 'live.group_overlay_on', element: targetView, control: 'Group', stored: 'true' },
  { key: 'live.session_details', element: <MoreDetails />, control: 'More details', stored: 'true' },
  {
    key: 'live.zero_kept',
    element: (
      <NotificationProvider>
        <ZeroProposalCard sessionId="s" proposal={proposal} onCommand={() => Promise.resolve()} />
      </NotificationProvider>
    ),
    control: 'Keep the zero',
    stored: 's 1,2',
  },
  {
    key: 'composite.center_mpi',
    element: <CompositeView shots={shots} target={target} />,
    control: 'Centre on MPI',
    stored: 'true',
  },
  { key: 'history.chart_x', element: charts, control: 'X', value: 'score', stored: 'score' },
  { key: 'history.chart_y', element: charts, control: 'Y', value: 'aiming_time_s', stored: 'aiming_time_s' },
  {
    key: 'history.trend_metric',
    element: <SessionStats shots={shots} metrics={null} />,
    control: 'Trend value',
    value: 'aiming_time_s',
    stored: 'aiming_time_s',
  },
  {
    key: 'history.scope_graph',
    element: (
      <ScopeGraphs
        sessionId="s"
        sessions={[]}
        shots={[]}
        rows={[]}
        target={target}
        oneFace={false}
        revision={0}
        modelId=""
        onModelId={() => undefined}
      />
    ),
    control: 'Speed',
    stored: 'speed',
  },
  { key: 'history.overlay_mode', element: <Overlays />, control: 'All traces', stored: 'all' },
  {
    key: 'history.overlay_scope',
    element: <Overlays />,
    control: 'Scope',
    value: 'series',
    stored: 'series',
    view: { 'history.overlay_mode': 'all' },
  },
  {
    key: 'history.overlay_position',
    element: <Overlays />,
    control: 'Position',
    value: 'absolute',
    stored: 'absolute',
    view: { 'history.overlay_mode': 'all' },
  },
  {
    key: 'history.share_options',
    element: <Share />,
    control: 'Format',
    value: 'story',
    stored: { format: 'story' },
  },
  { key: 'hub.results.source', element: results, control: 'Sessions', value: 'day', stored: 'day' },
  {
    key: 'hub.results.best',
    element: results,
    control: 'Only the best result of each shooter',
    stored: 'true',
    view: { 'hub.results.source': 'day' },
  },
];

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

describe('E2E-07 each view setting of the browser has an effect', () => {
  let container: HTMLDivElement;
  let root: Root | null = null;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    vi.stubGlobal(
      'ResizeObserver',
      class {
        observe() {}
        unobserve() {}
        disconnect() {}
      },
    );
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(new Response('not found', { status: 404 }))),
    );
    localStorage.clear();
    container = document.body.appendChild(document.createElement('div'));
  });

  afterEach(() => {
    act(() => root?.unmount());
    root = null;
    container.remove();
    localStorage.clear();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  /** Starts the page again, as a new tab of the browser does. */
  async function start(element: ReactElement) {
    act(() => root?.unmount());
    const next = createRoot(container);
    root = next;
    await act(async () => next.render(element));
  }

  const controls = () =>
    [...container.querySelectorAll<HTMLElement>('input, select, button, summary')].map((control) => {
      const label = (control as HTMLInputElement).labels?.[0];
      const own = [...(label?.childNodes ?? [])].filter((node) => node !== control).map((n) => n.textContent);
      return {
        control,
        name: (
          control.getAttribute('aria-label') ??
          (label ? own.join('') : control.textContent) ??
          ''
        ).trim(),
      };
    });
  const find = (name: string) => controls().find((item) => item.name === name)?.control;

  /** What the control shows; null when it is not on the page. */
  function shown(name: string): unknown {
    const control = find(name);
    if (!control) return null;
    if (control instanceof HTMLInputElement && control.type === 'checkbox') return control.checked;
    if (control instanceof HTMLInputElement || control instanceof HTMLSelectElement) return control.value;
    if (control.tagName === 'SUMMARY') return (control.parentElement as HTMLDetailsElement).open;
    return control.getAttribute('aria-pressed') ?? control.getAttribute('aria-selected') ?? 'on the page';
  }

  it.each(CASES)('e2e_07_each_view_setting_has_an_effect: $key', async (item) => {
    for (const [key, value] of Object.entries(item.view ?? {})) localStorage.setItem(viewKey(key, ''), value);
    await start(item.element);
    const before = shown(item.control);
    const control = find(item.control);
    expect(
      control,
      `${item.control} in ${controls()
        .map(({ name }) => name)
        .join(', ')}`,
    ).toBeDefined();
    await act(async () => {
      if (item.value === undefined) {
        control!.click();
        return;
      }
      const prototype = control instanceof HTMLSelectElement ? HTMLSelectElement : HTMLInputElement;
      Object.getOwnPropertyDescriptor(prototype.prototype, 'value')?.set?.call(control, item.value);
      control!.dispatchEvent(new Event('input', { bubbles: true }));
      control!.dispatchEvent(new Event('change', { bubbles: true }));
    });
    await act(async () => {
      await new Promise((done) => setTimeout(done, 0));
    });
    const raw = localStorage.getItem(viewKey(item.key, ''));
    if (typeof item.stored === 'string') expect(raw).toBe(item.stored);
    else expect(JSON.parse(raw ?? 'null')).toMatchObject(item.stored);
    const after = shown(item.control);
    expect(after).not.toEqual(before);
    // A new start of the page reads the stored value.
    await start(item.element);
    expect(shown(item.control)).toEqual(after);
  });
});

type Proof = [file: string, test: string];
const SCHEMA: Proof = ['settingsEffect.test.tsx', 'e2e_07_each_setting_has_an_effect'];

/** The keys that another test proves, with the file and the start of the test name. */
const PROVED_ELSEWHERE: Record<string, Proof> = {
  // The controls of these keys have a key of the settings schema.
  ...Object.fromEntries(
    [
      'target.display',
      'live.trace_palette',
      'live.zoom_mode',
      'live.smooth_zoom',
      'live.show_interpolated',
      'live.group_overlay',
      'live.ghost',
      'live.auto_replay',
      'live.auto_replay_pause_ms',
      'live.auto_replay_speed_pct',
      'live.replay_loop',
      'composite.scope',
      'ui.theme',
      'preview.max_fps',
      'preview.max_width',
      'tools.discipline',
      'tools.practice_distance_m',
      'tools.eye_offset_m',
      'tools.eye_height_m',
      'tools.lens.pixel_pitch_um',
      'tools.lens.black_px',
      'tools.sight.*',
      'tools.print.*',
    ].map((key) => [key, SCHEMA]),
  ),
  'live.columns': ['../e2e/ui.spec.ts', 'FR-LIVE-003 FR-SCO-010 last-shot card'],
  'live.score_mode': ['../e2e/settings.spec.ts', 'fr_set_001_client_controls_change_the_view_settings'],
  'live.spike_delay': ['../e2e/settings.spec.ts', 'fr_set_001_client_controls_change_the_view_settings'],
  'live.distance_mode': ['../e2e/ui.spec.ts', 'FR-UI-002 view settings are per client'],
  'live.signals': ['../e2e/modes.spec.ts', 'FR-MOD-004 visual and mute choices change only this client'],
  'live.last_session': ['../e2e/live.spec.ts', 'FR-SES-012 the dialog starts with the choices'],
  'live.start_guide_hidden': ['../e2e/wizard.spec.ts', 'FR-UI-010 a hidden start guide stays hidden'],
  'live.demo_session': ['../e2e/wizard.spec.ts', 'FR-UI-010 the start guide opens a demo'],
  'live.sensor_values': ['sensors/sensorDevices.test.tsx', 'fr_sen_009_the_switch_of_the_live_values'],
  'calibration.nudge_step_mm': ['../e2e/ui.spec.ts', 'FR-LIVE-007 FR-CAL-012 FR-PAR-012 nudge pad'],
  'analysis.preferences': ['AnalysisOptions.test.tsx', 'fr_met_011_custom_selection'],
  'ui.language': ['i18nLanguages.test.ts', 'nfr_i18n_003 a catalogue file adds a language'],
  'ui.shortcuts': ['../e2e/ui.spec.ts', 'FR-UI-003 FR-PAR-003 NFR-USA-003 shortcuts'],
  'history.scope': ['../e2e/replay.spec.ts', 'FR-REP-001 scope filters'],
  'history.progress_value': ['../e2e/historyProgress.spec.ts', 'FR-HIST-001 FR-HIST-002'],
  'history.progress_grouping': ['../e2e/historyProgress.spec.ts', 'FR-HIST-001 FR-HIST-002'],
  'history.progress_simulator': ['../e2e/historyProgress.spec.ts', 'FR-HIST-006 Sessions with the simulator'],
  'history.chart': ['../e2e/analysisCharts.spec.ts', 'FR-REP-006 FR-MET-006 History charts'],
  'history.chart_histogram': ['../e2e/analysisCharts.spec.ts', 'FR-REP-006 FR-MET-006 History charts'],
  'history.tab': ['../e2e/historyProgress.spec.ts', 'FR-HIST-002 Sub-tabs'],
  'history.report_sections': ['../e2e/sessionExport.spec.ts', 'FR-PAR-015 History downloads a PDF report'],
  'settings.group': ['../e2e/settingsGroups.spec.ts', 'FR-SET-013 a settings link opens'],
  'coach.layout': ['../e2e/coach.spec.ts', 'FR-COACH-001 coach layout presets'],
  'settings.length_unit': ['frameWidth.test.tsx', 'fr_det_017_a_length_can_be_entered_in_px'],
  ui_mode: ['../e2e/uiMode.spec.ts', 'FR-UI-008 advanced mode shows everything'],
};

/** The keys in the first column of the table of docs/13 §1.1. */
function catalogue(): string[] {
  const section = file('../../docs/design/13-ui-ux-specification.md').split('### 1.1 ')[1].split('\n### ')[0];
  return section
    .split('\n')
    .filter((line) => line.startsWith('| `'))
    .flatMap((line) => [...line.split('|')[1].matchAll(/`([a-z_]+(?:\.[a-z_*]+)*)`/g)].map((m) => m[1]))
    .filter((key) => !key.startsWith('oosst.'));
}

/** The view keys that a source module names with two string literals. */
function sourceKeys(): string[] {
  const sources = readdirSync(here, { recursive: true, encoding: 'utf8' })
    .filter((path) => /\.tsx?$/.test(path) && !/\.test\.tsx?$/.test(path))
    .map((path) => readFileSync(join(here, path), 'utf8'))
    .join('\n');
  const named = sources.matchAll(
    /(?:useViewSetting(?:<[^(]*>)?|readView|writeView|readRaw|writeRaw)\(\s*'(\w+)',\s*'([\w.]*)'/g,
  );
  const chart = sources.matchAll(/useChart(?:Choice|Value)(?:<[^(]*>)?\(\s*'(\w+)'/g);
  return [
    ...[...named].map(([, view, key]) => (key ? `${view}.${key}` : view)),
    ...[...chart].map(([, key]) => `history.${key}`),
  ];
}

describe('E2E-07 the list of the view settings is complete', () => {
  it('e2e_07_each_view_setting_has_a_test', () => {
    const tested = [...CASES.map(({ key }) => key), ...Object.keys(PROVED_ELSEWHERE)];
    expect(tested.sort()).toEqual([...new Set(catalogue())].sort());
  });

  it('e2e_07_the_catalogue_has_each_view_setting_of_the_source', () => {
    const known = catalogue();
    const keys = [...new Set(sourceKeys())];
    expect(keys.length).toBeGreaterThan(30);
    expect(
      keys.filter(
        (key) =>
          !known.some((item) => item === key || (item.endsWith('*') && key.startsWith(item.slice(0, -1)))),
      ),
    ).toEqual([]);
  });

  it('e2e_07_each_named_test_of_a_view_setting_exists', () => {
    const missing = Object.entries(PROVED_ELSEWHERE).filter(
      ([, [path, test]]) => !new RegExp(`(test|it|each\\(\\w+\\))\\(\\s*'${test}`).test(file(path)),
    );
    expect(missing).toEqual([]);
  });
});
