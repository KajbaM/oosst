import { expect, test } from '@playwright/test';

// A test can end while a route handler still waits for `route.fetch()`.
// Playwright reports that as an error outside of the tests.
test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});

/**
 * FR-SET-010, FR-DATA-008: the Diagnostics view shows the About data with
 * the licence and the source (AGPL-3.0-or-later §13), and the owner
 * downloads the diagnostics bundle.
 */
test('FR-SET-010 FR-DATA-008 about, licence and the diagnostics bundle', async ({ page, request }) => {
  const about = (await (await request.get('/api/v1/about')).json()) as {
    version: string;
    repository: string | null;
  };
  await page.goto('/');
  await page.getByRole('tab', { name: 'Diagnostics' }).click();
  const section = page.getByRole('region', { name: 'About' });
  await expect(section.locator('[data-field="version"]')).toHaveText(about.version);
  const licence = section.locator('[data-field="license"]').getByRole('link');
  await expect(licence).toHaveText('AGPL-3.0-or-later');
  await expect(licence).toHaveAttribute('href', '/api/v1/about/license');
  const source = section.locator('[data-field="source"]');
  if (about.repository) await expect(source.getByRole('link')).toHaveAttribute('href', about.repository);
  else
    await expect(source).toHaveText('Ask the operator of this station for the source code of this version.');
  const licenceText = await (await request.get('/api/v1/about/license')).text();
  expect(licenceText).toContain('GNU AFFERO GENERAL PUBLIC LICENSE');

  const download = page.waitForEvent('download');
  await page.getByRole('link', { name: 'Download diagnostics bundle' }).click();
  const file = await download;
  expect(file.suggestedFilename()).toBe('oosst-diagnostics.json');
  const path = await file.path();
  const { readFileSync } = await import('node:fs');
  const bundle = JSON.parse(readFileSync(path, 'utf8')) as {
    schema: string;
    about: { license: string };
    log: string[];
  };
  expect(bundle.schema).toBe('oosst.diagnostics_bundle.v1');
  expect(bundle.about.license).toBe('AGPL-3.0-or-later');
  // FR-DATA-010: the bundle has the last lines of the log.
  expect(bundle.log.some((line) => line.includes('station bound'))).toBe(true);
  const log = page.getByRole('region', { name: 'Log diagnostics' });
  await expect(log.locator('code')).toHaveText(/logs[\\/]oosst\.log$/);
});

/** FR-DATA-011: without a running camera, the view shows why nothing is recorded. */
test('FR-DATA-011 no camera images without a camera', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('tab', { name: 'Diagnostics' }).click();
  const card = page.getByRole('region', { name: 'Camera images' });
  await card.getByRole('button', { name: 'Record camera images' }).click();
  await expect(card.getByRole('alert')).toContainText('The camera is not running');
  await expect(card.getByRole('button', { name: 'Download the images' })).toHaveCount(0);
});

/**
 * FR-SET-010: the value column of the Station card has its width also with
 * a permission hint. Before, the hint was an item of the list grid, and each
 * value showed one character for each line.
 */
test('FR-SET-010 the Station card shows each value on one line at 1280×800', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.route('**/api/v1/diagnostics', async (route) => {
    const response = await route.fetch();
    const json = (await response.json()) as { station: Record<string, unknown> };
    json.station.permissions = {
      video: false,
      audio: false,
      missing: ['video', 'audio'],
      hint: 'Give the user access to /dev/video0 and to the sound device, then start the station again.',
    };
    await route.fulfill({ response, json });
  });
  await page.goto('/');
  await page.getByRole('tab', { name: 'Diagnostics' }).click();
  const station = page.getByRole('region', { name: 'Station diagnostics' });
  await expect(station.getByTestId('permission-hint')).toBeVisible();
  const values = await station.locator('dd').evaluateAll((items) =>
    items.map((item) => {
      const box = item.getBoundingClientRect();
      const line = parseFloat(getComputedStyle(item).lineHeight);
      return { text: item.textContent ?? '', width: box.width, lines: Math.round(box.height / line) };
    }),
  );
  expect(values.length).toBeGreaterThan(0);
  for (const value of values) {
    expect(value.width, value.text).toBeGreaterThan(100);
    expect(value.lines, value.text).toBe(1);
  }
  // The versions show in About only.
  await expect(station.locator('dt', { hasText: 'Version' })).toHaveCount(0);
});
