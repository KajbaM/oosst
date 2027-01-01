/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import AudioDetection from './AudioDetectionPanel';
import CalibrationSettings from './CalibrationSettings';
import CompositeView from './CompositeView';
import DetectorParameters from './DetectorParametersForm';
import schema from './generated/settings.schema.json';
import NetworkSettings from './NetworkSettings';
import { PreviewLimitFields } from './previewLimits';
import { SETTINGS_FORM_GROUPS, parseSetting, settingField, valueAt } from './settingFields';
import SettingsForm from './SettingsForm';
import { defaultAt, enumAt, settingLeaves } from './settingsSchema';
import TargetView from './TargetView';
import ThemeSelect from './ThemeSelect';
import ToolsView from './tools/ToolsView';
import TraceSettings from './TraceSettings';
import TrackingSettings from './TrackingSettings';
import { viewKey } from './viewSettings';

/**
 * E2E-07, docs/19 §6 (2): a change of each setting in the UI gives the new
 * value to the station or to the view settings of the browser. The test
 * renders each page, changes each control that has `data-setting-key`, and
 * reads the request to the station, or the stored view setting after a new
 * start of the page. `PROVED_ELSEWHERE` names the test of each other key,
 * so a new key without a test fails here.
 */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));
const file = (path: string) => readFileSync(resolve(here, path), 'utf8');

/** The settings document with the schema default of each group. */
const DEFAULTS = Object.fromEntries(
  Object.keys(schema.properties).map((group) => [group, defaultAt<unknown>(group)]),
);

/** The body key of a value that does not go to `PATCH /api/v1/settings/app`. */
const OTHER_ROUTES: Record<string, { request: string; key: string }> = {
  'audio.preset': { request: 'PUT /api/v1/audio/preset', key: 'preset' },
  'trace.outside_hold_ms': { request: 'PUT /api/v1/settings/trace', key: 'outside_hold_ms' },
  // A change of the orientation makes a calibration version (FR-CAL-002).
  ...Object.fromEntries(
    ['orientation.rotate', 'orientation.mirror_h', 'orientation.mirror_v', 'calibration.roll_deg'].map(
      (key) => [
        key,
        { request: 'PATCH /api/v1/calibration-profiles/current', key: key.replace('calibration.', '') },
      ],
    ),
  ),
};

/** The view setting of each client key, and the field of a view setting that is an object. */
const VIEW_SETTINGS: Record<string, { view: string; key: string; field?: string }> = {
  ...Object.fromEntries(
    (
      [
        ['display.trace_line_width_px', 'line_width'],
        ['display.show_scores', 'show_scores'],
        ['display.show_rings', 'show_rings'],
        ['display.show_inner_ten', 'show_inner_ten'],
        ['display.show_ring_numbers', 'show_ring_numbers'],
        ['display.paper_color', 'paper_color'],
        ['display.color_mode', 'color_mode'],
        ['display.fade_colors', 'fade_colors'],
        ['display.speed_scale', 'speed_scale'],
        ['display.speed_max_rings_per_s', 'speed_max_rings_s'],
        ['display.show_shots', 'shot_scope'],
        ['display.max_trace_s', 'max_trace_s'],
        ['display.show_aap', 'show_aap'],
        ['display.palette', 'palette'],
        ['display.smoothing', 'smoothing'],
        ['display.on_target_glow', 'on_target_glow'],
        ['display.shot_marker', 'shot_marker'],
        ['display.trace_heading_ms', 'trace_heading_ms'],
      ] as const
    ).map(([setting, field]) => [setting, { view: 'target', key: 'display', field }]),
  ),
  'display.ghost_previous': { view: 'live', key: 'ghost' },
  'display.group_overlay': { view: 'live', key: 'group_overlay' },
  'display.spike_delay': { view: 'live', key: 'spike_delay' },
  'display.scope': { view: 'composite', key: 'scope' },
  'display.show_interpolated': { view: 'live', key: 'show_interpolated' },
  'display.smooth_zoom': { view: 'live', key: 'smooth_zoom' },
  'display.theme': { view: 'ui', key: 'theme' },
  'display.trace_color_preset': { view: 'live', key: 'trace_palette' },
  'display.zoom': { view: 'live', key: 'zoom_mode' },
  'live.auto_replay.enabled': { view: 'live', key: 'auto_replay' },
  'live.auto_replay.pause_ms': { view: 'live', key: 'auto_replay_pause_ms' },
  'live.auto_replay.speed_pct': { view: 'live', key: 'auto_replay_speed_pct' },
  'live.replay_loop.before_ms': { view: 'live', key: 'replay_loop', field: 'before_ms' },
  'live.replay_loop.after_ms': { view: 'live', key: 'replay_loop', field: 'after_ms' },
  'preview.max_fps': { view: 'preview', key: 'max_fps' },
  'preview.max_width': { view: 'preview', key: 'max_width' },
  ...Object.fromEntries(
    settingLeaves()
      .filter((key) => key.startsWith('tools.'))
      .map((key) => [key, { view: 'tools', key: key.slice('tools.'.length) }]),
  ),
};

