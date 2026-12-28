import { describe, expect, it } from 'vitest';
import { LOGICAL_SIZE } from '../targetRenderer';
import type { Shot, Target } from '../types';
import { labelStarts, pictureScale } from './shareImage';

const target = {
  black: { diameter_mm: 59.5 },
  rings: [{ diameter_mm: 155.5 }, { diameter_mm: 11.5 }],
} as unknown as Target;
const shot = (x_mm: number, y_mm: number) => ({ x_mm, y_mm }) as Shot;

describe('FR-REP-010 picture of the share image', () => {
  it('fr_rep_010 shows the highest shot and the black in a panel that is not a square', () => {
    for (const visible of [936, 734, 584]) {
      // The distance from the centre of the panel, pixels.
      const pixels = (shots: Shot[], mm: number) =>
        (mm * pictureScale({ target, shots, trace: null }, 936, visible) * 936) / LOGICAL_SIZE;
      // The shot has a radius of 2.25 mm.
      expect(pixels([shot(0, 0), shot(0, 32)], 32 + 2.25)).toBeLessThan(visible / 2);
      expect(pixels([shot(0, 0)], 59.5 / 2)).toBeLessThan(visible / 2);
    }
  });
});

describe('FR-REP-011 labels below the scale of a competition', () => {
  it('fr_rep_011 no label covers another one, and the first ones stay', () => {
    // Enough space: each label is below its mark, and the last ones stay inside.
    const best = { width: 40, center: 900 };
    const average = { width: 140, center: 500 };
    expect(labelStarts([best, average, { width: 40, center: 0 }], 0, 900)).toEqual([860, 430, 0]);
    // The average is near the best score: it moves to the left.
    expect(labelStarts([best, { width: 140, center: 860 }], 0, 900)).toEqual([860, 704]);
    // No space for the lowest score.
    expect(labelStarts([best, { width: 140, center: 60 }, { width: 40, center: 0 }], 0, 900)).toEqual([
      860,
      0,
      null,
    ]);
  });
});
