import { describe, expect, it } from 'vitest';
import { nextPage } from './wallPages';

describe('FR-HUB-016 pages of the wall display', () => {
  // 10 rows of 100 px. Each row needs its heading of 40 px above it.
  const rows = Array.from({ length: 10 }, (_, index) => ({ top: index * 100, bottom: 140 + index * 100 }));

  it('starts each page with the first row that was not complete, then starts again', () => {
    const pages: number[] = [];
    let at = 0;
    do {
      pages.push(at);
      at = nextPage(rows, at, 450);
    } while (at !== 0 && pages.length < 20);
    // Each page shows 4 complete rows: 40 + 4 × 100 ≤ 450.
    expect(pages).toEqual([0, 400, 800]);
  });

  it('stays at the top when all rows are visible', () => {
    expect(nextPage(rows, 0, 1_100)).toBe(0);
    expect(nextPage([], 0, 500)).toBe(0);
  });

  it('shows the next part of a row that is higher than the screen', () => {
    const high = [
      { top: 0, bottom: 1_000 },
      { top: 1_000, bottom: 1_100 },
    ];
    expect(nextPage(high, 0, 400)).toBe(400);
    expect(nextPage(high, 400, 400)).toBe(800);
    expect(nextPage(high, 800, 400)).toBe(0);
  });
});
