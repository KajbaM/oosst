import { describe, expect, it } from 'vitest';
import { rowLayout } from './resultsImage';

describe('FR-HUB-018 rows of the results image', () => {
  const used = (shown: number, height: number) => (shown + Math.min(shown, 3) * 0.45) * height;

  it('shows all rows of a short list, with a limit of the height', () => {
    expect(rowLayout(1, 1, 800)).toEqual({ shown: 1, height: 112 });
    const eight = rowLayout(8, 3, 800);
    expect(eight.shown).toBe(8);
    expect(used(8, eight.height)).toBeCloseTo(800);
  });

  it('keeps the space for the number of the other rows of a long list', () => {
    for (const space of [700, 850, 1100]) {
      const { shown, height } = rowLayout(60, 3, space);
      expect(shown).toBeLessThan(60);
      expect(height).toBeGreaterThanOrEqual(68);
      expect(used(shown, height)).toBeLessThanOrEqual(space - 56 + 0.001);
    }
  });

  it('has a large row for each shooter of a shared place', () => {
    const { shown, height } = rowLayout(4, 4, 400);
    expect(shown).toBe(4);
    expect(4 * 1.45 * height).toBeCloseTo(400);
  });

  it('gives a layout for an empty list', () => {
    expect(rowLayout(0, 0, 800).shown).toBe(0);
  });
});
