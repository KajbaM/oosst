/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import { resetAppSettings, useAppSetting } from './appSettings';
import schema from './generated/settings.schema.json';
import SettingsForm from './SettingsForm';
import { defaultAt } from './settingsSchema';
import SettingsTransfer from './SettingsTransfer';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));
const KEY = 'analysis.moving_average_window';

/** The settings of the station: the defaults, with `window` for the moving average. */
function settings(window: number) {
  const groups = Object.keys(schema.properties).map((group) => [group, defaultAt<unknown>(group)]);
  const all = Object.fromEntries(groups) as { analysis: Record<string, unknown> };
  return { ...all, analysis: { ...all.analysis, moving_average_window: window } };
}

/** A view that uses the setting, as the session statistics do. */
function View() {
  return <output>{useAppSetting<number>(KEY)}</output>;
}

let imported: boolean;
let container: HTMLDivElement;
let root: Root;
const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)));

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});
beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
  resetAppSettings();
  imported = false;
  vi.stubGlobal('fetch', async (url: string) => {
    if (url.startsWith('/api/v1/settings/import')) {
      if (!url.includes('dry_run')) imported = true;
      const count = { add: 0, skip: 0 };
      return Response.json({ changed_keys: [KEY], presets: count, equipment: count, dry_run: !imported });
    }
    return Response.json({ settings: settings(imported ? 7 : 4), sources: {} });
  });
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
});
afterEach(() => {
  act(() => root.unmount());
  container.remove();
  localStorage.clear();
  vi.unstubAllGlobals();
});

it('fr_set_011_the_open_forms_and_views_show_the_imported_values', async () => {
  act(() =>
    root.render(
      <>
        <View />
        <SettingsForm group="analysis" />
        <SettingsTransfer />
      </>,
    ),
  );
  await settle();
  const field = () => container.querySelector<HTMLInputElement>(`[data-setting-key="${KEY}"]`)?.value;
  const view = () => container.querySelector('output')?.textContent;
  expect([field(), view()]).toEqual(['4', '4']);

  const input = container.querySelector<HTMLInputElement>('input[type="file"]')!;
  Object.defineProperty(input, 'files', { value: [new File(['{}'], 'settings.json')] });
  act(() => void input.dispatchEvent(new Event('change', { bubbles: true })));
  await settle();
  act(() => container.querySelector<HTMLButtonElement>('[role="dialog"] .button-primary')!.click());
  await settle();
  expect([field(), view()]).toEqual(['7', '7']);
});
