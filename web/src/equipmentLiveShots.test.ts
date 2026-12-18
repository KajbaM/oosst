/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import { liveShotsLabel } from './EquipmentProfiles';

const here = dirname(fileURLToPath(import.meta.url));

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-PRO-002 gun type gives the live fire mode', () => {
  it('fr_pro_002_equipment_form_names_the_live_fire_mode', () => {
    expect(liveShotsLabel('air_rifle')).toBe('Live shots: air');
    expect(liveShotsLabel('air_pistol')).toBe('Live shots: air');
    expect(liveShotsLabel('other')).toBe('Live shots: air');
    expect(liveShotsLabel('pistol_22')).toBe('Live shots: cartridge');
    expect(liveShotsLabel('rifle_22')).toBe('Live shots: cartridge');
    expect(liveShotsLabel('pistol_cf')).toBe('Live shots: cartridge');
  });
});
