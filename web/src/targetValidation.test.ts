/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync, validate_target_json } from '../pkg/oosst_wasm';

const here = dirname(fileURLToPath(import.meta.url));

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-SCO-008 target validation in the core', () => {
  it('fr_sco_008_core_accepts_a_target_and_refuses_a_bad_one', () => {
    const text = readFileSync(
      resolve(here, '../../oosst-spec/data/targets/issf_10m_air_pistol.json'),
      'utf8',
    );
    const document = JSON.parse(text) as { id: string; name: string; black: { diameter_mm: number } };
    expect(
      JSON.parse(validate_target_json(JSON.stringify({ ...document, id: 'custom_x', name: 'Club' }))),
    ).toEqual({
      ok: true,
      result: { name: 'Club' },
    });
    const bad = JSON.parse(
      validate_target_json(JSON.stringify({ ...document, black: { diameter_mm: -1 } })),
    ) as { ok: boolean; message: string };
    expect(bad.ok).toBe(false);
    expect(bad.message.length).toBeGreaterThan(0);
  });
});
