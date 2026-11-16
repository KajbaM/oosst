/**
 * Scrolls `area` so that `row` is fully visible in it (FR-REP-002, docs/13
 * §6.1). Only `area.scrollTop` changes: the page does not scroll, as it
 * does with `scrollIntoView`. `headerPx` is the height of the sticky header
 * row that covers the top of the area.
 */
export function scrollRowIntoArea(area: HTMLElement, row: HTMLElement, headerPx = 0) {
  const view = area.getBoundingClientRect();
  const box = row.getBoundingClientRect();
  const top = view.top + headerPx;
  if (box.top < top) area.scrollTop -= top - box.top;
  else if (box.bottom > view.bottom) area.scrollTop += box.bottom - view.bottom;
}