/**
 * The keys that another test proves, with the file and the start of the
 * test name. The Playwright tests of this list read the value back from a
 * station.
 */
const PROVED_ELSEWHERE: Record<string, [file: string, test: string]> = {
  ...Object.fromEntries(
    ['audio.device_id', 'audio.abs_threshold_db', 'audio.refractory_ms', 'av_offset_us'].map((key) => [
      key,
      ['AudioSettings.test.tsx', 'fr_shot_013_each_change_is_stored_at_once'],
    ]),
  ),
  ...Object.fromEntries(
    ['calibration.nudge_step_mm', 'calibration.zero_mm'].map((key) => [
      key,
      [
        '../e2e/ui.spec.ts',
        'FR-LIVE-007 FR-CAL-012 FR-PAR-012 nudge pad sends steps, scope and numeric zero',
      ],
    ]),
  ),
  ...Object.fromEntries(
    [
      'calibration.scale_mode',
      'calibration.scale_locked_px_per_mm',
      'camera.format',
      'camera.width',
      'camera.height',
      'camera.fps',
    ].map((key) => [
      key,
      ['../e2e/previewLimits.spec.ts', 'FR-CAP-005 FR-SET-001 the Camera page applies a mode'],
    ]),
  ),
  ...Object.fromEntries(
    ['d1.threshold', 'd1.threshold_mode'].map((key) => [
      key,
      ['../e2e/live.spec.ts', 'FR-SET-004 fixed dark threshold has a slider'],
    ]),
  ),
  ...Object.fromEntries(
    ['fusion', 'primary', 'consensus_set', 'cascade_refine', 'cascade_fallback'].map((key) => [
      `detector.${key}`,
      ['../e2e/live.spec.ts', 'FR-DET-005 detection methods panel round-trips the detector settings'],
    ]),
  ),
  'camera.controls': ['CameraControls.test.tsx', 'fr_cap_006_a_change_goes_to_its_camera'],
  'camera.device_id': ['../e2e/calibrationProfiles.spec.ts', 'FR-CAP-001 the saved camera stays selected'],
  'display.distance_mode': ['../e2e/ui.spec.ts', 'FR-LIVE-004 NFR-USA-002 distance mode'],
  'display.score_mode': ['../e2e/settings.spec.ts', 'fr_set_001_client_controls_change_the_view_settings'],
  'display.signals': ['../e2e/modes.spec.ts', 'FR-MOD-004 visual and mute choices change only this client'],
  'display.trace_colors': ['../e2e/ui.spec.ts', 'E2E-17 NFR-USA-004 custom colour-interval preset'],
};

/** A setting with one permitted value has no control (`settingsCoverage.test.ts`). */
const FIXED = ['display.language'];

interface Page {
  name: string;
  element: ReactElement;
  /** The stored view settings at the start of the page. */
  view?: Record<string, string>;
  hash?: string;
  /** The keys to test, when another page tests the others. */
  keys?: string[];
}

const target = JSON.parse(file('../../data/targets/issf_10m_air_pistol.json')) as never;
const targetView = <TargetView target={target} trace={null} shots={[]} renderStyled={() => null} />;

/** Each page with settings. */
const PAGES: Page[] = [
  ...SETTINGS_FORM_GROUPS.map(({ id }) => ({ name: `Form ${id}`, element: <SettingsForm group={id} /> })),
  { name: 'Tracking', element: <TrackingSettings /> },
  { name: 'Detector parameters', element: <DetectorParameters /> },
  {
    name: 'Calibration',
    element: (
      <CalibrationSettings
        targetId="issf_10m_air_pistol"
        targets={[]}
        revision={0}
        onOrientation={() => undefined}
        onStored={() => undefined}
      />
    ),
  },
  { name: 'Sound', element: <AudioDetection running={false} fingerprints={{}} teach={null} /> },
  { name: 'Network', element: <NetworkSettings /> },
  { name: 'Trace', element: <TraceSettings /> },
  { name: 'Preview limits', element: <PreviewLimitFields /> },
  { name: 'Theme', element: <ThemeSelect /> },
  { name: 'Composite', element: <CompositeView shots={[]} target={null} /> },
  { name: 'Target view', element: targetView },
  {
    name: 'Target view with speed colours',
    element: targetView,
    view: { 'target.display': JSON.stringify({ color_mode: 'speed', speed_scale: 'fixed' }) },
    keys: ['display.speed_scale', 'display.speed_max_rings_per_s'],
  },
  ...['reduced', 'lens', 'sight', 'print'].map((tool) => ({
    name: `Tool ${tool}`,
    element: <ToolsView />,
    hash: `#tools/${tool}`,
  })),
  {
    name: 'Tool print with own values',
    element: <ToolsView />,
    hash: '#tools/print',
    view: { 'tools.print.scale_source': 'manual', 'tools.print.paper': 'custom' },
    keys: ['tools.print.manual_k', 'tools.print.custom_width_mm', 'tools.print.custom_height_mm'],
  },
];

