import { expect, test, type Page } from '@playwright/test';
import { openSettings, SETTINGS_GROUP_NAMES } from './settingsNav';

/**
 * NFR-USA-004 (WCAG 2.1 SC 1.4.3): each visible text of the main views has a
 * contrast of at least 4.5:1 to its rendered background, or 3:1 for large
 * text, in both themes. `themeTokens.test.ts` checks the colour tokens; this
 * test sees the background that a text really has. The border of each
 * select, text area and text or number input has a contrast of at least 3:1
 * to the field and to the background around it (SC 1.4.11). Disabled controls
 * have no limit (WCAG). The test changes no setting of the station.
 */

interface Scan {
  texts: number;
  controls: number;
  failures: string[];
}

function scan(page: Page): Promise<Scan> {
  return page.evaluate(() => {
    type Colour = [number, number, number, number];
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = 1;
    const context = canvas.getContext('2d', { willReadFrequently: true });
    if (!context) throw new Error('no canvas');
    const parse = (value: string): Colour => {
      context.clearRect(0, 0, 1, 1);
      context.fillStyle = value;
      context.fillRect(0, 0, 1, 1);
      const [r, g, b, a] = context.getImageData(0, 0, 1, 1).data;
      return [r, g, b, a / 255];
    };
    const over = (top: Colour, below: Colour): Colour => {
      const mix = (index: number) => top[index] * top[3] + below[index] * (1 - top[3]);
      return [mix(0), mix(1), mix(2), 1];
    };
    const luminance = ([r, g, b]: Colour) => {
      const [x, y, z] = [r, g, b].map((channel) => {
        const c = channel / 255;
        return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
      });
      return 0.2126 * x + 0.7152 * y + 0.0722 * z;
    };
    const ancestors = (element: Element) => {
      const list: Element[] = [];
      for (let item: Element | null = element; item; item = item.parentElement) list.push(item);
      return list;
    };
    const backgroundOf = (chain: Element[]) =>
      chain
        .map((item) => parse(getComputedStyle(item).backgroundColor))
        .reduceRight<Colour>((below, top) => over(top, below), [255, 255, 255, 1]);
    const contrast = (one: Colour, other: Colour) => {
      const [light, dark] = [luminance(one), luminance(other)].sort((a, b) => b - a);
      return (light + 0.05) / (dark + 0.05);
    };
    const failures = new Set<string>();
    let texts = 0;
    const canvases = [...document.querySelectorAll('canvas')].filter(
      (item) => item !== canvas && item.getBoundingClientRect().width > 1,
    );
    for (const element of document.querySelectorAll('body *')) {
      const text = [...element.childNodes]
        .filter((node) => node.nodeType === Node.TEXT_NODE)
        .map((node) => node.textContent?.trim() ?? '')
        .join(' ')
        .trim();
      const box = element.getBoundingClientRect();
      const style = getComputedStyle(element);
      if (!text || box.width <= 1 || box.height <= 1 || style.visibility === 'hidden') continue;
      if (element.closest('svg, canvas, option, :disabled, [aria-disabled="true"]')) continue;
      if (element.closest('label')?.querySelector(':disabled')) continue;
      const chain = ancestors(element);
      // A picture or a gradient behind a text has no single colour.
      if (chain.some((item) => getComputedStyle(item).backgroundImage !== 'none')) continue;
      // A text over a canvas needs a background of its own: the picture below
      // it has colours of each theme, for example the target paper.
      const canvasBelow = canvases.some((item) => {
        const other = item.getBoundingClientRect();
        const apart =
          box.right <= other.left ||
          box.left >= other.right ||
          box.bottom <= other.top ||
          box.top >= other.bottom;
        const above = chain.slice(
          0,
          chain.findIndex((parent) => parent.contains(item)),
        );
        return !apart && !above.some((part) => parse(getComputedStyle(part).backgroundColor)[3] >= 0.78);
      });
      if (canvasBelow) failures.add(`"${text.slice(0, 40)}" is on a canvas without a background`);
      const background = backgroundOf(chain);
      const colour = parse(style.color);
      colour[3] *= chain.reduce((value, item) => value * Number(getComputedStyle(item).opacity), 1);
      const ratio = contrast(over(colour, background), background);
      const size = parseFloat(style.fontSize);
      const large = size >= 24 || (size >= 18.66 && Number(style.fontWeight) >= 700);
      texts += 1;
      // The colours of the canvas have 8 bits, so allow their rounding.
      if (ratio < (large ? 3 : 4.5) - 0.03) {
        const name = `${element.tagName.toLowerCase()}.${element.getAttribute('class') ?? ''}`;
        failures.add(`${name} "${text.slice(0, 40)}" ${ratio.toFixed(2)}:1`);
      }
    }
    let controls = 0;
    const native = ['checkbox', 'radio', 'range', 'color', 'file', 'hidden'];
    for (const element of document.querySelectorAll('select, textarea, input')) {
      if (native.includes(element.getAttribute('type') ?? '') || element.matches(':disabled')) continue;
      const box = element.getBoundingClientRect();
      const style = getComputedStyle(element);
      if (box.width <= 1 || box.height <= 1 || style.visibility === 'hidden') continue;
      controls += 1;
      const chain = ancestors(element);
      const border = parse(style.borderTopColor);
      const ratio = Math.min(
        ...[chain, chain.slice(1)].map((part) => {
          const background = backgroundOf(part);
          return contrast(over(border, background), background);
        }),
      );
      const width = parseFloat(style.borderTopWidth);
      if (width < 1 || ratio < 3 - 0.03) {
        const name = element.getAttribute('aria-label') ?? element.id ?? '';
        const parent = element.parentElement?.className;
        failures.add(
          `border of ${element.tagName.toLowerCase()} "${name}" in "${parent}" ${ratio.toFixed(2)}:1, ${width} px`,
        );
      }
    }
    return { texts, controls, failures: [...failures] };
  });
}

