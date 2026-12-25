import { readdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync, validate_preset_json } from '../pkg/oosst_wasm';
import { t } from './i18n';
import {
  PHASE_FIELDS,
  PRESET_FIELDS,
  SIGNAL_FIELDS,
  SIGNAL_VALUES,
  WINDOW_TYPES,
  choiceLabel,
  controls,
  fieldKeys,
  fieldText,
  fieldValue,
  formatRange,
  getAt,
  groupProblems,
  mergePatch,
  newPhase,
  problemField,
  setAt,
  signalValueLabel,
  toggleFlag,
  windowsOfType,
  type Control,
  type JsonObject,
  type PresetProblem,
} from './presetForm';

// The editor validates through the shared core in WASM (A2), as in the browser.
beforeAll(() => {
  initSync({ module: readFileSync(resolve(__dirname, '../pkg/oosst_wasm_bg.wasm')) });
});

const presetDir = resolve(__dirname, '../../data/presets');
const bundled = readdirSync(presetDir)
  .filter((name) => name.endsWith('.json'))
  .map((name) => JSON.parse(readFileSync(resolve(presetDir, name), 'utf8')) as JsonObject);

/** One preset with a phase of each window type and with signals. */
function sample(): JsonObject {
  const byId = (id: string) => bundled.find((preset) => preset.id === id) as JsonObject;
  const phases = (id: string) => byId(id).phases as JsonObject[];
  return {
    ...byId('issf_10m_ap_qualification'),
    notes: 'Sample',
    phases: [
      ...phases('issf_10m_ap_qualification'),
      phases('drill_shot_after_beep')[0],
      phases('drill_duel_cycles').find((phase) => phase.windows !== null) as JsonObject,
      phases('issf_10m_final').find((phase) => phase.windows !== null) as JsonObject,
    ],
  };
}

/** A text that changes the value of `control` to a new value. */
function newText(control: Control, doc: JsonObject): string {
  const { field } = control;
  const current = fieldText(field, getAt(doc, control.path));
  if (field.kind === 'choice' || field.kind === 'toggle') {
    return (field.choices ?? []).find((choice) => choice !== current) ?? '';
  }
  if (field.kind === 'boolean') return current === 'true' ? 'false' : 'true';
  return current === '2' ? '3' : '2';
}

