import { expect, test } from '@playwright/test';
import { openSettings } from './settingsNav';

// A test can end while a route handler still waits for `route.fetch()`.
// Playwright reports that as an error outside of the tests.
test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});

/**
 * Source layer of each setting (FR-SET-012). The settings answers are the
 * real ones with mocked `sources`, so the test never changes the settings
 * of the shared station. The station computes `sources` in its own test
 * (`crates/oosst-station/tests/settings_sources.rs`).
 */
test('FR-SET-012 settings form shows the source layer', async ({ page }) => {
  let sources: Record<string, string> = {
    'storage.compress': 'app',
    'storage.chunk_target_ms': 'equipment',
  };
  await page.route('**/api/v1/settings/app', async (route) => {
    if (route.request().method() === 'PATCH') {
      sources = {};
      const settings = ((await (await route.fetch({ method: 'GET' })).json()) as { settings: unknown })
        .settings;
      return route.fulfill({ json: { settings, sources } });
    }
    const answer = (await (await route.fetch()).json()) as Record<string, unknown>;
    return route.fulfill({ json: { ...answer, sources } });
  });
  await page.goto('/');
  await openSettings(page, 'Station');
  const form = page.getByRole('form', { name: 'Data storage' });
  const source = (key: string) =>
    form
      .locator('.settings-field', { has: page.locator(`[data-setting-key="${key}"]`) })
      .locator('.setting-source');
  await expect(source('storage.compress')).toHaveText('Source: app settings');
  await expect(source('storage.compress')).toHaveAttribute('data-source', 'app');
  await expect(source('storage.chunk_target_ms')).toHaveAttribute('data-source', 'equipment');
  await expect(source('storage.chunk_target_ms')).toContainText('Source: equipment profile');
  // A value from the default shows no source line (FR-SET-001 "One field style").
  await expect(source('storage.stream_flush_ms')).toHaveCount(0);
  // The answer of the reset updates the source lines.
  await form.getByRole('button', { name: 'Reset' }).click();
  await expect(source('storage.compress')).toHaveCount(0);
  await expect(source('storage.chunk_target_ms')).toHaveCount(0);
});
