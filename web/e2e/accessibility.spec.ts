import { expect, test, type Page } from '@playwright/test';
import { selectSettingsGroup, SETTINGS_GROUP_NAMES } from './settingsNav';

/**
 * Accessibility pass (docs/20 M9, NFR-USA): every interactive control of
 * each view has an accessible name, so a screen reader can tell what it
 * does. The check uses the accessible-name sources of the controls in this
 * UI: the text, `aria-label`, `aria-labelledby`, `title`, a `label`
 * element, `alt` and the button value.
 */
async function unnamed(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const visible = (element: Element) => {
      const box = (element as HTMLElement).getBoundingClientRect();
      const style = getComputedStyle(element);
      return box.width > 0 && box.height > 0 && style.visibility !== 'hidden' && style.display !== 'none';
    };
    const name = (element: Element): string => {
      const labelledby = element.getAttribute('aria-labelledby');
      if (labelledby)
        return labelledby
          .split(/\s+/)
          .map((id) => document.getElementById(id)?.textContent ?? '')
          .join(' ')
          .trim();
      const label = element.getAttribute('aria-label') ?? element.getAttribute('title') ?? '';
      if (label.trim()) return label.trim();
      if (
        element instanceof HTMLInputElement ||
        element instanceof HTMLSelectElement ||
        element instanceof HTMLTextAreaElement
      ) {
        const labels = element.labels ? Array.from(element.labels).map((item) => item.textContent ?? '') : [];
        if (labels.join('').trim()) return labels.join(' ').trim();
        if (element instanceof HTMLInputElement && ['button', 'submit'].includes(element.type))
          return element.value;
        return '';
      }
      if (element instanceof HTMLImageElement) return element.alt;
      const text = (element.textContent ?? '').trim();
      if (text) return text;
      const image = element.querySelector('img[alt], svg[aria-label]');
      return image?.getAttribute('alt') ?? image?.getAttribute('aria-label') ?? '';
    };
    return Array.from(
      document.querySelectorAll(
        'button, a[href], input:not([type=hidden]), select, textarea, [role=tab], [role=button]',
      ),
    )
      .filter(visible)
      .filter((element) => !name(element))
      .map(
        (element) =>
          `${element.tagName.toLowerCase()}${element.id ? `#${element.id}` : ''}.${(element.getAttribute('class') ?? '').split(' ')[0]}`,
      );
  });
}

for (const view of ['Live', 'Coach', 'Settings', 'History', 'Tools', 'Diagnostics']) {
  test(`M9 accessibility: every control of the ${view} view has a name`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 1000 });
    await page.goto('/');
    await page.getByRole('tab', { name: view, exact: true }).click();
    await page.waitForTimeout(500);
    expect(await unnamed(page)).toEqual([]);
    // FR-SET-013: the Settings view shows one group at a time; check each group.
    if (view === 'Settings') {
      for (const group of SETTINGS_GROUP_NAMES) {
        await selectSettingsGroup(page, group);
        await page.waitForTimeout(500);
        expect(await unnamed(page), group).toEqual([]);
      }
    }
  });
}

test('M9 accessibility: the check finds an unnamed control', async ({ page }) => {
  await page.goto('/');
  await page.evaluate(() => {
    const button = document.createElement('button');
    button.className = 'probe-unnamed';
    button.style.width = '20px';
    button.style.height = '20px';
    document.body.append(button);
  });
  expect(await unnamed(page)).toContain('button.probe-unnamed');
});

test('NFR-USA-003 M9 accessibility: the keyboard reaches the Settings tab, shows the focus ring and opens it', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByRole('tab', { name: 'Live' }).click();
  await page.locator('body').click({ position: { x: 2, y: 2 } });
  // The tabs of the top bar are always present, also while a session runs.
  let found = false;
  for (let step = 0; step < 60 && !found; step += 1) {
    await page.keyboard.press('Tab');
    found = await page.evaluate(
      () =>
        document.activeElement?.getAttribute('role') === 'tab' &&
        document.activeElement.textContent?.trim() === 'Settings',
    );
  }
  expect(found).toBe(true);
  const outline = await page.evaluate(() => getComputedStyle(document.activeElement as Element).outlineStyle);
  expect(outline).toBe('solid');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 1, name: 'Camera', exact: true })).toBeVisible();
});
