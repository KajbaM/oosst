import { expect, test } from '@playwright/test';

/**
 * NFR-PERF-008 (docs/05): the UI loads in 2 s or less from the local
 * station. The time runs from the start of the navigation until the tabs
 * of the main view show.
 */
test('NFR-PERF-008 the UI loads within 2 s on localhost', async ({ page }) => {
  const started = Date.now();
  await page.goto('/');
  await expect(page.getByRole('tab', { name: 'Settings' })).toBeVisible();
  const loaded = Date.now() - started;
  test.info().annotations.push({ type: 'load_ms', description: String(loaded) });
  expect(loaded).toBeLessThanOrEqual(2000);
});
