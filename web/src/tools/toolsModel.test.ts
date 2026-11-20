/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '../../pkg/oosst_wasm';
import {
  fieldError,
  lensValues,
  reducedDistance,
  tenRingDiameter,
  toolFromHash,
  type ToolDiscipline,
  type ToolTarget,
} from './toolsModel';

const here = dirname(fileURLToPath(import.meta.url));
const data = (name: string) =>
  JSON.parse(readFileSync(resolve(here, '../../../oosst-spec/data', name), 'utf8'));

const disciplines = data('disciplines.json').disciplines as ToolDiscipline[];
const discipline = (id: string) => disciplines.find((item) => item.id === id)!;
const target = (id: string) => data(`targets/${id}.json`) as ToolTarget;

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-TOOL-003 FR-TOOL-002 reduced distance through WASM', () => {
  it('fr_tool_003 gives the spec values for 10 m Air Pistol at 5.0 m with e = 0.7 m', () => {
    const answer = reducedDistance(discipline('10m_air_pistol'), target('issf_10m_air_pistol'), {
      practice_distance_m: 5,
      eye_offset_m: 0.7,
      eye_height_m: 1.6,
    });
    if (!answer.ok) throw new Error(answer.message);
    expect(answer.result.k.toFixed(4)).toBe('0.5327');
    expect(answer.result.card_width_mm.toFixed(1)).toBe('90.6');
    expect(answer.result.black_diameter_mm.toFixed(1)).toBe('31.7');
    expect(answer.result.ten_ring_diameter_mm.toFixed(1)).toBe('6.1');
    expect((answer.result.mounting_height_mm / 1000).toFixed(3)).toBe('1.493');
    expect(answer.result.elevation_deg.toFixed(2)).toBe('-1.07');
    expect(answer.result.max_single_sheet_mm.a4).toBe(10_000);
  });

  it('fr_tool_002 gives the 50 m Rifle Prone example', () => {
    const answer = reducedDistance(discipline('50m_rifle_prone'), target('issf_50m_rifle'), {
      practice_distance_m: 10,
      eye_offset_m: 0.7,
      eye_height_m: 0.3,
    });
    if (!answer.ok) throw new Error(answer.message);
    expect(answer.result.k.toFixed(4)).toBe('0.2110');
    expect((answer.result.mounting_height_mm / 1000).toFixed(3)).toBe('0.395');
    expect(answer.result.elevation_deg.toFixed(2)).toBe('0.51');
  });

  it('fr_tool_003 names the distance field when D is longer than D_nom', () => {
    const answer = reducedDistance(discipline('10m_air_pistol'), target('issf_10m_air_pistol'), {
      practice_distance_m: 12,
      eye_offset_m: 0.7,
      eye_height_m: 1.6,
    });
    expect(answer).toMatchObject({ ok: false, field: 'practice_distance_m' });
  });

  it('fr_tool_003 reads the 10-ring diameter from the target', () => {
    expect(tenRingDiameter(target('issf_10m_air_pistol'))).toBe(11.5);
  });
});

describe('FR-TOOL-004 lens calculator through WASM', () => {
  const camera = { practice_distance_m: 5, eye_offset_m: 0.7, pixel_pitch_um: 3, width_px: 640 };

  it('fr_tool_004 gives the focal length from the black diameter', () => {
    const answer = lensValues(discipline('10m_air_pistol'), target('issf_10m_air_pistol'), {
      ...camera,
      given: { black_px: 100 },
    });
    if (!answer.ok) throw new Error(answer.message);
    expect(answer.result.px_per_mm.toFixed(2)).toBe('1.68');
    expect(answer.result.focal_mm.toFixed(1)).toBe('47.3');
    expect(answer.result.fov_x_mm.toFixed(0)).toBe('381');
    expect(answer.result.black_px_range).toBe('recommended');
  });

  it('fr_tool_004 gives the black diameter from the focal length', () => {
    const answer = lensValues(discipline('10m_air_pistol'), target('issf_10m_air_pistol'), {
      ...camera,
      given: { focal_mm: 50 },
    });
    if (!answer.ok) throw new Error(answer.message);
    expect(answer.result.black_px.toFixed(1)).toBe('105.7');
    expect(answer.result.px_per_mm.toFixed(2)).toBe('1.78');
  });

  it('fr_tool_004 classes a small black diameter', () => {
    const answer = lensValues(discipline('10m_air_pistol'), target('issf_10m_air_pistol'), {
      ...camera,
      given: { black_px: 70 },
    });
    expect(answer.ok && answer.result.black_px_range).toBe('acceptable');
  });
});

describe('FR-TOOL-003 tool inputs and routes', () => {
  it('fr_tool_003 validates the inputs with the settings schema', () => {
    expect(fieldError('tools.eye_height_m', 1.6)).toBeNull();
    expect(fieldError('tools.eye_height_m', 2.5)).not.toBeNull();
    expect(fieldError('tools.practice_distance_m', 0.5)).not.toBeNull();
    expect(fieldError('tools.eye_offset_m', Number.NaN)).not.toBeNull();
  });

  it('fr_tool_003 reads the selected tool from the hash', () => {
    expect(toolFromHash('#tools/reduced')).toBe('reduced');
    expect(toolFromHash('#tools/lens')).toBe('lens');
    expect(toolFromHash('#tools/print')).toBe('print');
    expect(toolFromHash('#tools')).toBe('reduced');
    expect(toolFromHash('#tools/nothing')).toBe('reduced');
    expect(toolFromHash('#history')).toBeNull();
    expect(toolFromHash('')).toBeNull();
  });
});
