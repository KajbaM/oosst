import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync, preset_timeline_json } from '../pkg/oosst_wasm';
import { t } from './i18n';
import PresetEditor from './PresetEditor';
import { forgetDraft } from './useDraft';
import {
  PHASE_FIELDS,
  SIGNAL_VALUES,
  choiceLabel,
  formatRange,
  signalValueLabel,
  type JsonObject,
  type TimeRange,
} from './presetForm';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve(__dirname, '../pkg/oosst_wasm_bg.wasm')) });
});

const presetDir = resolve(__dirname, '../../data/presets');
const load = (id: string) => JSON.parse(readFileSync(resolve(presetDir, `${id}.json`), 'utf8')) as JsonObject;

/** A preset with a phase of each window type, signals and notes. */
function sample(): JsonObject {
  const phases = (id: string) => load(id).phases as JsonObject[];
  return {
    ...load('issf_10m_ap_qualification'),
    notes: 'Sample',
    phases: [
      phases('issf_10m_ap_qualification')[0],
      phases('drill_shot_after_beep')[0],
      phases('drill_duel_cycles')[0],
      phases('issf_10m_final')[1],
    ],
  };
}

/** Sets the value of a controlled input or text area the way a user does. */
function type(element: HTMLInputElement | HTMLTextAreaElement, value: string) {
  const prototype = element instanceof HTMLTextAreaElement ? HTMLTextAreaElement : HTMLInputElement;
  Object.getOwnPropertyDescriptor(prototype.prototype, 'value')?.set?.call(element, value);
  element.dispatchEvent(new Event('input', { bubbles: true }));
}

/** Changes one control to a new value. */
function change(control: Element) {
  if (control instanceof HTMLButtonElement) {
    control.click();
  } else if (control instanceof HTMLSelectElement) {
    const option = Array.from(control.options).find((item) => item.value !== control.value);
    control.value = option?.value ?? '';
    control.dispatchEvent(new Event('change', { bubbles: true }));
  } else if (control instanceof HTMLInputElement && control.type === 'checkbox') {
    control.click();
  } else if (control instanceof HTMLInputElement || control instanceof HTMLTextAreaElement) {
    type(control, control.value === '2' ? '3' : '2');
  }
}

