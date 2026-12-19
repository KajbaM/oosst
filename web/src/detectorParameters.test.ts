import { describe, expect, it } from 'vitest';
import {
  PARAMETER_FIELDS,
  parameterDraft,
  parameterFields,
  parameterPatch,
  parameterResetPatch,
  parseParameter,
  type ParameterValues,
} from './detectorParameters';
import { hasMessage } from './i18n';
import { defaultAt, groupKeys } from './settingsSchema';

const field = (path: string) => {
  const found = PARAMETER_FIELDS.find((candidate) => candidate.path === path);
  if (!found) throw new Error(`no field ${path}`);
  return found;
};

const defaults: ParameterValues = {
  d2: defaultAt<Record<string, number | string>>('d2'),
  d3: defaultAt<Record<string, number | string>>('d3'),
};

describe('FR-SET-004 D2 and D3 parameters from the settings schema', () => {
  it('has one field for each d2.* and d3.* schema key', () => {
    expect(parameterFields('d2').map((f) => f.key)).toEqual(groupKeys('d2'));
    expect(parameterFields('d3').map((f) => f.key)).toEqual(groupKeys('d3'));
    expect(PARAMETER_FIELDS.map((f) => f.path).sort()).toEqual([
      'd2.fixed_radius',
      'd2.inlier_tol_pct',
      'd2.min_gradient',
      'd2.ransac_iters',
      'd2.rays',
      'd2.search_band',
      'd3.max_peaks',
      'd3.min_contrast',
      'd3.min_gradient',
    ]);
  });

  it('reads kind, range and default of each field from the schema', () => {
    expect(field('d2.rays')).toMatchObject({ kind: 'integer', min: 24, max: 360, default: 90 });
    expect(field('d2.search_band')).toMatchObject({ kind: 'number', min: 0.1, max: 0.6, default: 0.35 });
    expect(field('d2.fixed_radius')).toMatchObject({
      kind: 'enum',
      options: ['auto', 'on', 'off'],
      default: 'auto',
    });
    expect(field('d3.min_contrast')).toMatchObject({ kind: 'integer', min: 0, max: 255, default: 25 });
  });

  it('has a label and a help text for each field', () => {
    for (const f of PARAMETER_FIELDS) {
      expect(hasMessage(`detection.param.${f.path}`), f.path).toBe(true);
      expect(hasMessage(`detection.param.${f.path}.help`), f.path).toBe(true);
      for (const option of f.options) expect(hasMessage(`detection.param.${f.path}.${option}`)).toBe(true);
    }
  });

  it('checks the input text against the schema type and range', () => {
    expect(parseParameter(field('d2.rays'), '120')).toEqual({ value: 120 });
    expect(parseParameter(field('d2.rays'), '23')).toEqual({ error: 'range' });
    expect(parseParameter(field('d2.rays'), '361')).toEqual({ error: 'range' });
    expect(parseParameter(field('d2.rays'), '90.5')).toEqual({ error: 'integer' });
    expect(parseParameter(field('d2.rays'), '')).toEqual({ error: 'range' });
    expect(parseParameter(field('d2.search_band'), '0.6')).toEqual({ value: 0.6 });
    expect(parseParameter(field('d2.search_band'), 'abc')).toEqual({ error: 'range' });
    expect(parseParameter(field('d2.fixed_radius'), 'on')).toEqual({ value: 'on' });
    expect(parseParameter(field('d2.fixed_radius'), 'maybe')).toEqual({ error: 'range' });
  });

  it('sends only the changed valid values', () => {
    const draft = parameterDraft(defaults);
    expect(draft['d2.rays']).toBe('90');
    expect(parameterPatch(defaults, draft)).toEqual({});
    expect(parameterPatch(defaults, { ...draft, 'd2.rays': '120', 'd3.min_contrast': '40' })).toEqual({
      d2: { rays: 120 },
      d3: { min_contrast: 40 },
    });
    expect(parameterPatch(defaults, { ...draft, 'd2.rays': '120', 'd3.max_peaks': '0' })).toBeNull();
  });

  it('resets each parameter to its schema default with null', () => {
    expect(parameterResetPatch()).toEqual({
      d2: Object.fromEntries(groupKeys('d2').map((key) => [key, null])),
      d3: Object.fromEntries(groupKeys('d3').map((key) => [key, null])),
    });
  });
});
