/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';
import { openSettings, selectSettingsGroup } from './settingsNav';

/**
 * Settings file section (FR-SET-011). The import routes are mocked, so the
 * test never changes the settings of the shared station. The station
 * behaviour has its own tests (`crates/oosst-station/tests/settings_transfer.rs`).
 */

test('FR-SET-011 settings file export, refused import and confirmed import', async ({ page }) => {
  const imports: string[] = [];
  await page.route(/\/api\/v1\/settings\/import/, (route) => {
    const url = new URL(route.request().url());
    const body = route.request().postData() ?? '';
    imports.push(
      `${url.searchParams.get('dry_run') ?? 'apply'}:${(JSON.parse(body) as { name?: string }).name}`,
    );
    if (body.includes('"bad"'))
      return route.fulfill({
        status: 400,
        json: {
          error: {
            code: 'invalid_args',
            message: 'The settings file has 2 problem(s)',
            details: { problems: ['settings: followthrough_ms too small', 'presets[0]: no phase'] },
          },
        },
      });
    return route.fulfill({
      json: {
        changed_keys: ['metrics.followthrough_ms'],
        presets: { add: 1, skip: 0 },
        equipment: { add: 0, skip: 1 },
        dry_run: url.searchParams.get('dry_run') === 'true',
      },
    });
  });
  await page.goto('/');
  await openSettings(page, 'Station');
  const band = page.getByRole('region', { name: 'Settings file' });
  // Export downloads the station file with the equipment profiles.
  await band.getByLabel('Include equipment profiles').check();
  const [file] = await Promise.all([
    page.waitForEvent('download'),
    band.getByRole('button', { name: 'Export settings' }).click(),
  ]);
  expect(file.suggestedFilename()).toBe('oosst-settings.json');
  const exported = JSON.parse(readFileSync(await file.path(), 'utf8')) as {
    schema: string;
    equipment?: unknown[];
  };
  expect(exported.schema).toBe('oosst.settings_export.v1');
  expect(Array.isArray(exported.equipment)).toBe(true);
  // A refused file shows every problem and asks no confirmation.
  await band.getByLabel('Import settings').setInputFiles({
    name: 'bad.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify({ name: 'bad' })),
  });
  await expect(band.getByRole('alert').locator('li')).toHaveText([
    'settings: followthrough_ms too small',
    'presets[0]: no phase',
  ]);
  await expect(band.getByRole('dialog')).toHaveCount(0);
  // A text that is not JSON is refused before the station.
  await band.getByLabel('Import settings').setInputFiles({
    name: 'broken.json',
    mimeType: 'application/json',
    buffer: Buffer.from('{'),
  });
  await expect(band.getByRole('alert')).toHaveText('The file is not a JSON file.');
  // A valid file shows the dry-run summary; Cancel applies nothing.
  const good = {
    name: 'good.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify({ name: 'good' })),
  };
  await band.getByLabel('Import settings').setInputFiles(good);
  const dialog = band.getByRole('dialog', { name: 'Confirm the settings import' });
  await expect(dialog.locator('li')).toHaveText([
    '1 setting changes: metrics.followthrough_ms',
    'Presets: 1 to add, 0 already stored',
    'Equipment profiles: 0 to add, 1 already stored',
  ]);
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(dialog).toHaveCount(0);
  // Import after the confirmation.
  await band.getByLabel('Import settings').setInputFiles(good);
  await band.getByRole('dialog').getByRole('button', { name: 'Import' }).click();
  await expect(band.getByRole('status')).toHaveText('The settings file is imported.');
  expect(imports).toEqual(['true:bad', 'true:good', 'true:good', 'apply:good']);
});

/** The page tells the reason and sends no request (NFR-SEC-003). */
test('NFR-SEC-003 a wrong file in an import gives the reason', async ({ page }) => {
  const sent: string[] = [];
  page.on('request', (request) => {
    if (request.method() === 'POST' && request.url().includes('/import')) sent.push(request.url());
  });
  const photo = { name: 'photo.json', mimeType: 'application/json', buffer: Buffer.alloc(3_000_000, 1) };
  await page.goto('/');
  await openSettings(page, 'Library');
  for (const [region, label] of [
    ['.target-library', 'Import target'],
    ['.preset-library', 'Import preset'],
  ]) {
    const band = page.locator(region);
    await band.getByLabel(label).setInputFiles(photo);
    await expect(band.getByRole('alert')).toContainText('The file has more than 2 MB');
  }
  await selectSettingsGroup(page, 'Station');
  const settings = page.getByRole('region', { name: 'Settings file' });
  await settings.getByLabel('Import settings').setInputFiles(photo);
  await expect(settings.getByRole('alert')).toContainText('The file has more than 2 MB');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByLabel('Import session file').setInputFiles(photo);
  await expect(page.getByRole('alert')).toContainText('The file is not an OOSST session file');
  expect(sent).toEqual([]);
});
