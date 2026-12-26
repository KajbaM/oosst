import { expect, test } from '@playwright/test';

/**
 * NFR-PORT-002: a browser that cannot read the script of the app, or that
 * does not get it, shows a text and not an empty page.
 */
test('NFR-PORT-002 a browser that cannot run the app tells the user what to do', async ({ page }) => {
  await page.route('**/assets/*.js', (route) =>
    route.fulfill({ contentType: 'text/javascript', body: 'syntax of a later year' }),
  );
  await page.goto('/');
  const text = page.getByText('OOSST does not start in this browser.');
  // The text does not flash while the app starts.
  await expect(text).toBeHidden();
  await expect(text).toBeVisible({ timeout: 15_000 });
});

test('NFR-PORT-002 the app replaces the text for old browsers', async ({ page }) => {
  await page.goto('/');
  await expect(page.locator('.status-footer')).toBeVisible();
  await expect(page.locator('.no-app')).toHaveCount(0);
});
