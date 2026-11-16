import { describe, expect, it } from 'vitest';
import { scrollRowIntoArea } from './scrollRow';

/** A box with a fixed bounding rectangle. */
function box(top: number, bottom: number, scrollTop = 0) {
  return {
    scrollTop,
    getBoundingClientRect: () => ({ top, bottom }) as DOMRect,
  };
}

describe('FR-REP-002 History list scroll', () => {
  it('fr_rep_002_scroll_row_into_area', () => {
    // Area from y = 100 to y = 400, header 30 px high.
    const area = box(100, 400, 50);
    // A row below the area: scroll down by its overflow only.
    scrollRowIntoArea(area as unknown as HTMLElement, box(420, 450) as unknown as HTMLElement, 30);
    expect(area.scrollTop).toBe(100);
    // A row under the sticky header: scroll up until it is below the header.
    scrollRowIntoArea(area as unknown as HTMLElement, box(110, 140) as unknown as HTMLElement, 30);
    expect(area.scrollTop).toBe(80);
    // A visible row: no scroll.
    scrollRowIntoArea(area as unknown as HTMLElement, box(200, 230) as unknown as HTMLElement, 30);
    expect(area.scrollTop).toBe(80);
  });
});