interface Sent {
  request: string;
  body: unknown;
}
let sent: Sent[] = [];

function answer(url: string): Response {
  const json = (body: unknown) => new Response(JSON.stringify(body), { status: 200 });
  const path = url.split('?')[0];
  if (path === '/api/v1/settings/app') return json({ settings: DEFAULTS, sources: {} });
  if (path === '/api/v1/settings') return json({ selected_device_id: null });
  if (path === '/api/v1/settings/trace') return json({ outside_hold_ms: defaultAt('trace.outside_hold_ms') });
  if (path === '/api/v1/disciplines') return new Response(file('../../data/disciplines.json'));
  if (path.startsWith('/api/v1/targets/'))
    return new Response(file(`../../data/targets/${path.split('/').at(-1)}.json`));
  if (path === '/api/v1/pairing/clients') return json({ clients: [] });
  if (path === '/api/v1/network')
    return json({
      lan_enabled: true,
      mdns: true,
      mdns_state: null,
      urls: ['http://192.0.2.1:8080'],
      addresses: [{ url: 'http://192.0.2.1:8080', host: '192.0.2.1', interface: 'lan0', kind: 'private' }],
      qr_svg: null,
      restart_required: false,
    });
  return new Response('not found', { status: 404 });
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

describe('E2E-07 each setting has an effect', () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    vi.stubGlobal(
      'fetch',
      vi.fn((input: string, init?: RequestInit) => {
        if (init?.method && init.method !== 'GET')
          sent.push({ request: `${init.method} ${input}`, body: JSON.parse(String(init.body)) as unknown });
        return Promise.resolve(answer(input));
      }),
    );
    container = document.body.appendChild(document.createElement('div'));
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    localStorage.clear();
    window.history.replaceState(null, '', '/');
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  const settle = async () => {
    for (let step = 0; step < 5; step += 1)
      await act(async () => {
        await new Promise((done) => setTimeout(done, 0));
      });
  };

  /** Starts the page again, as a new tab of the browser does. */
  async function start(page: Page, keepStorage = false) {
    if (root) act(() => root.unmount());
    root = createRoot(container);
    if (!keepStorage) {
      localStorage.clear();
      localStorage.setItem(viewKey('ui_mode', ''), 'advanced');
      for (const [key, value] of Object.entries(page.view ?? {}))
        localStorage.setItem(viewKey(key, ''), value);
    }
    window.history.replaceState(null, '', `/${page.hash ?? ''}`);
    await act(async () => root.render(page.element));
    await settle();
    sent = [];
  }

  const controls = () => [...container.querySelectorAll<HTMLElement>('[data-setting-key]')];
  const keys = () => [...new Set(controls().flatMap((control) => control.dataset.settingKey!.split(' ')))];

  /** The valid values that are not the default, for a number or text field. */
  function otherValue(key: string): string {
    const { default: initial, min, max } = settingField(key);
    const number = typeof initial === 'number' ? [initial + 1, initial + 2, initial / 2] : [];
    const texts = [...number, min, max, 1, '192.0.2.7'].filter((value) => value !== undefined);
    const text = texts.map(String).find((value) => {
      const parsed = parseSetting(settingField(key), value);
      return 'value' in parsed && parsed.value !== initial;
    });
    if (text === undefined) throw new Error(`no other value for ${key}`);
    return text;
  }

  async function type(input: HTMLInputElement, text: string) {
    await act(async () => {
      input.focus();
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(input, text);
      input.dispatchEvent(new Event('input', { bubbles: true }));
    });
    await act(async () => input.blur());
  }

  /** Changes the control of `key` as a user does, and gives the new value of the setting. */
  async function change(key: string): Promise<unknown> {
    const field = settingField(key);
    const own = controls().filter((control) => control.dataset.settingKey!.split(' ').includes(key));
    const [control] = own;
    if (control instanceof HTMLFieldSetElement && field.kind === 'numbers') {
      const input = control.querySelector('input')!;
      const value = Number(input.value) + 1;
      await type(input, String(value));
      return { ...(field.default as object), [field.parts[0]]: value };
    }
    // The choices of an enum as radio buttons.
    const radio = own
      .flatMap((item) => [item, ...item.querySelectorAll('input')])
      .find((item) => item instanceof HTMLInputElement && item.type === 'radio' && !item.checked);
    if (radio instanceof HTMLInputElement) {
      await act(async () => radio.click());
      return radio.value;
    }
    if (control instanceof HTMLSelectElement) {
      const value = [...control.options]
        .map((option) => option.value)
        .find((text) => {
          const parsed = parseSetting(field, text);
          return text !== '' && text !== control.value && 'value' in parsed;
        })!;
      await act(async () => {
        control.value = value;
        control.dispatchEvent(new Event('change', { bubbles: true }));
      });
      return field.numeric ? Number(value) : value;
    }
    if (!(control instanceof HTMLInputElement)) throw new Error(`unknown control of ${key}`);
    if (control.type === 'checkbox' && Array.isArray(field.default)) {
      // One box for each item of a set: the first one of the default goes off.
      const [item] = field.default as string[];
      await act(async () => own[enumAt<string>(key).indexOf(item)].click());
      return (field.default as string[]).slice(1);
    }
    if (control.type === 'checkbox') {
      const next = !control.checked;
      await act(async () => control.click());
      // A box for an enum with two values, for example `display.smoothing`.
      return field.kind === 'enum' ? field.options.find((option) => option !== field.default) : next;
    }
    if (field.kind === 'auto') {
      const auto = control.parentElement!.querySelector<HTMLInputElement>('input[type="checkbox"]')!;
      await act(async () => auto.click());
    }
    if (key === 'trace.outside_hold_ms') {
      // The page shows seconds.
      await type(control, '2.5');
      return 2500;
    }
    const text = field.kind === 'list' ? 'one, two' : control.type === 'color' ? '#123456' : otherValue(key);
    await type(control, text);
    const parsed = parseSetting(field, text);
    return 'value' in parsed ? parsed.value : undefined;
  }

  /** The text or the state that the control of `key` shows. */
  const shown = (key: string) =>
    controls()
      .filter((control) => control.dataset.settingKey!.split(' ').includes(key))
      .flatMap((control) =>
        control instanceof HTMLFieldSetElement ? [...control.querySelectorAll('input')] : [control],
      )
      .map((control) =>
        control instanceof HTMLInputElement && ['checkbox', 'radio'].includes(control.type)
          ? control.checked
          : (control as HTMLInputElement | HTMLSelectElement).value,
      );

  const tested = new Set<string>();

  it.each(PAGES)(
    'e2e_07_each_setting_has_an_effect: $name',
    async (page) => {
      root = createRoot(container);
      await start(page);
      const pageKeys = page.keys ?? keys();
      expect(keys()).toEqual(expect.arrayContaining(pageKeys));
      expect(pageKeys).not.toEqual([]);
      for (const key of pageKeys) {
        tested.add(key);
        if (key in VIEW_SETTINGS) await start(page);
        const before = shown(key);
        const value = await change(key);
        await settle();
        const view = VIEW_SETTINGS[key];
        if (view) {
          const raw = localStorage.getItem(viewKey(view.view, view.key)) ?? '';
          const stored = view.field ? (JSON.parse(raw) as Record<string, unknown>)[view.field] : raw;
          expect(stored, key).toEqual(
            view.field ? value : typeof value === 'object' ? JSON.stringify(value) : String(value),
          );
          expect(sent, `${key} stays in the browser`).toEqual([]);
          // A new start of the page reads the stored value.
          const after = shown(key);
          expect(after, key).not.toEqual(before);
          await start(page, true);
          expect(shown(key), key).toEqual(after);
        } else {
          const route = OTHER_ROUTES[key] ?? { request: 'PATCH /api/v1/settings/app', key };
          expect(sent.at(-1)?.request, key).toBe(route.request);
          expect(valueAt(sent.at(-1)?.body, route.key), key).toEqual(value);
        }
      }
      // A page with many controls starts again for each one; the computer can be busy.
    },
    30_000,
  );

  // This test runs after the pages, which give the tested keys.
  it('e2e_07_each_setting_has_a_test', () => {
    const named = [...Object.keys(PROVED_ELSEWHERE), ...FIXED];
    expect(named.filter((key) => tested.has(key))).toEqual([]);
    expect([...tested, ...named].sort()).toEqual(settingLeaves().sort());
  });

  it('e2e_07_each_named_test_of_a_setting_exists', () => {
    const missing = Object.entries(PROVED_ELSEWHERE).filter(
      ([, [path, test]]) => !new RegExp(`(test|it)\\(\\s*'${test}`).test(file(path)),
    );
    expect(missing).toEqual([]);
  });
});
