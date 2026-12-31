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

/** Each visible text field or select with a font below 16 px. Safari on a phone zooms the page for such a field. */
export async function zoomingFields(page: Page) {
  return page
    .locator(
      'select, textarea, input:not([type="checkbox"], [type="radio"], [type="range"], [type="color"], [type="file"], [type="hidden"])',
    )
    .evaluateAll((fields) =>
      fields
        .filter((field) => field.checkVisibility() && parseFloat(getComputedStyle(field).fontSize) < 16)
        .map((field) => `${field.tagName} ${field.getAttribute('aria-label') ?? field.className}`),
    );
}

/**
 * The controls that FR-UI-009 does not cover, with the reason. The style
 * check of the web tests (`controlStyle.test.ts`) has the same list.
 */
const EXEMPT = [
  // A tab is navigation (docs/13 §2 and §7), not a control of a row.
  '[role="tab"]',
  // A session of the History list is a list row with several lines of text.
  '.history-session',
  // These buttons show as a link inside a line of text.
  '.link-button',
  '.text-action',
  '.stats-link',
  '.advanced-changed-show',
].join(', ');

export interface Finding {
  control: string;
  height: number;
  fontFamily: string;
  fontSize: string;
}

/** The visible buttons, text and number inputs and selects that do not have the control tokens. */
export async function controlFindings(page: Page): Promise<Finding[]> {
  return page.evaluate((exempt) => {
    const root = getComputedStyle(document.documentElement);
    const height = parseFloat(root.getPropertyValue('--control-height'));
    const probe = document.createElement('span');
    probe.style.fontFamily = 'var(--control-font-family)';
    probe.style.fontSize = 'var(--control-font-size)';
    document.body.append(probe);
    const font = getComputedStyle(probe);
    const [family, size] = [font.fontFamily, font.fontSize];
    probe.remove();
    const findings: Finding[] = [];
    const controls = document.querySelectorAll<HTMLElement>(
      'button, select, input:not([type="checkbox"], [type="radio"], [type="range"], [type="color"], [type="file"], [type="hidden"])',
    );
    for (const control of controls) {
      if (control.closest(exempt)) continue;
      const box = control.getBoundingClientRect();
      const style = getComputedStyle(control);
      if (box.width === 0 || box.height === 0 || style.visibility === 'hidden') continue;
      if (Math.abs(box.height - height) <= 1 && style.fontFamily === family && style.fontSize === size)
        continue;
      const name =
        control.getAttribute('aria-label') ?? control.textContent?.trim().slice(0, 30) ?? control.className;
      findings.push({
        control: `${control.tagName.toLowerCase()}.${[...control.classList].join('.')} "${name}"`,
        height: Math.round(box.height * 10) / 10,
        fontFamily: style.fontFamily,
        fontSize: style.fontSize,
      });
    }
    // Each check box and radio button has the one accent colour.
    probe.style.color = 'var(--lime)';
    document.body.append(probe);
    const accent = getComputedStyle(probe).color;
    probe.remove();
    for (const box of document.querySelectorAll<HTMLElement>('input:is([type="checkbox"], [type="radio"])')) {
      const color = getComputedStyle(box).accentColor;
      if (color !== accent)
        findings.push({
          control: `check box "${box.closest('label')?.textContent?.trim().slice(0, 30)}" ${color}`,
          height: 0,
          fontFamily: '',
          fontSize: '',
        });
    }
    return findings;
  }, EXEMPT);
}
