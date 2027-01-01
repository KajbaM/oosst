import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import PresetLibrary from './PresetLibrary';
import TargetLibrary from './TargetLibrary';
import { typeText } from './testInput';

/** A slow station and the editors of the libraries (FR-SCO-008, FR-MOD-005). */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

// jsdom has no canvas.
vi.mock('./targetRenderer', async (original) => ({
  ...(await original<typeof import('./targetRenderer')>()),
  prepareCanvas: () => null,
}));

const data = (path: string) =>
  JSON.parse(readFileSync(resolve(import.meta.dirname, '../../data', path), 'utf8')) as object;
const target = data('targets/issf_10m_air_pistol.json');
const preset = data('presets/issf_10m_ap_qualification.json') as { phases: object[] };

const libraries: [string, ReactElement][] = [
  ['target', <TargetLibrary key="t" />],
  ['preset', <PresetLibrary key="p" />],
];

let container: HTMLDivElement;
let root: Root;
/** The requests that wait, by method and id: the test gives the answer. */
let waiting: Map<string, () => void>;
let slow: (method: string, id: string) => boolean;

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)));
const button = (name: string) =>
  [...container.querySelectorAll('button')].find(
    (item) => item.getAttribute('aria-label') === name || item.textContent?.trim() === name,
  )!;
const press = async (name: string) => {
  act(() => button(name).click());
  await settle();
};
const save = () => press(button('Save target') ? 'Save target' : 'Save');
const answer = async (request: string) => {
  waiting.get(request)!();
  await settle();
};
const nameField = () =>
  container.querySelector<HTMLInputElement>('.target-editor-form input, [data-field="name"] input');

beforeAll(() => {
  initSync({ module: readFileSync(resolve(import.meta.dirname, '../pkg/oosst_wasm_bg.wasm')) });
});

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  waiting = new Map();
  slow = (method) => method !== 'GET';
  vi.stubGlobal('fetch', async (url: string, init?: RequestInit) => {
    const method = init?.method ?? 'GET';
    const id = url.split('/').at(-1)!;
    const row = (id: string) => ({ id, name: id, source: 'custom', version: 1, start: 'auto' });
    if (id === 'targets' || id === 'presets')
      return Response.json(
        [row('custom_a'), row('custom_b')].map((item) => ({ ...item, phases: preset.phases })),
      );
    if (slow(method, id)) await new Promise<void>((done) => waiting.set(`${method} ${id}`, done));
    return Response.json({ ...(url.includes('/targets/') ? target : preset), id, name: id });
  });
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  sessionStorage.clear();
  vi.unstubAllGlobals();
});

describe.each(libraries)('a slow save of a %s', (kind, library) => {
  const id = kind === 'target' ? 'fr_sco_008' : 'fr_mod_005';

  it(`${id}_a_late_answer_does_not_close_the_editor_of_another_${kind}`, async () => {
    act(() => root.render(library));
    await settle();
    await press('Edit custom_a');
    await save();
    await press('Cancel');
    await press('Edit custom_b');
    typeText(nameField()!, 'My text');
    await answer('PATCH custom_a');
    expect(nameField()?.value).toBe('My text');
    await save();
    await answer('PATCH custom_b');
    expect(nameField()).toBeNull();
  });

  it(`${id}_the_${kind}_does_not_change_during_its_save`, async () => {
    act(() => root.render(library));
    await settle();
    await press('Edit custom_a');
    expect(nameField()!.closest('[inert]')).toBeNull();
    await save();
    expect(nameField()!.closest('[inert]')).not.toBeNull();
    expect(button('Cancel').closest('[inert]')).toBeNull();
  });
});

it('fr_mod_005_a_slow_read_does_not_replace_the_preset_of_the_editor', async () => {
  slow = (method, id) => method === 'GET' && id === 'custom_b';
  act(() => root.render(<PresetLibrary />));
  await settle();
  await press('Edit custom_b');
  await press('Edit custom_a');
  // No editor opens that the answer for B then replaces.
  expect(nameField()).toBeNull();
  await answer('GET custom_b');
  expect(nameField()?.value).toBe('custom_b');
});
