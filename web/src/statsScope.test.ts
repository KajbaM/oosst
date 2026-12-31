/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import type { Shot } from './types';
import { scopeOptions, scopedShots } from './statsScope';

beforeAll(() => {
  const here = dirname(fileURLToPath(import.meta.url));
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

const shot = (number: number, run: number, kind: Shot['kind'], series: number, status = 'valid'): Shot => ({
  number,
  t_us: number * 1_000_000,
  x_mm: 0,
  y_mm: 0,
  score_int: 10,
  score_tenths: 100,
  inner_ten: false,
  kind,
  status: status as Shot['status'],
  run,
  series_index: series,
});

const shots = [
  shot(1, 0, 'sighter', 1),
  shot(2, 0, 'sighter', 1),
  shot(3, 1, 'match', 1),
  shot(4, 1, 'match', 1, 'deleted'),
  shot(5, 1, 'match', 2),
];

describe('FR-PAR-007 statistics scope', () => {
  it('fr_par_007 lists the result, the session, each series, each phase and the ticked shots', () => {
    expect(scopeOptions(shots, true).map((option) => option.value)).toEqual([
      'result',
      'session',
      'series:0|sighter|1',
      'series:1|match|1',
      'series:1|match|2',
      'phase:0',
      'phase:1',
      'ticked',
    ]);
    // Without ticked shots there is no ticked scope.
    expect(scopeOptions(shots, false).map((option) => option.value)).not.toContain('ticked');
  });

  it('fr_par_007 gives the name of a phase, also when two phases have the same name', () => {
    const phase = (run: number, label: string) => ({ run, phase_index: run, label, by_kind: {} });
    const labels = (names: string[]) =>
      scopeOptions(
        shots,
        false,
        names.map((name, run) => phase(run, name)),
      )
        .slice(2)
        .map((option) => option.label);
    expect(labels(['Sighting', 'Match'])).toEqual([
      'Phase 1 (Sighting), Sighter series 1',
      'Phase 2 (Match), Match series 1',
      'Phase 2 (Match), Match series 2',
      'Phase 1 (Sighting)',
      'Phase 2 (Match)',
    ]);
    expect(labels(['Series', 'Series']).slice(-2)).toEqual(['Phase 1 (Series)', 'Phase 2 (Series)']);
    // An older session has no summary.
    expect(labels([]).at(-1)).toBe('Phase 2');
  });

  it('fr_sco_005 has the result scope only when the session has other shots', () => {
    const match = shots.filter((item) => item.kind === 'match');
    expect(scopeOptions(match, false)[0].value).toBe('session');
    const numbers = scopedShots(shots, 'result', []).map((item) => item.number);
    expect(numbers).toEqual([3, 5]);
    // A session with only sighters shows its sighters.
    const sighters = shots.filter((item) => item.kind === 'sighter');
    expect(scopedShots(sighters, 'result', [])).toHaveLength(2);
  });

  it('fr_par_007 gives the valid shots of each scope', () => {
    const numbers = (value: string, ticked: number[] = []) =>
      scopedShots(shots, value, ticked).map((item) => item.number);
    expect(numbers('session')).toEqual([1, 2, 3, 5]);
    expect(numbers('series:1|match|1')).toEqual([3]);
    expect(numbers('phase:1')).toEqual([3, 5]);
    expect(numbers('ticked', [1, 4, 5])).toEqual([1, 5]);
    // An unknown scope value falls back to the session.
    expect(numbers('series:9|match|9')).toEqual([]);
    expect(numbers('nonsense')).toEqual([1, 2, 3, 5]);
  });
});
