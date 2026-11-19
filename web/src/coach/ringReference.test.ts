import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import apTarget from '../../../oosst-spec/data/targets/issf_10m_air_pistol.json';
import arTarget from '../../../oosst-spec/data/targets/issf_10m_air_rifle.json';
import { initSync } from '../../pkg/oosst_wasm';
import { ringReferenceDistances } from './ringReference';

// The helper calls the core scoring thresholds through WASM (A2).
beforeAll(() => {
  initSync({ module: readFileSync(resolve(__dirname, '../../pkg/oosst_wasm_bg.wasm')) });
});

const distances = (target: object, projectileMm: number) =>
  ringReferenceDistances(target, projectileMm).map(({ score, distance_mm }) => [
    score,
    Number(distance_mm.toFixed(6)),
  ]);

describe('FR-COACH-004 live graphs', () => {
  it('fr_coach_004_ring_reference_distances', () => {
    // Outward gauging: the ring radius plus the projectile radius.
    // 10 m air pistol: 11.5 / 2 + 4.5 / 2 = 8.0 mm, 27.5 / 2 + 4.5 / 2 = 16.0 mm.
    expect(distances(apTarget, 4.5)).toEqual([
      [10, 8],
      [9, 16],
    ]);
    // 10 m air rifle: 0.5 / 2 + 2.25 = 2.5 mm, 5.5 / 2 + 2.25 = 5.0 mm.
    expect(distances(arTarget, 4.5)).toEqual([
      [10, 2.5],
      [9, 5],
    ]);
    // The session projectile moves the lines (FR-SCO-006).
    expect(distances(apTarget, 5.6)).toEqual([
      [10, 8.55],
      [9, 16.55],
    ]);
    // Inward gauging: the ring radius minus the projectile radius.
    expect(distances({ ...apTarget, gauging: 'inward' }, 4.5)).toEqual([
      [10, 3.5],
      [9, 11.5],
    ]);
    // Only the rings that the target defines give a line.
    const noNine = { ...apTarget, rings: apTarget.rings.filter((ring) => ring.score !== 9) };
    expect(distances(noNine, 4.5)).toEqual([[10, 8]]);
    // A projectile or a target that is not valid gives no line.
    expect(distances(apTarget, 0)).toEqual([]);
    expect(distances(apTarget, Number.NaN)).toEqual([]);
    expect(distances({ id: 'broken' }, 4.5)).toEqual([]);
  });
});
