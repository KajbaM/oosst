import type { Page } from '@playwright/test';

// Checks of the layout on touch screens (FR-UI-007, NFR-USA-006, FR-HUB-019).

/**
 * True when the page has no horizontal scroll at the viewport width. A
 * mobile browser zooms out a page that is too wide, so the layout width
 * must also be the viewport width.
 */
export const noHorizontalScroll = (page: Page, width: number) =>
  page.evaluate(
    (width) => window.innerWidth === width && document.documentElement.scrollWidth <= width,
    width,
  );

/**
 * Each visible interactive element of `root` that is smaller than 44 px.
 * A checkbox or a radio button in a label has the label as its hit area.
 */
export async function smallTargets(page: Page, root: string) {
  return page.locator(root).evaluateAll((roots) => {
    const selector = [
      'button',
      'select',
      'input:not([type="hidden"])',
      'textarea',
      'summary',
      'a[href]',
      '[role="button"]',
      '[role="tab"]',
      '[tabindex]:not([tabindex="-1"])',
    ].join(',');
    const small: string[] = [];
    for (const element of roots.flatMap((item) => [...item.querySelectorAll<HTMLElement>(selector)])) {
      if (!element.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) continue;
      const input = element instanceof HTMLInputElement ? element : null;
      const label = input && /^(checkbox|radio)$/.test(input.type) ? input.closest('label') : null;
      const box = (label ?? element).getBoundingClientRect();
      if (box.width === 0 && box.height === 0) continue;
      if (Math.round(box.width) < 44 || Math.round(box.height) < 44) {
        const name =
          element.getAttribute('aria-label') ?? element.textContent?.trim().slice(0, 30) ?? element.tagName;
        small.push(
          `${element.tagName.toLowerCase()} "${name}" ${Math.round(box.width)}×${Math.round(box.height)}`,
        );
      }
    }
    return small;
  });
}
