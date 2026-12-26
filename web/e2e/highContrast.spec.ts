import { expect, test, type Page } from '@playwright/test';
import { openSettings } from './settingsNav';

/**
 * FR-UI-012: the high-contrast mode of the operating system
 * (`forced-colors: active`). The browser removes the background colours, so
 * the selected item, the legends and the bars need rules of their own
 * (`web/src/forcedColors.css`). The test changes no setting of the station.
 */

const background = (page: Page, selector: string) =>
  page
    .locator(selector)
    .filter({ visible: true })
    .evaluateAll((items) => items.map((item) => getComputedStyle(item).backgroundColor));

/** Each visible tab list shows its selected tab, and no other tab, in the selection colour of the palette. */
async function expectSelectedTabs(page: Page) {
  const lists = await page
    .getByRole('tablist')
    .filter({ visible: true })
    .evaluateAll((items) => {
      const probe = document.createElement('i');
      probe.style.cssText = 'forced-color-adjust: none; background-color: SelectedItem';
      document.body.append(probe);
      const selection = getComputedStyle(probe).backgroundColor;
      probe.remove();
      return items.map((list) =>
        [...list.querySelectorAll('[role="tab"]')].map((tab) => ({
          name: tab.textContent,
          selected: tab.getAttribute('aria-selected') === 'true',
          marked: getComputedStyle(tab).backgroundColor === selection,
        })),
      );
    });
  expect(lists.length).toBeGreaterThan(0);
  for (const tabs of lists) {
    expect(tabs.filter((tab) => tab.selected)).toHaveLength(1);
    for (const tab of tabs) expect(tab).toEqual({ ...tab, marked: tab.selected });
  }
}

test('FR-UI-012 the selected item of each view is visible in the high-contrast mode', async ({ page }) => {
  await page.emulateMedia({ forcedColors: 'active', colorScheme: 'dark' });
  for (const address of [
    '/',
    '/coach',
    '/#history',
    '/#settings/sound',
    '/#tools/reduced',
    '/#diagnostics',
  ]) {
    await page.goto('about:blank');
    await page.goto(address);
    await expect(page.locator('.view-switch [aria-selected="true"]').first()).toBeVisible();
    await expectSelectedTabs(page);
  }
  await page.goto('/#tools/lens');
  const [current] = await background(page, '.tools-link[aria-current="page"]');
  expect(await background(page, '.tools-link:not([aria-current])')).not.toContain(current);
});

test('FR-UI-012 legends and bars keep their colours in the high-contrast mode', async ({ page }) => {
  await page.emulateMedia({ forcedColors: 'active', colorScheme: 'dark' });
  await page.goto('/');
  await expect(page.locator('.trace-legend i').first()).toBeVisible();
  const legend = await background(page, '.trace-legend i');
  expect(new Set(legend).size).toBe(legend.length);
  const key = await background(page, '.live-graphs-key i');
  expect(new Set(key).size).toBe(3);
  await openSettings(page, 'Sound');
  const envelope = await page
    .locator('.audio-envelope-legend i')
    .evaluateAll((items) => items.map((item) => getComputedStyle(item).borderLeftColor));
  expect(envelope).toHaveLength(5);
  expect(new Set(envelope).size).toBe(5);
  const track = await background(page, '.audio-meter-track');
  const level = await page
    .locator('.audio-meter-track > span')
    .evaluate((item) => getComputedStyle(item).backgroundColor);
  expect(level).not.toBe(track[0]);
});

test('FR-UI-012 the palette of the operating system selects the theme', async ({ page }) => {
  await page.goto('/');
  const root = page.locator('html');
  const theme = page.getByRole('combobox', { name: 'Theme' });
  await theme.selectOption('dark');
  await expect(root).toHaveAttribute('data-theme', 'dark');
  await page.emulateMedia({ forcedColors: 'active', colorScheme: 'light' });
  await expect(root).toHaveAttribute('data-theme', 'light');
  await expect(theme).toBeDisabled();
  await page.emulateMedia({ forcedColors: 'active', colorScheme: 'dark' });
  await expect(root).toHaveAttribute('data-theme', 'dark');
  await page.emulateMedia({ forcedColors: 'none', colorScheme: 'light' });
  await expect(root).toHaveAttribute('data-theme', 'dark');
  await expect(theme).toBeEnabled();
});
