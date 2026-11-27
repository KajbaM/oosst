import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import {
  addToPatch,
  formDraft,
  formPatch,
  parseSetting,
  resetPatch,
  settingField,
  SETTINGS_FORM_GROUPS,
} from './settingFields';
import { defaultAt } from './settingsSchema';

beforeAll(() => {
  initSync({ module: readFileSync(resolve(__dirname, '../pkg/oosst_wasm_bg.wasm')) });
});

describe('generic settings form fields (FR-SET-001)', () => {
  it('fr_set_001_reads_the_kind_and_range_from_the_schema', () => {
    expect(settingField('kf.q')).toMatchObject({ kind: 'number', min: 0.1, max: 10000, default: 50 });
    expect(settingField('d1.k_close')).toMatchObject({ kind: 'auto', min: 1, max: 31, default: 'auto' });
    expect(settingField('tracking.acquire_downscale')).toMatchObject({
      kind: 'enum',
      options: ['1', '2', '4'],
      numeric: true,
    });
    expect(settingField('session.out_of_window_policy')).toMatchObject({
      kind: 'enum',
      nullable: true,
      options: ['flag', 'zero', 'reject'],
    });
    expect(settingField('trace.store_nonshot').kind).toBe('boolean');
    expect(settingField('station.lane_name')).toMatchObject({ kind: 'text', nullable: true });
    expect(settingField('coach.quick_tags').kind).toBe('list');
  });

  it('fr_set_001_validates_with_the_core_validator', () => {
    expect(parseSetting(settingField('kf.q'), '12.5')).toEqual({ value: 12.5 });
    expect(parseSetting(settingField('kf.q'), '0')).toHaveProperty('errors');
    expect(parseSetting(settingField('kf.q'), 'x')).toHaveProperty('errors');
    // `x-odd` comes from the schema, not from this module.
    expect(parseSetting(settingField('d1.k_open'), '4')).toHaveProperty('errors');
    expect(parseSetting(settingField('d1.k_close'), 'auto')).toEqual({ value: 'auto' });
    expect(parseSetting(settingField('tracking.acquire_downscale'), '4')).toEqual({ value: 4 });
    expect(parseSetting(settingField('session.out_of_window_policy'), '')).toEqual({ value: null });
    expect(parseSetting(settingField('station.lane_name'), '  ')).toEqual({ value: null });
    expect(parseSetting(settingField('coach.quick_tags'), 'late, early ,')).toEqual({
      value: ['late', 'early'],
    });
    expect(parseSetting(settingField('coach.quick_tags'), 'late, late')).toHaveProperty('errors');
  });

  it('fr_set_001_patches_only_changed_valid_values', () => {
    const fields = ['kf.q', 'trace.store_nonshot', 'station.lane_name'].map((path) => settingField(path));
    const station = { kf: { q: 50 }, trace: { store_nonshot: true }, station: { lane_name: null } };
    const draft = formDraft(fields, station);
    expect(draft).toEqual({ 'kf.q': '50', 'trace.store_nonshot': 'true', 'station.lane_name': '' });
    expect(formPatch(fields, station, draft)).toEqual({});
    expect(formPatch(fields, station, { ...draft, 'kf.q': '80', 'station.lane_name': 'Lane A' })).toEqual({
      kf: { q: 80 },
      station: { lane_name: 'Lane A' },
    });
    expect(formPatch(fields, station, { ...draft, 'kf.q': '-1' })).toBeNull();
    expect(resetPatch(fields)).toEqual({
      kf: { q: null },
      trace: { store_nonshot: null },
      station: { lane_name: null },
    });
    const patch: Record<string, unknown> = {};
    addToPatch(patch, 'ui.footer.cpu_warn_pct', 70);
    addToPatch(patch, 'ui.footer.fps_warn_pct', 90);
    expect(patch).toEqual({ ui: { footer: { cpu_warn_pct: 70, fps_warn_pct: 90 } } });
  });

  it('fr_set_001_object_of_numbers_is_one_field_with_parts', () => {
    const field = settingField('metrics.release_quality_weights');
    expect(field.kind).toBe('numbers');
    expect(field.parts).toEqual([
      'a',
      'a_cap',
      'aapdev',
      'aapdev_cap',
      'inward',
      'mr',
      'mr_cap',
      'v',
      'v_cap',
    ]);
    const weights = defaultAt<Record<string, number>>('metrics.release_quality_weights');
    const station = { metrics: { release_quality_weights: weights } };
    const draft = formDraft([field], station);
    expect(formPatch([field], station, draft)).toEqual({});
    const changed = JSON.stringify({ ...weights, v: 3 });
    // The whole object goes in the patch (`x-leaf`).
    expect(formPatch([field], station, { [field.path]: changed })).toEqual({
      metrics: { release_quality_weights: { ...weights, v: 3 } },
    });
    // A part that is not a number is refused by the core validator.
    const bad = JSON.stringify({ ...weights, v: 'x' });
    expect('errors' in parseSetting(field, bad)).toBe(true);
    expect(formPatch([field], station, { [field.path]: bad })).toBeNull();
  });

  it('fr_set_001_each_group_field_accepts_its_default', () => {
    for (const path of SETTINGS_FORM_GROUPS.flatMap((group) => [...group.paths])) {
      const field = settingField(path);
      const draft = formDraft([field], {});
      const text = draft[path] === '' ? formDraft([field], addDefault(path))[path] : draft[path];
      expect(parseSetting(field, text), path).toEqual({ value: defaultAt(path) });
    }
  });
});

function addDefault(path: string): Record<string, unknown> {
  const document: Record<string, unknown> = {};
  addToPatch(document, path, defaultAt(path));
  return document;
}
