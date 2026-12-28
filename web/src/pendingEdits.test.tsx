/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import AudioDetection from './AudioDetectionPanel';
import DetectorParameters from './DetectorParametersForm';
import schema from './generated/settings.schema.json';
import { PendingEdits } from './pendingEdits';
import SettingsForm from './SettingsForm';
import { defaultAt } from './settingsSchema';
import { typeText } from './testInput';
import TrackingSettings from './TrackingSettings';

/**
 * FR-SET-001 (change `settings-keep-typing`): the late answer to a settings
 * patch does not replace a text that the user typed after the patch.
 */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));

describe('FR-SET-001 edits while a patch waits', () => {
  it('fr_set_001_answer_replaces_only_unedited_fields', () => {
    const pending = new PendingEdits();
    pending.edited('a');
    const patch = pending.sent({ a: '1', b: '2' });
    pending.edited('a');
    expect(pending.answered(patch)).toEqual({ paths: ['b'], newest: true });
  });

  it('fr_set_001_late_answer_of_an_older_patch_is_not_the_newest', () => {
    const pending = new PendingEdits();
    const first = pending.sent({ a: '1' });
    const second = pending.sent({ a: '2' });
    expect(pending.answered(second)).toEqual({ paths: ['a'], newest: true });
    expect(pending.answered(first)).toEqual({ paths: [], newest: false });
  });

  it('fr_set_001_change_back_to_the_stored_value_is_sent_while_a_patch_waits', () => {
    const pending = new PendingEdits();
    pending.edited('a');
    const patch = pending.sent({ a: '2' });
    // The field loses the focus again without an edit.
    expect(pending.mustSend('a', '2', true)).toBe(false);
    pending.edited('a');
    expect(pending.mustSend('a', '1', false)).toBe(true);
    pending.answered(patch);
    expect(pending.mustSend('a', '2', false)).toBe(false);
  });

  it('fr_set_001_unedited_field_does_not_undo_a_waiting_reset', () => {
    const pending = new PendingEdits();
    pending.sent({ a: null });
    expect(pending.mustSend('a', '5', false)).toBe(false);
  });
});

type Doc = Record<string, unknown>;

/** The stored settings after a merge patch; `null` gives the default. */
function merged(doc: Doc, patch: Doc, path = ''): Doc {
  const next = { ...doc };
  for (const [key, value] of Object.entries(patch)) {
    const at = path ? `${path}.${key}` : key;
    if (value !== null && typeof value === 'object') next[key] = merged(next[key] as Doc, value as Doc, at);
    else next[key] = value === null ? defaultAt(at) : value;
  }
  return next;
}

/** One number field of each form with two valid values that are not the default. */
const FORMS: [string, ReactElement, string, string, string][] = [
  ['generic form', <SettingsForm key="d1" group="d1" />, 'd1.adaptive_c', '9', '11'],
  ['tracking form', <TrackingSettings key="tracking" />, 'gate.radius_pct', '15', '25'],
  ['detector parameters', <DetectorParameters key="d2" />, 'd2.rays', '100', '120'],
  [
    'sound detection',
    <AudioDetection key="audio" running={false} fingerprints={{}} teach={null} />,
    'shot.delay_us.live',
    '500',
    '700',
  ],
];

describe('FR-SET-001 the settings forms keep the typed text', () => {
  let container: HTMLDivElement;
  let root: Root;
  let stored: Doc = {};
  let answers: (() => void)[] = [];

  beforeAll(() => {
    initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
  });

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
    stored = Object.fromEntries(Object.keys(schema.properties).map((group) => [group, defaultAt(group)]));
    answers = [];
    vi.stubGlobal(
      'fetch',
      vi.fn((url: string, init?: RequestInit) => {
        if (init?.method === 'PATCH') {
          stored = merged(stored, JSON.parse(String(init.body)) as Doc);
          const settings = stored;
          return new Promise<Response>((done) => {
            answers.push(() => done(Response.json({ settings })));
          });
        }
        if (url.endsWith('/settings/app')) return Promise.resolve(Response.json({ settings: stored }));
        if (url.endsWith('/settings')) return Promise.resolve(Response.json({ selected_device_id: null }));
        return Promise.resolve(new Response('not found', { status: 404 }));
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

  const settle = () => act(() => new Promise<void>((done) => setTimeout(done, 5)));

  async function field(element: ReactElement, key: string): Promise<HTMLInputElement> {
    act(() => root.render(element));
    await settle();
    const input = container.querySelector<HTMLInputElement>(`input[data-setting-key="${key}"]`);
    if (!input) throw new Error(`no field ${key}`);
    return input;
  }

  const leave = (input: HTMLInputElement) =>
    act(() => {
      input.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
    });

  const value = (key: string) =>
    String(key.split('.').reduce<unknown>((node, part) => (node as Doc)[part], stored));

  it.each(FORMS)('fr_set_001_%s_keeps_a_text_typed_before_the_answer', async (_name, form, key, one, two) => {
    const input = await field(form, key);
    typeText(input, one);
    leave(input);
    expect(answers).toHaveLength(1);
    typeText(input, two);
    answers[0]();
    await settle();
    expect(input.value).toBe(two);
    leave(input);
    expect(answers).toHaveLength(2);
    answers[1]();
    await settle();
    expect(input.value).toBe(two);
    expect(value(key)).toBe(two);
  });

  it.each(FORMS)('fr_set_001_%s_sends_a_quick_change_back', async (_name, form, key, one) => {
    const input = await field(form, key);
    const before = input.value;
    typeText(input, one);
    leave(input);
    typeText(input, before);
    leave(input);
    // The second change waits for the answer to the first one.
    expect(answers).toHaveLength(1);
    answers[0]();
    await settle();
    expect(answers).toHaveLength(2);
    answers[1]();
    await settle();
    expect(input.value).toBe(before);
    expect(value(key)).toBe(before);
  });

  it('fr_set_001_two_quick_changes_reach_the_station_in_order', async () => {
    const minimum = await field(<SettingsForm key="order" group="search" />, 'd1.r_min_pct');
    const maximum = container.querySelector<HTMLInputElement>('input[data-setting-key="d1.r_max_pct"]');
    if (!maximum) throw new Error('no maximum');
    // The new maximum is below the former minimum of 0.8.
    typeText(minimum, '0.1');
    leave(minimum);
    typeText(maximum, '0.5');
    leave(maximum);
    expect(value('d1.r_min_pct')).toBe('0.1');
    expect(answers).toHaveLength(1);
    answers[0]();
    await settle();
    expect(value('d1.r_max_pct')).toBe('0.5');
    answers[1]();
    await settle();
    expect(maximum.value).toBe('0.5');
  });
});
