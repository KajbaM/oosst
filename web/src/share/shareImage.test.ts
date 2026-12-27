import { describe, expect, it } from 'vitest';
import { LOGICAL_SIZE } from '../targetRenderer';
import type { Shot, Target } from '../types';
import { pictureScale } from './shareImage';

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
