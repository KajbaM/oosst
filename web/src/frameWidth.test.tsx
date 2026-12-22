/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import DetectorParameters from './DetectorParametersForm';
import { FrameWidthContext, pxText } from './frameWidth';
import schema from './generated/settings.schema.json';
import SettingsField from './SettingsField';
import SettingsForm from './SettingsForm';
import { settingField } from './settingFields';
import { defaultAt } from './settingsSchema';
import TrackingSettings from './TrackingSettings';

/**
 * FR-DET-001, FR-DET-002, FR-DET-008 (change `detection-relative-units`,
 * task 2.1): the four detection settings in % of the image width show the
 * unit, and the px value of the active camera mode when a mode is active.
 */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));
const UNIT = '% of image width';
const PCT_KEYS = ['d1.r_min_pct', 'd1.r_max_pct', 'd2.inlier_tol_pct', 'gate.jump_pct'];

/** The settings document with the schema default of each group. */
const DEFAULTS = Object.fromEntries(
  Object.keys(schema.properties).map((group) => [group, defaultAt<unknown>(group)]),
);

function answer(url: string): Response {
  const json = (body: unknown) => new Response(JSON.stringify(body), { status: 200 });
  if (url.endsWith('/api/v1/settings/app')) return json({ settings: DEFAULTS, sources: {} });
  if (url.endsWith('/api/v1/settings')) return json({ selected_device_id: null });
  return new Response('not found', { status: 404 });
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-DET-001 FR-DET-002 FR-DET-008 settings in % of the image width', () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    // The four settings are advanced settings (FR-UI-008).
    localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
    vi.stubGlobal(
      'fetch',
      vi.fn((input: string) => Promise.resolve(answer(input))),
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

  /** The field element of a settings key. */
  function fieldOf(key: string): HTMLElement {
    const control = container.querySelector(`[data-setting-key="${key}"]`);
    const field = control?.closest<HTMLElement>('.settings-field');
    if (!field) throw new Error(`no field ${key}`);
    return field;
  }

  function jumpField(text: string, width: number | null) {
    return (
      <FrameWidthContext.Provider value={width}>
        <SettingsField field={settingField('gate.jump_pct')} text={text} onChange={() => undefined} />
      </FrameWidthContext.Provider>
    );
  }

  it('fr_det_008_schema_marks_only_the_four_keys_in_pct_of_width', () => {
    for (const key of PCT_KEYS) expect(settingField(key).unit, key).toBe('pct_width');
    // `gate.radius_pct` is a % of the expected radius, not of the image width.
    expect(settingField('gate.radius_pct').unit).toBeUndefined();
  });

  it('fr_det_008_px_value_is_pct_times_the_width_over_100', () => {
    expect(pxText(0.5, 1280)).toBe('6.4');
    expect(pxText(0.5, 640)).toBe('3.2');
    expect(pxText(25, 1280)).toBe('320.0');
  });

  it('fr_det_008_field_shows_the_unit_and_the_px_value_of_a_1280_px_mode', async () => {
    await show(jumpField('0.5', 1280));
    const field = fieldOf('gate.jump_pct');
    expect(field.querySelector('.settings-field-unit')?.textContent).toBe(UNIT);
    expect(field.querySelector('.settings-field-px')?.textContent).toBe(
      '6.4 px in the active camera mode (1280 px wide)',
    );
  });

  it('fr_det_008_field_shows_the_px_value_of_a_640_px_mode', async () => {
    await show(jumpField('0.5', 640));
    expect(fieldOf('gate.jump_pct').querySelector('.settings-field-px')?.textContent).toBe(
      '3.2 px in the active camera mode (640 px wide)',
    );
  });

  it('fr_det_008_field_without_an_active_mode_shows_only_the_unit', async () => {
    await show(jumpField('0.5', null));
    const field = fieldOf('gate.jump_pct');
    expect(field.querySelector('.settings-field-unit')?.textContent).toBe(UNIT);
    expect(field.querySelector('.settings-field-px')).toBeNull();
  });

  it('fr_det_008_field_with_a_text_that_is_not_a_number_shows_only_the_unit', async () => {
    await show(jumpField('', 1280));
    expect(fieldOf('gate.jump_pct').querySelector('.settings-field-px')).toBeNull();
  });

  it('fr_det_001_fr_det_002_each_page_field_shows_the_unit_once', async () => {
    await show(
      <FrameWidthContext.Provider value={1280}>
        <SettingsForm group="d1" />
        <TrackingSettings />
        <DetectorParameters />
      </FrameWidthContext.Provider>,
    );
    const px: Record<string, string> = {
      'd1.r_min_pct': '10.2',
      'd1.r_max_pct': '576.0',
      'd2.inlier_tol_pct': '1.0',
      'gate.jump_pct': '38.4',
    };
    for (const key of PCT_KEYS) {
      const field = fieldOf(key);
      // The label has no unit, so the unit shows one time only.
      expect(field.textContent?.split(UNIT).length, key).toBe(2);
      expect(field.querySelector('.settings-field-px')?.textContent, key).toBe(
        `${px[key]} px in the active camera mode (1280 px wide)`,
      );
    }
    // A field in another unit has no unit text.
    expect(fieldOf('gate.radius_pct').querySelector('.settings-field-unit')).toBeNull();
  });
});
