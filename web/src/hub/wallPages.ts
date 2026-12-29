/** One row of the wall display: its top edge with the headings above it, and its bottom edge. */
export interface Block {
  top: number;
  bottom: number;
}

/**
 * The scroll position of the next page (FR-HUB-016): the first row that the
 * present page does not show completely, or 0 after the last row. A page
 * never starts with a part of a row.
 */
export function nextPage(blocks: readonly Block[], scrollTop: number, height: number): number {
  // One pixel for the rounding of the browser.
  const next = blocks.find((block) => block.bottom > scrollTop + height + 1);
  if (!next) return 0;
  // A row that is higher than the screen: show its next part.
  return next.top > scrollTop ? next.top : scrollTop + height;
}
