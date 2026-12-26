import { expect, test, type Page } from '@playwright/test';

const tab = (page: Page, name: string) =>
  page.locator('.view-switch').getByRole('tab', { name, exact: true });

/** The view switcher shows `name` as the current view. */
const shows = (page: Page, name: string) => expect(tab(page, name)).toHaveAttribute('aria-selected', 'true');

/**
 * FR-UI-011: the Back button of the browser, and the back gesture of a
 * tablet, return to the view before. They do not leave the app.
 */
test('FR-UI-011 Back and Forward go through the views', async ({ page }) => {
  await page.goto('/');
  await shows(page, 'Live');
  for (const name of ['History', 'Settings', 'Tools', 'Coach', 'Diagnostics']) {
    await tab(page, name).click();
    await shows(page, name);
  }
  for (const name of ['Coach', 'Tools', 'Settings', 'History', 'Live']) {
    await page.goBack();
    await shows(page, name);
  }
  await page.goForward();
  await shows(page, 'History');
});

test('FR-UI-011 a second click on the same view and a settings group add no step', async ({ page }) => {
  await page.goto('/');
  await tab(page, 'History').click();
  await tab(page, 'History').click();
  await tab(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Station' }).click();
  await expect(page).toHaveURL(/#settings\/station$/);
  await page.goBack();
  await shows(page, 'History');
  await page.goBack();
  await shows(page, 'Live');
});

test('FR-UI-011 a reload shows the same view', async ({ page }) => {
  await page.goto('/');
  for (const name of ['History', 'Settings', 'Tools', 'Coach', 'Diagnostics', 'Live']) {
    await tab(page, name).click();
    await shows(page, name);
    await page.reload();
    await shows(page, name);
  }
});