describe('FR-MOD-005 preset editor', () => {
  let container: HTMLDivElement;
  let root: Root;
  let saved: JsonObject[];

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
    saved = [];
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    // The preset library deletes the draft when the editor closes.
    forgetDraft('presetEditor');
  });

  async function render(preset: JsonObject, onSave = (doc: JsonObject) => void saved.push(doc)) {
    await act(async () => {
      root.render(
        createElement(PresetEditor, {
          preset,
          onSave: async (doc: JsonObject) => onSave(doc),
          onCancel: () => undefined,
        }),
      );
    });
  }
  const button = (name: string) =>
    Array.from(container.querySelectorAll('button')).find((item) => item.textContent?.trim() === name);
  const formControls = () =>
    Array.from(container.querySelectorAll('[role="tabpanel"] :is(input, select, textarea, button)'));
  async function save() {
    await act(async () => button('Save')?.click());
  }

  it('fr_mod_005_every_editor_control_changes_the_saved_json', async () => {
    const preset = sample();
    await render(preset);
    const count = formControls().length;
    expect(count).toBeGreaterThan(60);
    for (let index = 0; index < count; index += 1) {
      await render({ ...preset });
      const control = formControls()[index];
      const name = control.getAttribute('aria-label') ?? control.textContent ?? String(index);
      await act(async () => change(control));
      await save();
      expect(saved.at(-1), `control ${index}: ${name}`).not.toEqual(preset);
      act(() => root.unmount());
      forgetDraft('presetEditor');
      root = createRoot(container);
    }
    expect(saved.length).toBe(count);
  }, 60_000);

  it('fr_ui_005_editor_choice_labels_come_from_the_catalogue', async () => {
    await render(sample());
    const keys = new Set<string>();
    const selects = Array.from(container.querySelectorAll('[role="tabpanel"] select'));
    for (const select of selects as HTMLSelectElement[]) {
      const path = select.closest('[data-field]')?.getAttribute('data-field') ?? '';
      const key = path.replace(/^.*\./, '');
      for (const option of Array.from(select.options)) {
        // The empty choice and Yes/No of a toggle have their own catalogue texts.
        if (['', 'true', 'false'].includes(option.value)) continue;
        keys.add(key);
        const label = choiceLabel(key, option.value);
        expect(label, `${path} ${option.value}`).toBeDefined();
        expect(option.textContent, `${path} ${option.value}`).toBe(t(label!));
        expect(option.textContent, `${path} ${option.value}`).not.toBe(option.value);
      }
    }
    expect([...keys].sort()).toEqual([
      'at',
      'kind',
      'out_of_window_policy',
      'scoring_totals',
      'shot_kind',
      'start',
      'type',
      'windows',
    ]);
    const flags = PHASE_FIELDS.find((field) => field.key === 'end_when')?.choices ?? [];
    const groups = container.querySelectorAll('[data-field$=".end_when"] .preset-flags');
    expect(groups.length).toBe(4);
    for (const group of Array.from(groups)) {
      const texts = Array.from(group.querySelectorAll('label')).map((label) => label.textContent);
      expect(texts).toEqual(flags.map((flag) => t(choiceLabel('end_when', flag)!)));
      for (const flag of flags) expect(texts).not.toContain(flag);
    }
    // The suggested signal values keep the raw value and show the catalogue text.
    const suggestions = Array.from(container.querySelectorAll('#preset-signal-values option'));
    const values = Object.entries(SIGNAL_VALUES).flatMap(([type, list]) =>
      list.map((value) => ({ value, label: t(signalValueLabel(type, value)!) })),
    );
    expect(
      suggestions.map((option) => ({
        value: option.getAttribute('value'),
        label: option.getAttribute('label'),
      })),
    ).toEqual(values);
  });

  it('fr_mod_005_editor_shows_the_core_problem_at_the_field', async () => {
    await render(sample());
    const field = container.querySelector('[data-field="phases[1].windows.open_s"]');
    const input = field?.querySelector('input');
    expect(input).toBeTruthy();
    await act(async () => type(input as HTMLInputElement, '0.5'));
    expect(field?.textContent).toContain('phase 1: open_s must be at least 1 s');
    // A signal problem has no signal index: it shows at the signal list of the phase.
    await act(async () => type(container.querySelector('[data-field="phases[0].duration_s"] input')!, ''));
    expect(container.querySelector('[data-field="phases[0].signals"]')?.textContent).toContain('phase 0:');
  });

  it('fr_mod_005_json_tab_changes_the_saved_json', async () => {
    const preset = sample();
    await render(preset);
    await act(async () => button('JSON')?.click());
    const area = container.querySelector('textarea') as HTMLTextAreaElement;
    expect(JSON.parse(area.value)).toEqual(preset);
    const edited = { ...preset, name: 'Edited in JSON' };
    await act(async () => type(area, JSON.stringify(edited)));
    await save();
    expect(saved.at(-1)).toEqual(edited);
    // A text that does not parse shows the core parse problem.
    await act(async () => type(area, '{'));
    expect(container.textContent).toContain('preset JSON is not oosst.preset.v1');
  });

  it('fr_mod_005_timeline_shows_the_total_and_the_signal_times', async () => {
    const preset = sample();
    await render(preset);
    await act(async () => button('Timeline')?.click());
    const { timeline } = JSON.parse(preset_timeline_json(JSON.stringify(preset), '')) as {
      timeline: { total: TimeRange; signals: { at: TimeRange | null }[] };
    };
    const panel = container.querySelector('[role="tabpanel"]');
    expect(panel?.textContent).toContain(formatRange(timeline.total));
    // The random attention delay of the beep drill gives a min and a max.
    expect(panel?.textContent).toMatch(/\d+:\d\d\.\d–\d+:\d\d\.\d/);
    const rows = panel?.querySelectorAll('tbody tr[data-signal]') ?? [];
    expect(rows.length).toBe(timeline.signals.length);
    expect(rows[1]?.textContent).toContain(formatRange(timeline.signals[1].at));
  });

  it('fr_mod_005_station_refusal_shows_the_problems', async () => {
    const refuse = vi.fn(() => {
      throw new Error(
        JSON.stringify({
          error: { code: 'invalid_args', message: 'Invalid preset', details: { problems: ['phase 0: bad'] } },
        }),
      );
    });
    await render(sample(), refuse);
    await save();
    expect(refuse).toHaveBeenCalledOnce();
    expect(container.querySelector('[role="alert"]')?.textContent).toContain('Invalid preset: phase 0: bad');
  });
});
