/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import schema from './generated/settings.schema.json';
import SettingsForm from './SettingsForm';
import { defaultAt } from './settingsSchema';
import {
  AdvancedChangedNotice,
  changedHidden,
  HiddenSettingsGroup,
  settingLevel,
  showsSetting,
  UiModeSwitch,
} from './uiMode';

/**
 * FR-UI-008 (change `ui-simple-advanced`): the simple mode hides the
 * settings that the schema marks `advanced`, and a group counts its hidden
 * settings that are not the default.
 */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));
const MODE_KEY = 'oosst.v1.view.ui_mode';

/** The settings document with the schema default of each group. */
function defaults(): Record<string, unknown> {
  return Object.fromEntries(
    Object.keys(schema.properties).map((group) => [group, defaultAt<unknown>(group)]),
  );
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-UI-008 levels', () => {
  it('fr_ui_008_levels_come_from_the_schema', () => {
    expect(settingLevel('camera.fps')).toBe('basic');
    expect(settingLevel('kf.q')).toBe('advanced');
    expect(settingLevel('shot.gates.session')).toBe('advanced');
    expect(showsSetting('simple', 'kf.q')).toBe(false);
    expect(showsSetting('simple', 'camera.fps')).toBe(true);
    expect(showsSetting('advanced', 'kf.q')).toBe(true);
  });

  it('fr_ui_008_counts_only_hidden_settings_that_are_not_the_default', () => {
    const settings = defaults();
    expect(changedHidden('simple', ['kf.q', 'station.lane_number'], settings)).toEqual([]);
    const changed = {
      ...settings,
      kf: { q: 1234 },
      station: { ...(settings.station as object), lane_number: 7 },
    };
    // A basic setting shows, so it does not count.
    expect(changedHidden('simple', ['kf.q', 'station.lane_number'], changed)).toEqual(['kf.q']);
    expect(changedHidden('advanced', ['kf.q'], changed)).toEqual([]);
    // Before the settings load, nothing counts.
    expect(changedHidden('simple', ['kf.q'], null)).toEqual([]);
  });
});

describe('FR-UI-008 simple and advanced mode', () => {
  let container: HTMLDivElement;
  let root: Root;
  let settings: Record<string, unknown>;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    localStorage.clear();
    settings = defaults();
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(new Response(JSON.stringify({ settings, sources: {} }), { status: 200 }))),
    );
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
    localStorage.clear();
  });

  async function show(element: React.ReactElement) {
    await act(async () => {
      root.render(element);
    });
    for (let step = 0; step < 5; step += 1) {
      await act(async () => {
        await new Promise((done) => setTimeout(done, 0));
      });
    }
  }

  const group = (
    <HiddenSettingsGroup>
      <UiModeSwitch />
      <AdvancedChangedNotice />
      <SettingsForm group="tracking" />
      <SettingsForm group="station" />
    </HiddenSettingsGroup>
  );

  it('fr_ui_008_default_is_simple', async () => {
    await show(group);
    const toggle = container.querySelector<HTMLInputElement>('[data-testid="ui-mode-switch"]');
    expect(toggle?.checked).toBe(false);
    // The tracking form has advanced settings only: it does not show.
    expect(container.querySelector('[data-setting-key="kf.q"]')).toBeNull();
    expect(container.querySelector('form[aria-label="Tracking filter and camera format"]')).toBeNull();
    // A basic setting of a form shows; an advanced one of the same form does not.
    expect(container.querySelector('[data-setting-key="station.lane_number"]')).not.toBeNull();
    expect(container.querySelector('[data-setting-key="station.port"]')).toBeNull();
    expect(container.querySelector('[data-testid="advanced-changed"]')).toBeNull();
    expect(localStorage.getItem(MODE_KEY)).toBeNull();
  });

  it('fr_ui_008_hidden_changed_setting_shows_a_count_and_a_link', async () => {
    settings = { ...settings, kf: { q: 1234 } };
    await show(group);
    const notice = container.querySelector('[data-testid="advanced-changed"]');
    expect(notice?.textContent).toContain('Advanced settings changed: 1');
    const link = notice?.querySelector('button');
    await act(async () => link?.click());
    expect(localStorage.getItem(MODE_KEY)).toBe('advanced');
    expect(container.querySelector('[data-testid="advanced-changed"]')).toBeNull();
    const input = container.querySelector<HTMLInputElement>('[data-setting-key="kf.q"]');
    expect(input?.value).toBe('1234');
  });

  it('fr_ui_008_advanced_mode_shows_every_field_of_the_forms', async () => {
    localStorage.setItem(MODE_KEY, 'advanced');
    await show(group);
    for (const key of ['kf.q', 'tracking.acquire_downscale', 'station.port', 'station.lane_number'])
      expect(container.querySelector(`[data-setting-key="${key}"]`), key).not.toBeNull();
    const toggle = container.querySelector<HTMLInputElement>('[data-testid="ui-mode-switch"]');
    expect(toggle?.checked).toBe(true);
    await act(async () => toggle?.click());
    expect(localStorage.getItem(MODE_KEY)).toBe('simple');
    expect(container.querySelector('[data-setting-key="kf.q"]')).toBeNull();
  });
});
