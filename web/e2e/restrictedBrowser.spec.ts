import { expect, test, type Page } from '@playwright/test';

/**
 * FR-UI-014: a browser that blocks site data, and a page without HTTPS. The
 * tests change no setting of the station.
 */

const blockStorage = (page: Page) =>
  page.addInitScript(() => {
    Object.defineProperty(window, 'localStorage', {
      get() {
        throw new DOMException('Access is denied for this document.', 'SecurityError');
      },
    });
  });

test('FR-UI-014 view settings work until a reload when the browser blocks site data', async ({ page }) => {
  await blockStorage(page);
  await page.goto('/');
  const theme = page.getByRole('combobox', { name: 'Theme' });
  const before = await theme.inputValue();
  const other = before === 'dark' ? 'light' : 'dark';
  await theme.selectOption(other);
  await expect(theme).toHaveValue(other);
  await expect(page.locator('html')).toHaveAttribute('data-theme', other);
  await page.getByRole('tab', { name: 'Diagnostics', exact: true }).click();
  await expect(
    page.getByText('blocked; view settings last until the page loads again').first(),
  ).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('data-theme', other);
});

test('FR-UI-014 a browser that blocks site data sends no pairing request', async ({ page }) => {
  await blockStorage(page);
  const requests: string[] = [];
  page.on('request', (request) => {
    if (/\/api\/v1\/(pairing|claim)/.test(request.url())) requests.push(request.url());
  });
  await page.goto('/pair#t=one-time-token');
  await expect(page.getByRole('heading', { name: 'This browser blocks site data' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Pair' })).toHaveCount(0);
  expect(requests).toEqual([]);
  // The one-time token stays in the address, so a reload can use it.
  expect(new URL(page.url()).hash).toBe('#t=one-time-token');
});

test('FR-UI-014 copies the diagnostics without HTTPS', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'clipboard', { value: undefined });
  });
  await page.goto('/#diagnostics');
  await page.getByRole('button', { name: 'Copy diagnostics' }).click();
  await expect(page.getByRole('button', { name: 'Copied' })).toBeVisible();
  await expect(page.locator('.copy-source')).toHaveCount(0);
  await page.getByRole('tab', { name: 'History', exact: true }).click();
  const filter = page.getByRole('searchbox', { name: 'Filter sessions' });
  await filter.focus();
  await page.keyboard.press('ControlOrMeta+v');
  await expect(filter).toHaveValue(/"station":.*"storage_available": true/);
});
