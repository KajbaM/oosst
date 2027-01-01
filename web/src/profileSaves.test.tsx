import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import { resetAppSettings } from './appSettings';
import EquipmentProfiles from './EquipmentProfiles';
import ShooterProfiles from './ShooterProfiles';
import { typeText } from './testInput';

/** The save of a shooter and of an equipment profile (FR-PRO-001, FR-PRO-002). */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const ana = {
  id: 's',
  name: 'Ana',
  handedness: 'right',
  dominant_eye: 'right',
  birth_year: 1990,
  notes: '',
  archived: false,
};
const pistol = { id: 'e', name: 'Pistol', gun_type: 'air_pistol', projectile_mm: 4.5, notes: '' };

const pages: [string, ReactElement, string][] = [
  ['shooter', <ShooterProfiles key="s" />, 'Edit Ana'],
  ['equipment', <EquipmentProfiles key="e" />, 'Edit Pistol'],
];

let container: HTMLDivElement;
let root: Root;
/** The changes that the page sent. */
let sent: { method: string; url: string; body: Record<string, unknown> }[];
/** The station answers a change after this promise. */
let slow: Promise<void>;

const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 20)));
const name = () => container.querySelector<HTMLInputElement>('.shooter-form input');
const press = async (button: string) => {
  const found = [...container.querySelectorAll('button')].find(
    (item) => item.getAttribute('aria-label') === button || item.textContent?.trim() === button,
  );
  if (!found) throw new Error(`no button ${button}`);
  act(() => found.click());
  await settle();
};

const save = async () => {
  act(() => container.querySelector<HTMLButtonElement>('.shooter-form button[type="submit"]')!.click());
  await settle();
};

beforeAll(() => {
  initSync({ module: readFileSync(resolve(import.meta.dirname, '../pkg/oosst_wasm_bg.wasm')) });
});

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  sent = [];
  slow = Promise.resolve();
  vi.stubGlobal('fetch', async (url: string, init?: RequestInit) => {
    const method = init?.method ?? 'GET';
    const stored = url.includes('/shooters') ? ana : pistol;
    if (method !== 'GET') {
      const body = JSON.parse(String(init?.body)) as Record<string, unknown>;
      sent.push({ method, url, body });
      await slow;
      return Response.json({ ...stored, ...body });
    }
    if (url.includes('/settings/app')) return Response.json({ settings: {} });
    return Response.json({ shooters: [ana], equipment: [pistol], current_id: 'e' });
  });
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  sessionStorage.clear();
  resetAppSettings();
  vi.unstubAllGlobals();
});

it.each(pages)(
  'fr_pro_001_fr_pro_002_a_save_of_the_%s_sends_only_the_changed_fields',
  async (_, page, edit) => {
    act(() => root.render(page));
    await settle();
    await press(edit);
    typeText(name()!, 'New name');
    await save();
    expect(sent.map(({ method, body }) => [method, body])).toEqual([['PATCH', { name: 'New name' }]]);
    expect(name()).toBeNull();
  },
);

it('fr_pro_001_a_save_can_remove_a_value', async () => {
  act(() => root.render(<ShooterProfiles />));
  await settle();
  await press('Edit Ana');
  typeText(container.querySelector<HTMLInputElement>('.shooter-form input[type="number"]')!, '');
  await save();
  expect(sent.map(({ body }) => body)).toEqual([{ birth_year: null }]);
});

it.each(pages)('fr_pro_001_fr_pro_002_a_text_typed_during_a_slow_save_of_the_%s_stays', async (_, page) => {
  act(() => root.render(page));
  await settle();
  await press(container.querySelector('.settings-section-heading button')!.textContent!.trim());
  typeText(name()!, 'Eva');
  let answer: () => void = () => undefined;
  slow = new Promise((done) => (answer = done));
  await save();
  typeText(name()!, 'Eva B.');
  answer();
  await settle();
  expect(name()?.value).toBe('Eva B.');
  // The first save made the profile, so the next one changes it.
  await save();
  expect(sent.map(({ method }) => method)).toEqual(['POST', 'PATCH']);
  expect(sent[1].url).toMatch(/\/[se]$/);
  expect(sent[1].body).toEqual({ name: 'Eva B.' });
  expect(name()).toBeNull();
});