describe('FR-MOD-005 preset editor form model', () => {
  it('fr_mod_005_form_text_round_trip_keeps_each_bundled_preset', () => {
    expect(bundled.length).toBe(14);
    for (const preset of bundled) {
      for (const control of controls(preset)) {
        const value = getAt(preset, control.path);
        if (control.field.kind === 'flags') {
          for (const flag of control.field.choices ?? []) {
            const twice = toggleFlag(toggleFlag(value, flag), flag);
            expect(new Set(twice as string[])).toEqual(new Set(value as string[]));
          }
          continue;
        }
        const back = fieldValue(control.field, fieldText(control.field, value), value);
        expect(setAt(preset, control.path, back), `${String(preset.id)} ${control.path}`).toEqual(preset);
      }
    }
  });

  it('fr_mod_005_each_control_changes_only_its_json_field', () => {
    const doc = sample();
    for (const control of controls(doc)) {
      const before = getAt(doc, control.path);
      const value =
        control.field.kind === 'flags'
          ? toggleFlag(before, 'manual')
          : fieldValue(control.field, newText(control, doc), before);
      const next = setAt(doc, control.path, value);
      expect(getAt(next, control.path), control.path).not.toEqual(before);
      // Only this field changed: restoring it gives the first document.
      expect(setAt(next, control.path, before), control.path).toEqual(doc);
    }
  });

  it('fr_mod_005_controls_cover_every_field_of_the_preset_schema', () => {
    const schema = JSON.parse(
      readFileSync(resolve(__dirname, '../../schemas/preset.v1.schema.json'), 'utf8'),
    ) as {
      properties: Record<string, unknown>;
      $defs: {
        signal: { properties: Record<string, unknown> };
        phase: {
          properties: Record<string, unknown> & {
            windows: { oneOf: { properties?: Record<string, { items?: { properties?: object } }> }[] };
          };
        };
      };
    };
    const doc = sample();
    const keys = new Set(controls(doc).map((control) => control.path.replace(/\[\d+\]/g, '[]')));
    // `schema`, `id` and `phases` are not form fields: the station keeps the id.
    for (const key of Object.keys(schema.properties)) {
      if (!['schema', 'id', 'phases'].includes(key)) expect(keys).toContain(key);
    }
    for (const key of Object.keys(schema.$defs.phase.properties)) {
      if (key === 'windows' || key === 'signals') continue;
      expect(keys).toContain(`phases[].${key}`);
    }
    for (const key of Object.keys(schema.$defs.signal.properties)) {
      expect(keys).toContain(`phases[].signals[].${key}`);
    }
    for (const variant of schema.$defs.phase.properties.windows.oneOf) {
      for (const [key, property] of Object.entries(variant.properties ?? {})) {
        if (key === 'type') continue;
        if (key === 'stages') {
          for (const stageKey of Object.keys(property.items?.properties ?? {})) {
            expect(keys).toContain(`phases[].windows.stages[].${stageKey}`);
          }
        } else {
          expect(keys).toContain(`phases[].windows.${key}`);
        }
      }
    }
  });

  it('fr_mod_005_field_text_converts_durations_lists_and_empty_values', () => {
    const doc = sample();
    const control = (path: string) => controls(doc).find((item) => item.path === path) as Control;
    const openS = control('phases[2].windows.open_s').field;
    expect(fieldValue(openS, '4-8', 10)).toEqual({ random: [4, 8] });
    expect(fieldText(openS, { random: [4, 8] })).toBe('4-8');
    expect(fieldValue(openS, '0.5', 10)).toBe(0.5);
    // The decimal keypad of a phone has only the separator of its region.
    expect(fieldValue(openS, '0,5', 10)).toBe(0.5);
    expect(fieldValue(openS, '4,5-8', 10)).toEqual({ random: [4.5, 8] });
    // A text that is not a number goes to the core as it is: the core parser reports it.
    expect(fieldValue(openS, 'ten', 10)).toBe('ten');
    expect(fieldValue(openS, '', 10)).toBeUndefined();
    const duration = control('phases[0].duration_s').field;
    expect(fieldValue(duration, '', 900)).toBeNull();
    const maxShots = control('phases[1].max_shots').field;
    expect(fieldValue(maxShots, '', 60)).toBeNull();
    const elimination = control('phases[4].windows.elimination_after_shots').field;
    expect(fieldValue(elimination, '12, 14', [])).toEqual([12, 14]);
    const discipline = control('discipline').field;
    expect(fieldValue(discipline, '10m_air_pistol, 10m_air_rifle', '*')).toEqual([
      '10m_air_pistol',
      '10m_air_rifle',
    ]);
    expect(fieldValue(discipline, '10m_*', ['a'])).toEqual(['10m_*']);
    expect(fieldValue(discipline, '10m_*', '*')).toBe('10m_*');
    const start = control('start').field;
    expect(fieldValue(start, '', 'manual')).toBeUndefined();
    const notes = control('notes').field;
    expect(fieldValue(notes, '', 'Sample')).toBeUndefined();
    expect(toggleFlag(['time', 'manual'], 'shots')).toEqual(['time', 'manual', 'shots']);
    expect(toggleFlag(['time', 'manual'], 'time')).toEqual(['manual']);
  });

  it('fr_mod_005_problem_paths_map_to_the_nearest_field', () => {
    const doc = sample();
    const keys = fieldKeys(doc);
    expect(problemField('phases[2].windows.open_s', keys)).toBe('phases[2].windows.open_s');
    expect(problemField('phases[1].end_when', keys)).toBe('phases[1].end_when');
    // Paths without an index go to the list of the phase.
    expect(problemField('phases[0].signals', keys)).toBe('phases[0].signals');
    expect(problemField('phases[4].windows.stages[].shots', keys)).toBe('phases[4].windows.stages');
    expect(problemField('phases[9].label', keys)).toBe('phases');
    expect(problemField('schema', keys)).toBe('');
    expect(problemField(null, keys)).toBe('');

    // The core problem text, with its path, comes from the WASM validator.
    const bad = setAt(setAt(doc, 'phases[2].windows.open_s', 0.5), 'phases[1].max_shots', null);
    const result = JSON.parse(validate_preset_json(JSON.stringify(bad))) as {
      ok: boolean;
      problems: PresetProblem[];
    };
    expect(result.ok).toBe(false);
    const grouped = groupProblems(result.problems, bad);
    expect(grouped.get('phases[2].windows.open_s')?.[0]).toContain('open_s must be at least 1 s');
    expect(grouped.get('phases[1].end_when')?.[0]).toContain('shot limit is missing');
  });

  it('fr_mod_005_templates_validate_and_merge_patch_removes_fields', () => {
    const base = bundled.find((preset) => preset.id === 'free_training') as JsonObject;
    for (const type of ['series', 'duel', 'final_series']) {
      const phase = {
        ...newPhase(1),
        kind: 'timed_series',
        end_when: ['time'],
        windows: windowsOfType(type),
      };
      const doc = { ...base, phases: [...(base.phases as JsonObject[]), phase] };
      expect(JSON.parse(validate_preset_json(JSON.stringify(doc))), type).toEqual({ ok: true, problems: [] });
    }
    const original = { ...base, notes: 'x' };
    const edited = { ...base, name: 'B' };
    expect(mergePatch(original, edited)).toEqual({ ...edited, notes: null });
  });

  it('fr_mod_005_timeline_times_show_min_and_max', () => {
    expect(formatRange({ min_us: 4_000_000, max_us: 4_000_000 })).toBe('0:04.0');
    expect(formatRange({ min_us: 4_000_000, max_us: 8_000_000 })).toBe('0:04.0–0:08.0');
    expect(formatRange({ min_us: 5_400_000_000, max_us: 5_400_000_000 })).toBe('90:00.0');
    expect(formatRange(null)).toBe('—');
  });

  it('fr_ui_005_each_choice_and_signal_value_has_a_catalogue_label', () => {
    const lists: [string, readonly string[]][] = [
      ...[...PRESET_FIELDS, ...PHASE_FIELDS, ...SIGNAL_FIELDS]
        .filter((field) => field.choices)
        .map((field): [string, readonly string[]] => [field.key, field.choices ?? []]),
      ['windows', WINDOW_TYPES],
    ];
    expect(lists.map(([key]) => key).sort()).toEqual([
      'at',
      'end_when',
      'kind',
      'out_of_window_policy',
      'scoring_totals',
      'shot_kind',
      'start',
      'type',
      'windows',
    ]);
    for (const [key, choices] of lists) {
      const labels = choices.filter(Boolean).map((choice) => {
        const label = choiceLabel(key, choice);
        expect(label, `${key} ${choice}`).toBeDefined();
        expect(t(label!), `${key} ${choice}`).not.toBe(choice);
        return t(label!);
      });
      // Each choice of a list has its own label.
      expect(new Set(labels).size, key).toBe(labels.length);
    }
    for (const [type, values] of Object.entries(SIGNAL_VALUES)) {
      for (const value of values) {
        const label = signalValueLabel(type, value);
        expect(label, `${type} ${value}`).toBe(`signals.${type}.${value}`);
        expect(t(label!)).not.toBe(value);
      }
    }
    // A term that has a label in the catalogue keeps that label.
    expect(choiceLabel('start', 'auto')).toBe('presets.start.auto');
    expect(choiceLabel('start', 'manual')).toBe('presets.start.manual');
    expect(signalValueLabel('voice', 'change_target')).toBe('signals.voice.change_target');
    expect(signalValueLabel('light', 'green')).toBe('signals.light.green');
    expect(choiceLabel('kind', 'unknown')).toBeUndefined();
    expect(signalValueLabel('voice', 'unknown')).toBeUndefined();
  });
});
