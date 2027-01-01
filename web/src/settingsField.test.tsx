/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import { resetAppSettings } from './appSettings';
import AudioDetection from './AudioDetectionPanel';
import CalibrationSettings from './CalibrationSettings';
import DetectorParameters from './DetectorParametersForm';
import schema from './generated/settings.schema.json';
import { PreviewLimitFields } from './previewLimits';
import { fieldHint } from './SettingsField';
import SettingsForm from './SettingsForm';
import { settingField } from './settingFields';
import { defaultAt } from './settingsSchema';
import TraceSettings from './TraceSettings';
import TrackingSettings from './TrackingSettings';

/**
 * FR-SET-001 scenario "One field style" (change `ui-settings-consistency`):
 * each settings field of each settings page uses the one field component,
 * the hint has one format with translated enum values, and a field with
 * its default value shows no source line.
 */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));

/** The settings document with the schema default of each group. */
const DEFAULTS = Object.fromEntries(
  Object.keys(schema.properties).map((group) => [group, defaultAt<unknown>(group)]),
);

/** The setting fields of each settings page (docs/13 §7). */
const PAGES: [string, ReactElement][] = [
  ['Camera', <PreviewLimitFields key="limits" />],
  [
    'Detection',
    <>
      <SettingsForm group="search" />
      <SettingsForm group="d1" />
      <SettingsForm group="tracking" />
      <TrackingSettings />
      <DetectorParameters />
    </>,
  ],
  [
    'Calibration',
    <CalibrationSettings
      key="calibration"
      targetId="issf_10m_air_pistol"
      targets={[]}
      revision={0}
      onOrientation={() => undefined}
      onStored={() => undefined}
    />,
  ],
  [
    'Sound',
    <>
      <AudioDetection running={false} fingerprints={{}} teach={null} />
      <SettingsForm group="audioInput" />
    </>,
  ],
  [
    'Scoring and display',
    <>
      <SettingsForm group="metrics" />
      <SettingsForm group="analysis" />
      <TraceSettings />
    </>,
  ],
  ['Library', <SettingsForm key="lens" group="lens" />],
  [
    'Station',
    <>
      <SettingsForm group="sessions" />
      <SettingsForm group="station" />
      <SettingsForm group="storage" />
      <SettingsForm group="footer" />
    </>,
  ],
];

/** A raw enum value: a lower-case identifier such as `center_to_shot`. */
const RAW = /^[a-z][a-z0-9]*(_[a-z0-9]+)+$|^[a-z]+$/;
const HINT = /^Default .+\.( Range -?[\d.]+ to -?[\d.]+\.)?$/;

let sources: Record<string, string> = {};
let patches: unknown[] = [];

