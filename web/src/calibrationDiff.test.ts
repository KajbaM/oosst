import { describe, expect, it } from 'vitest';
import { calibrationDiff } from './calibrationDiff';

describe('FR-SET-005 calibration version diff', () => {
  it('fr_set_005 lists only the changed leaves, sorted by path', () => {
    const before = {
      orientation: { rotate: 0, mirror_h: false },
      roll_deg: 0,
      zero_mm: [0, 0],
      scale: { mode: 'auto', s_locked: null },
    };
    const after = {
      orientation: { rotate: 90, mirror_h: false },
      roll_deg: 0,
      zero_mm: [1.5, -0.5],
      scale: { mode: 'locked', s_locked: 1.7 },
    };
    expect(calibrationDiff(before, after)).toEqual([
      { path: 'orientation.rotate', before: '0', after: '90' },
      { path: 'scale.mode', before: '"auto"', after: '"locked"' },
      { path: 'scale.s_locked', before: 'null', after: '1.7' },
      { path: 'zero_mm', before: '[0,0]', after: '[1.5,-0.5]' },
    ]);
  });

  it('fr_set_005 the first version lists every leaf against nothing', () => {
    expect(calibrationDiff(null, { roll_deg: 2, lens: null })).toEqual([
      { path: 'lens', before: '--', after: 'null' },
      { path: 'roll_deg', before: '--', after: '2' },
    ]);
    expect(calibrationDiff({ a: 1 }, { a: 1 })).toEqual([]);
  });
});