const tab = (page: Page, name: string) => page.getByRole('tab', { name, exact: true });

/** The views to scan: a name and the steps that open it. */
const VIEWS: [string, (page: Page) => Promise<unknown>][] = [
  ['Live', (page) => page.goto('/')],
  [
    'New session',
    async (page) => {
      await page.getByRole('button', { name: 'New session', exact: true }).first().click();
      await expect(page.getByRole('form', { name: 'New session' })).toBeVisible();
    },
  ],
  ['Coach', (page) => page.goto('/coach')],
  ['History', (page) => tab(page, 'History').click()],
  ['Diagnostics', (page) => tab(page, 'Diagnostics').click()],
  ...SETTINGS_GROUP_NAMES.map((group): (typeof VIEWS)[number] => [
    `Settings ${group}`,
    (page) => openSettings(page, group),
  ]),
  ...['reduced', 'print', 'lens', 'latency'].map((tool): (typeof VIEWS)[number] => [
    `Tools ${tool}`,
    async (page) => {
      // A change of the hash only does not load the page again.
      await page.goto('about:blank');
      await page.goto(`/#tools/${tool}`);
    },
  ]),
];

for (const theme of ['dark', 'light']) {
  test(`NFR-USA-004 each text has a contrast of 4.5:1 and each field border 3:1 in the ${theme} theme`, async ({
    page,
  }) => {
    test.setTimeout(60_000);
    await page.addInitScript((value) => {
      localStorage.setItem('oosst.v1.view.ui.theme', value);
    }, theme);
    const failures: string[] = [];
    let controls = 0;
    for (const [name, open] of VIEWS) {
      await open(page);
      await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
      await expect(tab(page, 'Settings')).toBeVisible();
      // No change of a colour is in progress when the scan reads it.
      await page.addStyleTag({ content: '* { transition: none !important; animation: none !important; }' });
      const result = await scan(page);
      expect(result.texts, name).toBeGreaterThan(20);
      controls += result.controls;
      failures.push(...result.failures.map((failure) => `${name}: ${failure}`));
    }
    expect(failures).toEqual([]);
    expect(controls).toBeGreaterThan(50);
  });
}