function answer(url: string): Response {
  const json = (body: unknown) => new Response(JSON.stringify(body), { status: 200 });
  if (url.endsWith('/api/v1/settings/app')) return json({ settings: DEFAULTS, sources });
  if (url.endsWith('/api/v1/settings')) return json({ selected_device_id: null });
  if (url.endsWith('/api/v1/settings/trace'))
    return json({ outside_hold_ms: defaultAt('trace.outside_hold_ms') });
  return new Response('not found', { status: 404 });
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-SET-001 one field style', () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    // The tests read each field: the advanced mode shows all (FR-UI-008).
    localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
    sources = {};
    patches = [];
    vi.stubGlobal(
      'fetch',
      vi.fn((input: string, init?: RequestInit) => {
        if (init?.method === 'PATCH') patches.push(JSON.parse(String(init.body)));
        return Promise.resolve(answer(input));
      }),
    );
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
    localStorage.removeItem('oosst.v1.view.ui_mode');
  });

  async function show(element: ReactElement) {
    await act(async () => {
      root.render(element);
    });
    // The forms load the settings in steps.
    for (let step = 0; step < 5; step += 1) {
      await act(async () => {
        await new Promise((done) => setTimeout(done, 0));
      });
    }
  }

  it('fr_set_001_hint_has_one_format_with_translated_values', () => {
    expect(fieldHint(settingField('d1.adaptive_c'))).toBe('Default 7. Range 0 to 50.');
    expect(fieldHint(settingField('metrics.aiming_zone'))).toBe('Default Target card.');
    expect(fieldHint(settingField('metrics.da_mode'))).toBe('Default Centre to shot.');
    // A select has no range: its options are the range.
    expect(fieldHint(settingField('orientation.rotate'), [{ value: '0', label: '0°' }])).toBe('Default 0°.');
  });

  it.each(PAGES)('fr_set_001_each_field_of_%s_uses_the_field_component', async (_page, element) => {
    await show(element);
    // A cell of a table is not a field.
    const controls = [...container.querySelectorAll<HTMLElement>('[data-setting-key]')].filter(
      (control) => !control.closest('table'),
    );
    expect(controls.length).toBeGreaterThan(0);
    for (const control of controls) {
      const key = control.dataset.settingKey ?? '';
      const field = control.closest('.settings-field');
      expect(field, key).not.toBeNull();
      const hint = field?.querySelector('.settings-field-hint')?.textContent ?? '';
      if (control.tagName !== 'FIELDSET') expect(hint, key).toMatch(HINT);
      if (control instanceof HTMLSelectElement) {
        // The values are defaults: the hint names the label of the selected value.
        expect(hint, key).toContain(`Default ${control.selectedOptions[0]?.text ?? ''}.`);
        for (const option of control.options) expect(option.text, key).not.toMatch(RAW);
      }
      // A field with its default value shows no source line.
      expect(field?.querySelector('.setting-source'), key).toBeNull();
    }
  });

  it.each(PAGES)('fr_set_001_%s_shows_no_problem_before_the_values', async (_page, element) => {
    resetAppSettings();
    let end: () => void = () => undefined;
    const slow = new Promise<void>((done) => (end = done));
    vi.stubGlobal('fetch', (url: string) => slow.then(() => answer(url)));
    await show(element);
    const problems = [...container.querySelectorAll('.settings-field-error')];
    expect(problems.map((item) => item.closest('.settings-field')?.textContent)).toEqual([]);
    // The next read of the settings waits for the end of this one.
    end();
    await show(element);
  });

  it('fr_set_001_source_line_shows_only_for_a_value_that_is_not_the_default', async () => {
    sources = { 'storage.compress': 'app' };
    await show(<SettingsForm group="storage" />);
    const lines = [...container.querySelectorAll('.setting-source')];
    expect(
      lines.map((line) =>
        line
          .closest('.settings-field')
          ?.querySelector('[data-setting-key]')
          ?.getAttribute('data-setting-key'),
      ),
    ).toEqual(['storage.compress']);
    expect(lines[0]?.textContent).toBe('Source: app settings');
  });

  /** Types a text the way a user does, then leaves the field. */
  async function enter(input: HTMLInputElement, value: string) {
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(input, value);
      input.dispatchEvent(new Event('input', { bubbles: true }));
    });
    await act(async () => {
      input.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
      await new Promise((done) => setTimeout(done, 0));
    });
  }

  it('fr_set_001_a_valid_value_applies_when_the_field_loses_the_focus', async () => {
    await show(<SettingsForm group="d1" />);
    const input = (key: string) =>
      container.querySelector<HTMLInputElement>(`[data-setting-key="${key}"]`) as HTMLInputElement;
    // No Apply button; each group keeps one "Reset to defaults".
    const buttons = [...container.querySelectorAll('button')].map((button) => button.textContent?.trim());
    expect(buttons).toEqual(['Reset to defaults']);
    // The core validator refuses an even kernel: the field shows the problem and nothing is sent.
    await enter(input('d1.k_open'), '4');
    expect(container.querySelector('[role="alert"]')).not.toBeNull();
    expect(patches).toEqual([]);
    await enter(input('d1.adaptive_c'), '9');
    expect(patches).toEqual([{ d1: { adaptive_c: 9 } }]);
  });

  it('fr_det_016_a_noise_filter_applies_at_once', async () => {
    await show(<SettingsForm group="search" />);
    const select = container.querySelector<HTMLSelectElement>('[data-setting-key="detector.noise_filter"]');
    expect([...(select?.options ?? [])].map((option) => option.text)).toEqual([
      'Automatic',
      'Off',
      'Light',
      'Strong',
    ]);
    await act(async () => {
      if (select) select.value = 'strong';
      select?.dispatchEvent(new Event('change', { bubbles: true }));
    });
    expect(patches).toEqual([{ detector: { noise_filter: 'strong' } }]);
  });
});
