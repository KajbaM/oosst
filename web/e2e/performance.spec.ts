import { expect, test, type Page } from '@playwright/test';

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

/** The bytes of the UI files of this load on the network, without the API. */
const uiBytes = (page: Page) =>
  page.evaluate(() =>
    [...performance.getEntriesByType('navigation'), ...performance.getEntriesByType('resource')]
      .map((entry) => entry as PerformanceResourceTiming)
      .filter((entry) => !new URL(entry.name).pathname.startsWith('/api/'))
      .reduce((sum, entry) => sum + entry.transferSize, 0),
  );

test('NFR-PERF-012 a UI load moves few bytes and a reload almost none', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('tab', { name: 'Settings' })).toBeVisible();
  const first = await uiBytes(page);
  // `goto` and not `reload`: a reload in a test browser can skip the cache rules.
  await page.goto('/?again');
  await expect(page.getByRole('tab', { name: 'Settings' })).toBeVisible();
  const again = await uiBytes(page);
  test.info().annotations.push({ type: 'ui_bytes', description: `${first} then ${again}` });
  expect(first).toBeGreaterThan(100_000);
  expect(first).toBeLessThanOrEqual(1_200_000);
  expect(again).toBeLessThanOrEqual(100_000);
});
